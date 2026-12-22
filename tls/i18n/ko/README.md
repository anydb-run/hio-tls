# hio_tls

hio의 TLS 계층입니다. [rustls](https://docs.rs/rustls)의 버퍼리스 상태 머신을 직접 구동하며, 임의의 `AsyncReadRentVec + AsyncWriteRentVec` 스트림 위에서 실행되고, 더 이상 연결마다 16 KB 송수신 버퍼를 상주시키지 않습니다.

암호문은 버퍼 풀 블록에 읽혀진 후 그 위치에서 바로 rustls에 전달되어 처리되며, 복호화된 평문은 호출자의 버퍼에 직접 쓰입니다. 블록이 소진되면 즉시 풀로 반환됩니다. 유휴 유지 연결은 어떤 버퍼 블록도 점유하지 않으며, 사용자 공간 상태 머신은 약 1.2 KB입니다.

기본적으로 이 기능은 비활성화되어 있습니다. Linux에서 `ktls`를 활성화하면, 핸드셰이크가 완료되는 즉시 송수신 키를 커널에 넘깁니다. 기록 보호가 소켓으로 이관되고, 사용자 공간 TLS 메모리는 0으로 줄며, `send_file` 등의 제로 카피 송신기는 암호화된 연결에 직접 작용할 수 있습니다. `ktls_compiled()`는 컴파일 시점에 현재 빌드가 이 기능을 갖추고 있는지 보고하며, 커널을 탐지하지 않습니다.

## 성능 평가

${ ./bench.md }

## 핵심 특징

- 비버퍼 상태 머신: 연결은 rustls의 상태와 키 테이블만 유지하며, 확장 가능한 기록 이중 버퍼가 없습니다.
- 유휴 제로 점유: 암호문 창(`rx_buf`)과 임시 평문(`PlainBuf`)은 두 개의 독립적 온디맨드 할당 블록으로, 각자 비워지거나 유휴 상태가 되면 즉시 `BufPool`에 반환되어 `live_block_cnt`가 0으로 복귀합니다. 암호문 창은 4 KB에서 시작해 필요에 따라 확장됩니다.
- 레코드 단위 스트림 읽기/쓰기: 한 번에 하나의 레코드를 읽어 처리하며, 큰 버퍼로 쓸 때는 자동으로 여러 레코드로 분할되어 단일 호출 내에서 최대 64KB까지 일괄 전송됩니다. 일괄 처리된 암호문은 단일 풀 블록으로 `write_all`을 통해 한 번에 기록되며, 작은 버퍼에 남은 평문은 다음 읽기까지 임시 저장됩니다. 임시 저장 창이 가득 차면 rustls 내부에서 이미 복호화된 레코드도 다음 읽기를 기다리며 대기하고, 전송을 기다리지 않습니다.
- 정확한 반폐쇄: 사용자 공간 경로에서 `shutdown`은 `close_notify`를 먼저 전송한 후 하위 쓰기 방향을 닫습니다. 상대방이 닫으면 읽기는 0을 반환하고, 중간에 끊기면 `UnexpectedEof`가 보고됩니다.
- 커널 오프로딩: `ktls` 기능에서는 전송 계층의 `AsKtlsFd`가 `ktls_supported()`와 원시 디스크립터를 보고합니다. 핸드셰이크가 완료되고 남은 데이터가 없으면 키를 드라이버의 `install_ktls`에 넘겨 kTLS를 설치합니다. 전송이나 커널이 지원하지 않으면 사용자 공간에 자연스럽게 머무릅니다. 이 crate는 `hio_linux_sys`에 직접 의존하지 않습니다.
- 투과 및 제로 결합: `TlsStream`은 `AsDriverSock`을 전달하므로 `hio_fs::send_file`로 TLS 스트림에 직접 쓸 수 있습니다. 이 crate는 유휴 배치 리스닝 기능에 직접 결합되지 않으므로, 호출자는 유휴 시점에 `into_parts` / `from_parts`를 통해 하위 `TcpStream`과 `TlsState`를 추출하여 `hio_tcp::idle::IdleTcpSet`에 위임할 수 있습니다.
- ALPN 협상: `alpn_protocol`은 핸드셰이크에서 선택된 애플리케이션 프로토콜을 반환합니다. 16바이트 컴팩트 스토리지에는 일반 프로토콜 및 14바이트를 초과하지 않는 사용자 정의 프로토콜을 인라인으로 저장하며, 이를 초과하는 프로토콜은 자동으로 슬림 박스 스토리지로 전환됩니다. `TlsStream`, `TlsSplit`, `TlsState`는 커널 오프로딩 후에도 온전히 유지됩니다.
- 오류 충실성: `TlsError::Io`는 `hio_trait::IoError`를 직접 담으며, 하위 오류 종류와 원본 코드는 `io::Error`로 매핑될 때 손실되지 않고, 변환 시 동적 할당이 발생하지 않습니다.
- 전이중 분할: `into_split_with`는 호출자가 제공한 클로저에 따라 연결을 `TlsReadHalf`와 `TlsWriteHalf`로 분할합니다. 양쪽 모두 `TlsSplit<R, W>`로 역참조되어 동일한 TLS 상태를 공유하며, 각 방향에 단일 코어 잠금이 있어 읽기와 쓰기가 동시에 진행될 수 있습니다. `TlsSplit`은 `is_ktls_offloaded`, `user_tls_size`, `alpn_protocol`을 제공합니다.

## 커널 오프로드 이후 의미

기록 보호를 커널에 이관한 후, 사용자 공간에서는 더 이상 TLS 기록을 파싱하지 않으며, 이로 인해 세 가지 차이가 발생합니다:

- Linux kTLS 경로는 2바이트 TLS `close_notify` 경보를 식별하여 소비하며, 상대방의 정상 종료로 발생한 `EIO`를 EOF인 `Ok(0)`으로 깔끔하게 수렴시키고 나머지 실제 `EIO`는 보존합니다. 처리되지 않은 다른 제어 기록(TLS 1.3 `NewSessionTicket` 등)은 여전히 `EIO`를 통해 노출됩니다. 오프로딩된 서버에서 상대방이 일반 `recv`/`read`로 읽는 경우 `send_tls13_tickets = 0`으로 설정해야 합니다.
- 커널은 능동적으로 `close_notify`를 보낼 수 없으며, 오프로드 후의 `shutdown`은 TCP 반폐쇄만 수행합니다.
- KeyUpdate와 세션 티켓 캐시는 사용자 공간 상태 머신과 함께 해제됩니다. 커널이 기록을 복호화하므로 `KeyUpdate`, `NewSessionTicket`은 사용자 공간으로 돌아오지 않으며, kTLS에는 새 키를 설치하는 인터페이스가 없습니다. 따라서 오프로딩된 연결은 `KeyUpdate`를 따르지 않고 암호 스위트의 기밀성 한계도 추적하지 않습니다. 장기 연결은 한계에 도달하기 전에 자체적으로 재건하거나, 사용자 공간 TLS에 유지해야 합니다.

## 파일 구조

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract`, `KtlsState`. 책임에 따라 `connector.rs`(클라이언트 및 서버 진입점), `state.rs`(상태 머신 및 기록 창), `record/`(기록 암호화/복호화: `mod.rs` 분배, `decrypt.rs` 복호화, `encrypt.rs` 암호화), `drive.rs`(전송 드라이버), `rw.rs`(읽기/쓰기 전송), `handshake.rs`(핸드셰이크, 새로고침 및 종료), `split.rs`(`TlsSplit` 및 읽기/쓰기 하프), `sni.rs`(증분 ClientHello SNI 스니핑 및 슬라이스 파서), `ktls.rs`(커널 오프로딩), `idle.rs`(`TlsState` 및 분해/조립 진입점)로 분리됩니다.
- `src/ktls.rs`: 트래픽 키를 `KtlsKey`로 변환하는 순수 Rust 코드입니다. 오프로딩 탐지와 소켓 설치는 `AsKtlsFd` 전송 계약에 속하며, 이 crate는 플랫폼 패키지를 명명하지 않습니다.
- `src/error.rs`: `TlsError`와 `io::Error`로의 매핑; `Io` 변형은 `hio_trait::IoError`를 원본 그대로 보존합니다.
- `examples/tls_echo.rs`: 핸드셰이크, 에코, 종료를 전체적으로 시연합니다. `examples/sni_resolver.rs`: SNI 파싱 콜백으로 구성을 제공하는 핸드셰이크를 시연합니다.

## 사용 및 인터페이스

클라이언트는 `TlsConnector::connect`를, 서버는 `TlsAcceptor::accept`를 사용합니다. 양쪽 모두 `TlsIo`를 구현하는 임의의 스트림을 받으며 클론할 수 있습니다. 생성 시 전달된 `Rc<BufPool>`은 각 스트림의 윈도우를 제공하며, 핵심 버퍼와 동일한 1 Hz 회수 주기를 공유합니다.

`TlsIo`는 일반 빌드에서 `AsyncReadRentVec + AsyncWriteRentVec`와 동등합니다. Linux에서 `ktls`가 활성화된 경우 `AsKtlsFd`도 요구됩니다. `TlsStream::get_ref`는 하위 전송을 참조로 가져옵니다.

SNI에 따라 인증서가 변경될 때는 `TlsAcceptor::accept_with_resolver`를 사용합니다. 이 메서드는 첫 번째 ClientHello를 풀링된 버퍼에 읽고, 클라이언트가 제공한 호스트명으로 DNS 조회 콜백을 기다린 후 동일한 버퍼를 핸드셰이크에 전달하므로 암호문 데이터를 중복으로 읽지 않습니다. 콜백이 `None`을 반환하면 `TlsError::NoCertificate`로 연결을 종료합니다.

다음 예시는 `examples/sni_resolver.rs`에 해당합니다.

```rust
//! 시뮬레이션된 TLS 연결의 SNI로부터 서버 구성을 파싱합니다.
//!
//! 인증서는 프로세스 내에서 생성되며, 파싱 콜백은 클라이언트가 제공한 호스트명을 확인할 수 있고, 서버는 페이로드를 한 번 읽은 후
//! 연결을 닫습니다. 모든 과정은 결정론적 메모리 백엔드에서 실행됩니다.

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

/// 자체 서명 인증서에 포함된 서버 이름.
const SERVER_NAME: &str = "tenant.example.com";

/// 클라이언트가 전송하는 바이트.
const PAYLOAD: &[u8] = b"ping";

/// 동일한 자체 서명 인증서를 구성하는 클라이언트 및 서버 설정.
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

`parse_client_hello_sni`는 QUIC의 `CRYPTO` 스트림에서 재사용할 수 있도록 동일한 슬라이스 파서를 노출합니다. ClientHello의 핸드셰이크 본문(1바이트 유형과 3바이트 길이는 제외)을 전달받아 첫 번째 DNS 이름을 읽어옵니다.

캐싱 정책은 호출 측에서 책임지며, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)는 이 훅을 기반으로 단일 코어 인증서 캐시를 제공합니다.

커널 오프로드를 활성화하려면 먼저 키 추출을 켠 후 Linux 빌드에서 `ktls` 기능을 활성화합니다:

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

## 커널 오프로딩 상태

`TlsStream::ktls_state()`는 해당 연결이 어느 단계까지 진행되었는지 알려주며, `is_ktls_offloaded()`는 `ktls_state() == KtlsState::Offloaded`와 동일합니다.

- `Unsupported`: 현재 여전히 유저 모드 TLS 상태입니다. 빌드에 `ktls`가 없거나, 전송 시 원시 디스크립터를 얻을 수 없거나, 커널에 `tls` 모듈이 없거나, 유저 모드 상태 머신이 아직 비워지지 않은 레코드를 보유하고 있는 경우입니다.
- `CipherUnsupported`: 협상된 암호 스위트에 커널 레코드 형식이 없어, 커널이 다른 암호 스위트는 오프로딩할 수 있더라도 유저 모드에 머무릅니다.
- `Offloaded`: 커널이 레코드 보호를 인계받았고 유저 모드 상태 머신은 이미 해제되었습니다.
- `Failed`: 키 교환 과정에서 유저 모드 상태 머신을 가져갔으나 설치가 실패하여, 연결은 이후 `ConnectionAborted` 오류로 처리됩니다.

`hio_trait::Cap::ktls`는 "컴파일 시점 및 탐지 시점에 사용 가능 여부"를 나타내고, `KtlsState`는 "해당 스트림이 실제로 어느 단계까지 진행되었는지"를 나타내므로 둘을 혼용해서는 안 됩니다. `USER_TLS_SIZE`는 유저 모드 연결 상태 머신의 최대 바이트 크기를 나타내며, `user_tls_size`는 해당 스트림의 현재 사용량을 반환합니다. 오프로딩 후에는 0이 됩니다.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret`, `ktls_key_of_raw`는 각각 rustls 버전, 암호 스위트, 트래픽 키를 kTLS 표현으로 변환한 값을 노출합니다. 이들은 드라이버 측 설치 파라미터를 구성할 때만 사용됩니다.

rustls 설정에서 `alpn_protocols`를 설정한 후, 핸드셰이크 완료 시 협상 결과를 조회할 수 있습니다:

```rust
let proto = tls.alpn_protocol();
```

## 읽기/쓰기 분리

핸드셰이크 완료 후 `TlsStream`을 두 부분으로 분리하여 읽기와 쓰기가 각각 독립적으로 진행되게 할 수 있습니다:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with`은 단일 `FnOnce(S) -> (R, W)`만 수신하므로, TLS 계층은 구체적인 소켓 타입에 의존하지 않으며, 전송을 분리할 수 있는 임의의 클로저를 사용할 수 있습니다.

두 부분은 TLS 상태와 양방향의 단일 코어 스핀 락을 공유합니다: 암호문 읽기는 읽기 락만 점유하고, 기록 전송은 쓰기 락만 점유하며, 한쪽이 네트워크를 기다리는 동안 다른 쪽은 여전히 전송할 수 있습니다. 각 부분은 `is_ktls_offloaded`, `user_tls_size`, `alpn_protocol`을 제공합니다. 분리 후 ALPN은 1바이트 캐시로 응답하며, `h2`와 `http/1.1` 외의 프로토콜은 분리 전에만 `TlsStream`이 보고합니다.

다음 완전한 실행 가능 예제는 `examples/tls_echo.rs`에 해당합니다:

```rust
//! TLS 리스너와 TLS 클라이언트를 통해 페이로드를 에코합니다.
//!
//! 프로그램은 결정론적 메모리 백엔드에서 실행됩니다. 인증서는 프로세스 내에서 생성되며, 양측의 핸드셰이크는 모두 단일 코어 실행기에 의해
//! 폴링되어 진행되므로, 출력되는 페이로드 길이는 모든 플랫폼에서 동일합니다.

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

/// 자체 서명 인증서에 포함된 서버 이름.
const SERVER_NAME: &str = "localhost";

/// 클라이언트가 전송하고 에코 응답으로 기대하는 바이트 수.
const PAYLOAD_LEN: usize = 64 * 1024;

/// 동일한 자체 서명 인증서를 구성하는 클라이언트 및 서버 설정.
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
    // 서버는 연결을 하나 수락하고, 페이로드를 한 번 읽은 후 그대로 에코합니다.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // 클라이언트가 먼저 연결을 닫지만, 그전까지 에코된 데이터는 여전히 읽을 수 있습니다.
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

    // 클라이언트의 연결 종료 알림이 서버의 읽기를 종료시키고, 서버는 전송 종료 전에
    // 자체 연결 종료 알림을 보냅니다.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## 성능 평가 상세 정보

${ ./bench/detail.md }
