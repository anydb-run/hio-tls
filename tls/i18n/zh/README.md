# hio_tls

hio 的 TLS 层。它直接驱动 [rustls](https://docs.rs/rustls) 的无缓冲状态机，跑在任意 `AsyncReadRentVec + AsyncWriteRentVec` 流之上，不再为每条连接常驻 16 KB 收发缓冲。

密文读入一个缓冲池块后原地交给 rustls 处理，解密出的明文直接写入调用者的缓冲；块一旦用尽立刻归还池中。空闲保活连接不占任何缓冲块，用户态状态机约 1.2 KB。

默认不启用特性。在 Linux 上开启 `ktls` 后，握手一完成就把收发密钥交给内核：记录保护移入套接字，用户态 TLS 内存降为 0，`send_file` 等零拷贝发送器可以直接作用于已加密的连接。`ktls_compiled()` 在编译期报告当前构建是否具备这一能力，不探测内核。

## 性能评测

${ ./bench.md }

## 核心特点

- 无缓冲状态机：连接只保留 rustls 的状态与密钥表，没有可增长的记录双缓冲。
- 空闲零占用：密文窗口（`rx_buf`）与暂存明文（`PlainBuf`）是两个独立的按需申请块，各自排空或空闲时立即归还 `BufPool`，`live_block_cnt` 回到 0；密文窗口从 4 KB 起按需增长。
- 记录级流式读写：单次读取处理一条记录，大缓冲写自动切分为多条记录并在单次调用内合批发送最多 64 KB，合批密文作为单个池块经一次 `write_all` 写出，小缓冲的残余明文暂存到下一次读取；暂存窗口也满时，rustls 内已解密的记录同样留待下一次读取，不会转而等待传输。
- 干净的半关闭：用户态路径的 `shutdown` 先发送 `close_notify` 再关闭底层写方向；对端关闭后读取返回 0，截断则报 `UnexpectedEof`。
- 内核卸载：`ktls` 特性下由传输的 `AsKtlsFd` 报告 `ktls_supported()` 与裸描述符；握手完成且无残余数据时把密钥交给驱动的 `install_ktls`，由驱动安装 kTLS。传输或内核不支持则无缝留在用户态。本 crate 不直接依赖 `hio_linux_sys`。
- 透传与零耦合：`TlsStream` 转发 `AsDriverSock`，`hio_fs::send_file` 可以直接写在 TLS 流上；本 crate 不直接耦合空闲批量监听特性，调用方可在空闲时经 `into_parts` / `from_parts` 取回底层 `TcpStream` 与 `TlsState` 交由 `hio_tcp::idle::IdleTcpSet` 托管。
- ALPN 协商：`alpn_protocol` 返回握手选定的应用协议；16 字节紧凑存储内联常见及不超过 14 字节的自定义协议，超长协议自动退回瘦盒存储，`TlsStream`、`TlsSplit` 与 `TlsState` 在内核卸载后仍完整保留。
- 错误保真：`TlsError::Io` 直接承载 `hio_trait::IoError`，底层错误种类与原始码在映射到 `io::Error` 时不丢失，转换不分配。
- 全双工拆分：`into_split_with` 按调用方提供的闭包把连接分成 `TlsReadHalf` 与 `TlsWriteHalf`；两者都解引用到 `TlsSplit<R, W>`，共享同一份 TLS 状态，每个方向一把单核门，读与写可以同时推进。`TlsSplit` 提供 `is_ktls_offloaded`、`user_tls_size` 与 `alpn_protocol`。

## 内核卸载后的语义

记录保护交给内核后，用户态不再解析任何 TLS 记录，由此产生三处差异：

- Linux kTLS 路径识别并消费 2 字节 TLS `close_notify` 警报，将对端正常关闭产生的 `EIO` 干净收敛为 EOF `Ok(0)` 并保留其余真实 `EIO`；其余未处理控制记录（如 TLS 1.3 `NewSessionTicket`）仍通过 `EIO` 暴露，卸载后的服务端若对端用普通 `recv`/`read` 读取，应设置 `send_tls13_tickets = 0`。
- 内核无法主动发出 `close_notify`，卸载后的 `shutdown` 只做 TCP 半关闭。
- KeyUpdate 与会话票据缓存随用户态状态机一并释放。内核解密记录，`KeyUpdate`、`NewSessionTicket` 不会回到用户态，而 kTLS 也没有安装新密钥的接口，因此卸载后的连接不跟随 `KeyUpdate`，也不跟踪密码套件的保密上限；长期连接需在到达上限前自行重建，或保留在用户态 TLS。

## 文件布局

- `src/stream/`：`TlsConnector`、`TlsAcceptor`、`TlsStream`、`TlsReadHalf`、`TlsWriteHalf`、`TlsIo`、`SecretExtract` 与 `KtlsState`。按职责拆为 `connector.rs`（客户端与服务端入口）、`state.rs`（状态机与记录窗口）、`record/`（记录加解密：`mod.rs` 分派、`decrypt.rs` 解密、`encrypt.rs` 加密）、`drive.rs`（传输驱动）、`rw.rs`（读写传输）、`handshake.rs`（握手、刷新与关闭）、`split.rs`（`TlsSplit` 与读写半部）、`sni.rs`（增量 ClientHello SNI 嗅探与切片解析器）、`ktls.rs`（内核卸载）、`idle.rs`（`TlsState` 与拆装入口）。
- `src/ktls.rs`：流量密钥到 `KtlsKey` 的纯 Rust 转换；卸载探测与套接字安装属于 `AsKtlsFd` 传输契约，本 crate 不命名平台包。
- `src/error.rs`：`TlsError` 与到 `io::Error` 的映射；`Io` 变体原样保存 `hio_trait::IoError`。
- `examples/tls_echo.rs`：完整演示握手、回显与关闭；`examples/sni_resolver.rs` 演示由 SNI 解析回调提供配置的握手。

## 使用与接口

客户端用 `TlsConnector::connect`，服务端用 `TlsAcceptor::accept`。两者都接收任意实现 `TlsIo` 的流，都可克隆；构造时传入的 `Rc<BufPool>` 提供每条流的窗口，与核心缓冲共用同一套 1 Hz 回收。

`TlsIo` 在普通构建中等价于 `AsyncReadRentVec + AsyncWriteRentVec`；Linux 且启用 `ktls` 时还要求 `AsKtlsFd`。`TlsStream::get_ref` 借用底层传输。

证书随 SNI 变化时使用 `TlsAcceptor::accept_with_resolver`。它把首个 ClientHello 读入池化块，用客户端给出的主机名等待解析回调，再把同一个块交给握手，因此不会重复读取密文。回调返回 `None` 时以 `TlsError::NoCertificate` 结束连接。

以下示例对应 `examples/sni_resolver.rs`：

```rust
//! 从一条模拟 TLS 连接的 SNI 解析服务端配置。
//!
//! 证书在进程内生成，解析回调能看到客户端给出的主机名，服务端读取一份载荷后
//! 关闭连接。全部过程运行在确定性内存后端上。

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

/// 自签名证书携带的服务端名称。
const SERVER_NAME: &str = "tenant.example.com";

/// 客户端发送的字节。
const PAYLOAD: &[u8] = b"ping";

/// 构造同一张自签名证书的客户端与服务端配置。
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

`parse_client_hello_sni` 暴露同一个切片解析器，供 QUIC 的 `CRYPTO` 流复用：传入 ClientHello 的握手体（不含一字节类型与三字节长度），读取首个 DNS 名称。

缓存策略由调用方负责，[hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) 在这一钩子之上提供单核证书缓存。

要启用内核卸载，先打开密钥提取，再在 Linux 构建里启用 `ktls` 特性：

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

## 内核卸载状态

`TlsStream::ktls_state()` 给出这条连接走到了哪一步，`is_ktls_offloaded()` 等价于 `ktls_state() == KtlsState::Offloaded`：

- `Unsupported`：当前仍是用户态 TLS——构建里没有 `ktls`、传输拿不到裸描述符、内核没有 `tls` 模块，或用户态状态机还压着未排空的记录；
- `CipherUnsupported`：协商出的密码套件没有内核记录格式，即便内核能卸载别的套件也留在用户态；
- `Offloaded`：内核接管记录保护，用户态状态机已释放；
- `Failed`：密钥交接已经拿走了用户态状态机但安装失败，连接从此按 `ConnectionAborted` 报错。

`hio_trait::Cap::ktls` 描述的是“编译期与探测期可用”，`KtlsState` 描述的是“这条流实际走到了哪一步”，两者不要混用。`USER_TLS_SIZE` 是一条用户态连接状态机的字节上限，`user_tls_size` 返回该流当前占用，卸载后为 0。

`ktls_version`、`ktls_cipher`、`ktls_key_of_secret` 与 `ktls_key_of_raw` 暴露 rustls 版本、密码套件与流量密钥到 kTLS 表示的转换；它们只在构造驱动侧的安装参数时使用。

在 rustls 配置里设置 `alpn_protocols` 后，握手结束即可查询协商结果：

```rust
let proto = tls.alpn_protocol();
```

## 拆分读写

握手完成后可以把 `TlsStream` 拆成两半，让读与写各自推进：

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` 只接收一个 `FnOnce(S) -> (R, W)`，因此 TLS 层不依赖具体套接字类型，任何能拆分传输的闭包都可以。

两半共享 TLS 状态与两个方向的单核门：读取密文只占用读门，发送记录只占用写门，一端等待网络时另一端仍能发送。每半都提供 `is_ktls_offloaded`、`user_tls_size` 与 `alpn_protocol`。拆分后的 ALPN 由一字节缓存回答，`h2`、`http/1.1` 之外的协议只在拆分前由 `TlsStream` 报告。

以下完整可运行示例对应 `examples/tls_echo.rs`：

```rust
//! 通过 TLS 监听器与 TLS 客户端回显一份载荷。
//!
//! 程序运行在确定性内存后端上：证书在进程内生成，两端握手都由单核执行器
//! 轮询推进，因此打印出的载荷长度在任何平台上都一致。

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

/// 自签名证书携带的服务端名称。
const SERVER_NAME: &str = "localhost";

/// 客户端发送并期望回传的字节数。
const PAYLOAD_LEN: usize = 64 * 1024;

/// 构造同一张自签名证书的客户端与服务端配置。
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
    // 服务端接受一条连接，读取一份载荷并原样回传。
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // 客户端先关闭；在此之前回显数据仍可读。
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

    // 客户端的关闭通知结束服务端读取，服务端在传输关闭前
    // 发出自己的关闭通知。
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## 性能评测明细

${ ./bench/detail.md }
