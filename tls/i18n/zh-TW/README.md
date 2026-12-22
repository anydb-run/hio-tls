# hio_tls

hio 的 TLS 層。它直接驅動 [rustls](https://docs.rs/rustls) 的無緩衝狀態機，運作在任意 `AsyncReadRentVec + AsyncWriteRentVec` 串流之上，不再為每條連線常駐 16 KB 收發緩衝區。

密文讀入一個緩衝池塊後原地交給 rustls 處理，解密的明文直接寫入呼叫者的緩衝；塊一旦用盡立刻歸還池中。閒置保活連接不佔任何緩衝塊，使用者態狀態機約 1.2 KB。

預設不啟用此功能。在 Linux 上開啟 `ktls` 後，握手一完成就把收發密鑰交給核心：記錄保護移入套接字，使用者態 TLS 記憶體降為 0，`send_file` 等零拷貝發送器可直接作用於已加密的連線。`ktls_compiled()` 在編譯期回報目前建置是否具備此能力，不會探測核心。

## 效能評測

${ ./bench.md }

## 核心特點

- 無緩衝狀態機：連接只保留 rustls 的狀態與金鑰表，沒有可增長的記錄雙緩衝。
- 閒置零佔用：密文視窗（`rx_buf`）與暫存明文（`PlainBuf`）是兩個獨立的按需申請塊，各自排空或閒置時立即歸還 `BufPool`，`live_block_cnt` 回到 0；密文視窗從 4 KB 起按需增長。
- 記錄級流式讀寫：單次讀取時處理一條記錄，大緩衝區寫入時會自動切分為多條記錄，並在單次呼叫內合併批次傳送最多 64 KB；合併後的密文會作為單一池區塊，透過一次 `write_all` 寫出，而小緩衝區中殘餘的明文字節則暫存至下一次讀取；當暫存視窗也滿載時，rustls 內部已解密的記錄同樣會留待下一次讀取，不會轉而等待傳輸。
- 乾淨的半關閉：使用者態路徑的 `shutdown` 先發送 `close_notify` 再關閉底層寫方向；對端關閉後讀取回傳 0，截斷則報 `UnexpectedEof`。
- 核心卸載：`ktls` 功能下由傳輸層的 `AsKtlsFd` 回報 `ktls_supported()` 與裸描述元；握手完成且無殘餘資料時把密鑰交給驅動程式的 `install_ktls`，由驅動程式安裝 kTLS。傳輸或核心不支援則無縫留在使用者態。本 crate 不直接依賴 `hio_linux_sys`。
- 透傳與零耦合：`TlsStream` 轉發 `AsDriverSock`，`hio_fs::send_file` 可以直接寫入 TLS 串流；本 crate 不直接耦合閒置批次監聽功能，呼叫方可在閒置時經 `into_parts` / `from_parts` 取回底層 `TcpStream` 與 `TlsState`，交由 `hio_tcp::idle::IdleTcpSet` 託管。
- ALPN 協定：`alpn_protocol` 回傳握手時選定的應用協定；16 位元緊湊儲存內聯常見及不超過 14 位元的自訂協定，超長協定自動退回瘦盒儲存，`TlsStream`、`TlsSplit` 與 `TlsState` 在核心卸載後仍完整保留。
- 錯誤保真：`TlsError::Io` 直接承載 `hio_trait::IoError`，底層錯誤種類與原始碼在映射至 `io::Error` 時不遺失，轉換過程不進行記憶體分配。
- 全雙工拆分：`into_split_with` 依呼叫方提供的閉包將連線分為 `TlsReadHalf` 與 `TlsWriteHalf`；兩者都解參考至 `TlsSplit<R, W>`，共用同一份 TLS 狀態，每個方向各一把單核心閘門，讀與寫可同時推進。`TlsSplit` 提供 `is_ktls_offloaded`、`user_tls_size` 與 `alpn_protocol`。

## 核心卸載後的語義

記錄保護交給核心後，使用者態不再解析任何 TLS 記錄，由此產生三處差異：

- Linux kTLS 路徑識別並消費 2 位元 TLS `close_notify` 警報，將對端正常關閉產生的 `EIO` 乾淨收斂為 EOF `Ok(0)`，並保留其餘真實的 `EIO`；其餘未處理的控制記錄（如 TLS 1.3 的 `NewSessionTicket`）仍透過 `EIO` 暴露；卸載後的伺服器端若對端用一般 `recv`/`read` 讀取，應設定 `send_tls13_tickets = 0`。
- 核心無法主動發出 `close_notify`，卸載後的 `shutdown` 只做 TCP 半關閉。
- KeyUpdate 與會話憑證快取隨使用者態狀態機一併釋放。核心負責解密記錄，`KeyUpdate`、`NewSessionTicket` 不會傳回使用者態，而 kTLS 也沒有安裝新密鑰的介面，因此卸載後的連線不跟隨 `KeyUpdate`，也不會追蹤密碼套件的保密上限；長期連線需在到達上限前自行重建，或保留在使用者態 TLS。

## 檔案配置

- `src/stream/`：`TlsConnector`、`TlsAcceptor`、`TlsStream`、`TlsReadHalf`、`TlsWriteHalf`、`TlsIo`、`SecretExtract` 與 `KtlsState`。依職責拆為 `connector.rs`（客戶端與伺服器端入口）、`state.rs`（狀態機與記錄視窗）、`record/`（記錄加解密：`mod.rs` 分派、`decrypt.rs` 解密、`encrypt.rs` 加密）、`drive.rs`（傳輸驅動）、`rw.rs`（讀寫傳輸）、`handshake.rs`（握手、刷新與關閉）、`split.rs`（`TlsSplit` 與讀寫半部）、`sni.rs`（增量 ClientHello SNI 嗅探與切片解析器）、`ktls.rs`（核心卸載）、`idle.rs`（`TlsState` 與拆裝入口）。
- `src/ktls.rs`：流量密鑰到 `KtlsKey` 的純 Rust 轉換；卸載探測與套接字安裝屬於 `AsKtlsFd` 傳輸合約，本 crate 不為平台套件命名。
- `src/error.rs`：`TlsError` 與至 `io::Error` 的映射；`Io` 變體原樣保存 `hio_trait::IoError`。
- `examples/tls_echo.rs`：完整示範握手、回顯與關閉；`examples/sni_resolver.rs` 示範由 SNI 解析回調提供設定的握手。

## 使用與介面

客戶端使用 `TlsConnector::connect`，伺服器端使用 `TlsAcceptor::accept`。兩者都接收任意實作 `TlsIo` 的串流，也皆可複製；建構時傳入的 `Rc<BufPool>` 提供每條串流的視窗，與核心緩衝共用同一套 1 Hz 回收機制。

`TlsIo` 在一般建置中等價於 `AsyncReadRentVec + AsyncWriteRentVec`；Linux 且啟用 `ktls` 時還要求實作 `AsKtlsFd`。`TlsStream::get_ref` 借用底層傳輸物件。

憑證隨 SNI 變化時使用 `TlsAcceptor::accept_with_resolver`。它把首個 ClientHello 讀入池化區塊，用客戶端給出的主機名等待解析回調，再把同一個區塊交給握手，因此不會重複讀取密文。回調返回 `None` 時以 `TlsError::NoCertificate` 結束連線。

以下範例對應 `examples/sni_resolver.rs`：

```rust
//! 從一條模擬 TLS 連線的 SNI 解析伺服器端設定。
//!
//! 憑證在程序內產生，解析回調能看到客戶端給出的主機名，伺服器端讀取一份負載後
//! 關閉連線。全部過程執行在確定性記憶體後端上。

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

/// 自我簽署憑證攜帶的伺服器端名稱。
const SERVER_NAME: &str = "tenant.example.com";

/// 客戶端傳送的位元組。
const PAYLOAD: &[u8] = b"ping";

/// 建立同一張自我簽署憑證的客戶端與伺服器端設定。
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

`parse_client_hello_sni` 公開同一個切片解析器，供 QUIC 的 `CRYPTO` 串流複用：傳入 ClientHello 的握手主體（不含一字節類型與三節點長度），讀取首個 DNS 名稱。

快取策略由呼叫方負責，[hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) 在這一掛鉤之上提供單核心憑證快取。

要啟用核心卸載，先開啟金鑰擷取，再在 Linux 建構中啟用 `ktls` 特性：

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

## 核心卸載狀態

`TlsStream::ktls_state()` 給出這條連線走到了哪一步，`is_ktls_offloaded()` 等價於 `ktls_state() == KtlsState::Offloaded`：

- `Unsupported`：目前仍為使用者態 TLS——建置中沒有 `ktls`、傳輸拿不到裸描述符、核心沒有 `tls` 模組，或使用者態狀態機還壓著未排空的記錄；
- `CipherUnsupported`：協商出的密碼套件沒有核心記錄格式，即便核心能卸載其他套件也留在使用者態；
- `Offloaded`：核心接管記錄保護，使用者態狀態機已釋放；
- `Failed`：金鑰交接已經拿走了使用者態狀態機但安裝失敗，連線從此按 `ConnectionAborted` 報錯。

`hio_trait::Cap::ktls` 描述的是「編譯期與探測期可用」，`KtlsState` 描述的是「這條串流實際走到了哪一步」，兩者不要混用。`USER_TLS_SIZE` 是一條使用者態連線狀態機的位元組上限，`user_tls_size` 傳回該串流目前佔用，卸載後為 0。

`ktls_version`、`ktls_cipher`、`ktls_key_of_secret` 與 `ktls_key_of_raw` 公開 rustls 版本、密碼套件與流量金鑰到 kTLS 表示的轉換；它們只在建立驅動側的安裝參數時使用。

在 rustls 組態中設定 `alpn_protocols` 後，握手結束即可查詢協商結果：

```rust
let proto = tls.alpn_protocol();
```

## 拆分讀寫

握手完成後可以把 `TlsStream` 拆成兩半，讓讀與寫各自推進：

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` 只接收一個 `FnOnce(S) -> (R, W)`，因此 TLS 層不依賴具體 socket 類型，任何能拆分傳輸的閉包都可以。

兩半共享 TLS 狀態與兩個方向的單核門：讀取密文只佔用讀門，發送記錄只佔用寫門，一端等待網路時另一端仍能發送。每半都提供 `is_ktls_offloaded`、`user_tls_size` 與 `alpn_protocol`。拆分後的 ALPN 由一字節快取回答，`h2`、`http/1.1` 之外的協定只在拆分前由 `TlsStream` 報告。

以下完整可執行範例對應 `examples/tls_echo.rs`：

```rust
//! 透過 TLS 監聽器與 TLS 客戶端回顯一份負載。
//!
//! 程式執行在確定性記憶體後端上：憑證在程序內產生，兩端握手都由單核心執行器
//! 輪詢推進，因此印出的負載長度在任何平台上都一致。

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

/// 自我簽署憑證攜帶的伺服器端名稱。
const SERVER_NAME: &str = "localhost";

/// 客戶端傳送並期望回傳的位元組數。
const PAYLOAD_LEN: usize = 64 * 1024;

/// 建立同一張自我簽署憑證的客戶端與伺服器端設定。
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
    // 伺服器端接受一條連線，讀取一份負載並原樣回傳。
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // 客戶端先關閉；在此之前回顯資料仍可讀。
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

    // 客戶端的關閉通知結束伺服器端讀取，伺服器端在傳輸關閉前
    // 發出自己的關閉通知。
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## 效能評測明細

${ ./bench/detail.md }
