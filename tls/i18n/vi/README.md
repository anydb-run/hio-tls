# hio_tls

Tầng TLS của hio. Nó trực tiếp điều khiển máy trạng thái không bộ đệm của [rustls](https://docs.rs/rustls), chạy trên bất kỳ luồng `AsyncReadRentVec + AsyncWriteRentVec` nào, không còn giữ sẵn bộ đệm gửi/nhận 16 KB cho mỗi kết nối.

Sau khi bản mã được đọc vào một khối trong pool bộ đệm, nó được đưa nguyên tại chỗ cho rustls xử lý; bản rõ giải mã được ghi trực tiếp vào bộ đệm của phía gọi; khối được trả về pool ngay khi dùng hết. Các kết nối keep-alive nhàn rỗi không chiếm bất kỳ khối bộ đệm nào, máy trạng thái ở không gian người dùng chỉ chiếm khoảng 1,2 KB.

Tính năng này mặc định không được bật. Trên Linux, khi bật `ktls`, ngay khi bắt tay hoàn tất, các khóa gửi/nhận được chuyển cho kernel: bảo vệ bản ghi di chuyển vào socket, bộ nhớ TLS user-space giảm về 0, các trình gửi zero-copy như `send_file` có thể tác động trực tiếp lên kết nối đã mã hóa. `ktls_compiled()` báo cáo tại thời điểm biên dịch liệu build hiện tại có khả năng này không, không dò thăm kernel.

## Đánh hiệu năng

${ ./bench.md }

## Tính năng cốt lõi

- Máy trạng thái không bộ đệm: kết nối chỉ giữ trạng thái và bảng khóa của rustls, không có bộ đệm kép bản ghi có thể mở rộng.
- Không chiếm bộ nhớ khi nhàn rỗi: cửa sổ bản mã (`rx_buf`) và bản rõ lưu tạm (`PlainBuf`) là hai khối được cấp phát độc lập theo nhu cầu; mỗi khối được trả ngay về `BufPool` khi đã xả hết hoặc nhàn rỗi, `live_block_cnt` trở về 0; cửa sổ bản mã bắt đầu từ 4 KB và tăng theo nhu cầu.
- Ghi-đọc luồng cấp bản ghi: Mỗi lần đọc xử lý một bản ghi; khi ghi với bộ đệm lớn, dữ liệu tự động được chia thành nhiều bản ghi và gộp lại gửi trong một lần gọi duy nhất, tối đa 64 KB. Dữ liệu mật đã gộp được ghi ra dưới dạng một khối pool thông qua một lần `write_all`; phần dữ liệu rõ còn lại của bộ đệm nhỏ sẽ được tạm giữ đến lần đọc tiếp theo. Khi cửa sổ tạm giữ cũng đầy, các bản ghi đã được giải mã trong rustls vẫn được giữ lại cho lần đọc sau, chứ không chuyển sang chờ truyền đi.
- Đóng một chiều gọn gàng: ở đường xử lý không gian người dùng, `shutdown` gửi `close_notify` trước rồi mới đóng hướng ghi bên dưới; sau khi phía đối diện đóng, thao tác đọc trả về 0, còn nếu dữ liệu bị cắt cụt thì báo lỗi `UnexpectedEof`.
- Offload kernel: dưới tính năng `ktls`, `AsKtlsFd` của transport báo cáo `ktls_supported()` và mô tả thô; khi bắt tay hoàn tất và không còn dữ liệu dư, các khóa được chuyển cho `install_ktls` của driver, do driver cài đặt kTLS. Nếu transport hoặc kernel không hỗ trợ thì không gián đoạn, vẫn giữ ở user-space. Crate này không trực tiếp phụ thuộc `hio_linux_sys`.
- Passthrough và zero coupling: `TlsStream` chuyển tiếp `AsDriverSock`, `hio_fs::send_file` có thể ghi trực tiếp lên luồng TLS; crate này không trực tiếp ghép với tính năng batch listen khi rảnh, người gọi có thể khi rảnh dùng `into_parts` / `from_parts` lấy lại `TcpStream` và `TlsState` nền, giao cho `hio_tcp::idle::IdleTcpSet` quản lý.
- Đàm phán ALPN: `alpn_protocol` trả về giao thức ứng dụng được chọn trong bắt tay; lưu trữ compact 16 byte inline các giao thức phổ biến và tùy chỉnh không quá 14 byte, giao thức dài hơn tự động trở về lưu trữ hộp mỏng, `TlsStream`, `TlsSplit` và `TlsState` vẫn giữ nguyên vẹn sau khi offload kernel.
- Trung thực lỗi: `TlsError::Io` mang trực tiếp `hio_trait::IoError`, loại lỗi và mã gốc từ tầng dưới không bị mất khi ánh xạ sang `io::Error`, chuyển đổi không cấp phát bộ nhớ.
- Tách full-duplex: `into_split_with` tách kết nối thành `TlsReadHalf` và `TlsWriteHalf` theo closure do người gọi cung cấp; cả hai đều giải tham chiếu tới `TlsSplit<R, W>`, chia sẻ cùng một trạng thái TLS, mỗi hướng một lock đơn nhân, đọc và viết có thể tiến hành đồng thời. `TlsSplit` cung cấp `is_ktls_offloaded`, `user_tls_size` và `alpn_protocol`.

## Ngữ nghĩa sau khi offload xuống kernel

Sau khi việc bảo vệ bản ghi được chuyển cho kernel, không gian người dùng không còn phân tích bất kỳ bản ghi TLS nào, dẫn đến ba điểm khác biệt sau:

- Đường dẫn kTLS trên Linux nhận diện và tiêu thụ cảnh báo TLS `close_notify` 2 byte, gom gọn `EIO` do đối tác đóng kết nối bình thường thành EOF `Ok(0)` và giữ lại các `EIO` thực khác; các bản ghi điều khiển chưa xử lý khác (như `NewSessionTicket` TLS 1.3) vẫn được phơi bày qua `EIO`, phía server sau offload nếu đối tác đọc bằng `recv`/`read` thông thường, nên đặt `send_tls13_tickets = 0`.
- Kernel không thể chủ động gửi `close_notify`, nên `shutdown` sau khi offload chỉ thực hiện đóng một chiều TCP.
- KeyUpdate và bộ đệm vé phiên được giải phóng cùng máy trạng thái user-space. Kernel giải mã bản ghi, `KeyUpdate`, `NewSessionTicket` không quay lại user-space, và kTLS cũng không có interface cài đặt khóa mới, do đó kết nối sau offload không theo dõi `KeyUpdate`, cũng không theo dõi giới hạn bí mật của cipher suite; kết nối dài hạn cần tự tạo mới trước khi đạt giới hạn, hoặc giữ ở TLS user-space.

## Bố cục tệp

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` và `KtlsState`. Chia theo chức năng thành `connector.rs` (lối vào client và server), `state.rs` (máy trạng thái và cửa sổ bản ghi), `record/` (mã hóa/giải mã bản ghi: `mod.rs` điều phối, `decrypt.rs` giải mã, `encrypt.rs` mã hóa), `drive.rs` (động cơ transport), `rw.rs` (đọc/ghi transport), `handshake.rs` (bắt tay, làm mới và đóng), `split.rs` (`TlsSplit` và nửa đọc/ghi), `sni.rs` (ngửi SNI ClientHello gia tăng và parser slice), `ktls.rs` (offload kernel), `idle.rs` (`TlsState` và lối vào/ra tháo lắp).
- `src/ktls.rs`: Chuyển đổi thuần Rust từ khóa traffic sang `KtlsKey`; dò offload và cài đặt socket thuộc hợp đồng transport `AsKtlsFd`, crate này không đặt tên gói nền tảng.
- `src/error.rs`: `TlsError` và ánh xạ sang `io::Error`; variant `Io` giữ nguyên `hio_trait::IoError`.
- `examples/tls_echo.rs`: Hướng dẫn đầy đủ bắt tay, echo và đóng; `examples/sni_resolver.rs` hướng dẫn bắt tay do callback phân tích SNI cung cấp cấu hình.

## Sử dụng và interface

Client dùng `TlsConnector::connect`, server dùng `TlsAcceptor::accept`. Cả hai đều nhận bất kỳ luồng nào thực thi `TlsIo`, đều clone được; `Rc<BufPool>` truyền vào khi khởi tạo cung cấp cửa sổ cho mỗi luồng, dùng chung cùng cơ chế thu hồi 1 Hz với bộ đệm core.

`TlsIo` trong build thông thường tương đương `AsyncReadRentVec + AsyncWriteRentVec`; trên Linux và bật `ktls` thì yêu cầu thêm `AsKtlsFd`. `TlsStream::get_ref` mượn transport nền.

Khi chứng chỉ thay đổi theo SNI, hãy dùng `TlsAcceptor::accept_with_resolver`. Hàm này đọc ClientHello đầu tiên vào khối pool, chờ callback phân giải bằng tên máy chủ do client cung cấp, rồi giao chính khối đó cho bắt tay, nên không đọc lại mật văn. Khi callback trả về `None`, kết nối kết thúc bằng `TlsError::NoCertificate`.

Ví dụ sau tương ứng với `examples/sni_resolver.rs`:

```rust
//! Phân giải cấu hình máy chủ từ SNI của một kết nối TLS mô phỏng.
//!
//! Chứng chỉ được tạo trong tiến trình, callback phân giải nhìn thấy tên máy chủ do client cung cấp, máy chủ đọc xong một phần tải trọng rồi
//! đóng kết nối. Toàn bộ quá trình chạy trên backend bộ nhớ tất định.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// Tên máy chủ đi kèm chứng chỉ tự ký.
const SERVER_NAME: &str = "tenant.example.com";

/// Các byte do client gửi.
const PAYLOAD: &[u8] = b"ping";

/// Cấu hình client và máy chủ cho cùng một chứng chỉ tự ký.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let client_pool = Rc::clone(&pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = TlsAcceptor::accept_with_resolver(&pool, stream, async |sni| {
        assert_eq!(sni, Some(SERVER_NAME), "the client presented a host name");
        Some(server_cfg.clone())
      })
      .await?;
      let (res, _payload) = tls.read_exact(vec![0u8; PAYLOAD.len()]).await;
      res?;
      println!("resolved {SERVER_NAME} from SNI");
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(())
    });

    let stream = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
      .connect(addr)
      .await?;
    let mut tls = TlsConnector::new(client_cfg, client_pool)
      .connect(SERVER_NAME, stream)
      .await?;
    let (res, _sent) = tls.write_all(PAYLOAD.to_vec()).await;
    res?;
    tls.shutdown().await?;
    server.await??;
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

`parse_client_hello_sni` cung cấp cùng bộ phân tích slice, cho phép luồng `CRYPTO` của QUIC tái sử dụng: truyền vào thân bắt tay của ClientHello (không gồm 1 byte kiểu và 3 byte chiều dài), đọc tên DNS đầu tiên.

Chiến lược bộ nhớ đệm do phía gọi đảm nhận, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) cung cấp bộ nhớ đệm chứng chỉ đơn nhân trên hook này.

Để bật offload xuống kernel, trước tiên hãy bật tính năng trích xuất khóa, rồi bật tính năng `ktls` trong bản dựng Linux:

```rust
use std::sync::Arc;

use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
  rustls_graviola_quic::default_provider(),
))
.with_safe_default_protocol_versions()
.expect("safe protocol versions")
.with_root_certificates(root_store)
.with_no_client_auth();
cfg.enable_secret_extraction();
```

## Trạng thái offload kernel

`TlsStream::ktls_state()` cho biết kết nối này đã tiến đến bước nào, `is_ktls_offloaded()` tương đương `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: hiện vẫn là TLS phía người dùng — bản build thiếu `ktls`, transport không lấy được descriptor trần, kernel không có module `tls`, hoặc máy trạng thái phía người dùng còn tồn đọng bản ghi chưa đẩy hết;
- `CipherUnsupported`: bộ mã hóa đã đàm phán không có định dạng bản ghi kernel, dù kernel có thể offload bộ khác vẫn ở chế độ người dùng;
- `Offloaded`: kernel tiếp quản bảo vệ bản ghi, máy trạng thái phía người dùng đã được giải phóng;
- `Failed`: giao tiếp khóa đã lấy mất máy trạng thái phía người dùng nhưng cài đặt thất bại, kết nối từ đó báo lỗi `ConnectionAborted`.

`hio_trait::Cap::ktls` mô tả "khả dụng ở thời điểm biên dịch và thăm dò", `KtlsState` mô tả "bước mà luồng này thực tế đã đạt tới", không nên nhầm lẫn hai khái niệm. `USER_TLS_SIZE` là giới hạn byte của một máy trạng thái kết nối phía người dùng, `user_tls_size` trả về dung lượng hiện tại của luồng, sau offload sẽ là 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` và `ktls_key_of_raw` cung cấp chuyển đổi từ phiên bản rustls, bộ mã hóa và khóa lưu lượng sang biểu diễn kTLS; chúng chỉ dùng khi xây dựng tham số cài đặt phía driver.

Sau khi đặt `alpn_protocols` trong cấu hình rustls, bạn có thể truy vấn kết quả thương lượng ngay khi bắt tay kết thúc:

```rust
let proto = tls.alpn_protocol();
```

## Tách đọc/ghi

Sau khi bắt tay hoàn tất, có thể tách `TlsStream` thành hai nửa để việc đọc và ghi tiến triển độc lập:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` chỉ nhận một `FnOnce(S) -> (R, W)`, vì vậy lớp TLS không phụ thuộc vào kiểu socket cụ thể; bất kỳ closure nào có thể tách kênh truyền tải đều dùng được.

Hai nửa dùng chung trạng thái TLS và hai gate đơn lõi cho hai hướng: đọc bản mã chỉ chiếm gate đọc, gửi bản ghi chỉ chiếm gate ghi; khi một đầu đang chờ mạng, đầu kia vẫn có thể gửi. Mỗi nửa đều cung cấp `is_ktls_offloaded`, `user_tls_size` và `alpn_protocol`. Sau khi tách, ALPN được trả về từ bộ nhớ cache một byte; các giao thức ngoài `h2`, `http/1.1` chỉ được `TlsStream` báo cáo trước khi tách.

Ví dụ hoàn chỉnh có thể chạy dưới đây tương ứng với `examples/tls_echo.rs`:

```rust
//! Echo một phần tải trọng qua listener TLS và client TLS.
//!
//! Chương trình chạy trên backend bộ nhớ tất định: chứng chỉ tạo trong tiến trình, bắt tay hai đầu đều do trình thực thi đơn nhân
//! polling thúc đẩy, nên độ dài tải trọng in ra sẽ nhất quán trên mọi nền tảng.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// Tên máy chủ đi kèm chứng chỉ tự ký.
const SERVER_NAME: &str = "localhost";

/// Số byte client gửi và mong đợi nhận lại.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Cấu hình client và máy chủ cho cùng một chứng chỉ tự ký.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let acceptor = TlsAcceptor::new(server_cfg, pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // Máy chủ chấp nhận một kết nối, đọc một phần tải trọng và echo lại nguyên vẹn.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Client đóng trước; trước đó dữ liệu echo vẫn đọc được.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(PAYLOAD_LEN)
    });

    let bound = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true));
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // Thông báo đóng của client kết thúc việc đọc phía máy chủ, máy chủ trước khi đóng truyền tải
    // phát thông báo đóng của mình.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }
