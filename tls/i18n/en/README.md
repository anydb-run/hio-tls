# hio_tls

The TLS layer of hio. It directly drives the unbuffered state machine of [rustls](https://docs.rs/rustls), running on any `AsyncReadRentVec + AsyncWriteRentVec` stream, eliminating the need for a persistent 16 KB send/receive buffer per connection.

Ciphertext is read into a buffer-pool block and handed to rustls in place; the decrypted plaintext is written straight into the caller's buffer. Once a block is exhausted it is returned to the pool immediately. Idle keep-alive connections occupy no buffer blocks; the userspace state machine is about 1.2 KB.

The feature is disabled by default. Once `ktls` is enabled on Linux, send/receive keys are handed off to the kernel as soon as the handshake completes: record protection moves into the socket, user-space TLS memory drops to 0, and zero-copy senders such as `send_file` can operate directly on the encrypted connection. `ktls_compiled()` reports at compile time whether the current build has this capability, without probing the kernel.

## Performance Evaluation

${ ./bench.md }

## Core Features

- Unbuffered state machine: a connection retains only rustls's state and key schedule, with no growable record double buffer.
- Zero footprint when idle: the ciphertext window (`rx_buf`) and the pending plaintext (`PlainBuf`) are two independent on-demand blocks. Each is returned to `BufPool` immediately upon draining or going idle, bringing `live_block_cnt` back to 0. The ciphertext window grows on demand from a 4 KB base.
- Record-level streaming I/O: a single read processes one record; large-buffer writes are automatically split into multiple records and batched in a single call to send up to 64 KB. The batched ciphertext is written out as a single pooled block via one `write_all` call. Residual plaintext from small buffers is carried over to the next read; when the staging window is also full, already-decrypted records inside rustls are likewise held for the next read rather than blocking on the transport.
- Clean half-close: the userspace `shutdown` path sends `close_notify` before closing the underlying write direction; after the peer closes, reads return 0, and truncation reports `UnexpectedEof`.
- Kernel offload: under the `ktls` feature, the transport's `AsKtlsFd` reports `ktls_supported()` and the raw descriptor; once the handshake completes and there is no residual data, keys are passed to the driver's `install_ktls`, which installs kTLS. If the transport or kernel does not support it, the connection seamlessly remains in user space. This crate does not directly depend on `hio_linux_sys`.
- Pass-through and zero coupling: `TlsStream` forwards `AsDriverSock`, so `hio_fs::send_file` can write directly onto a TLS stream. This crate does not directly couple the idle batch-listening feature; when idle, callers can retrieve the underlying `TcpStream` and `TlsState` via `into_parts` / `from_parts` and hand them off to `hio_tcp::idle::IdleTcpSet` for management.
- ALPN negotiation: `alpn_protocol` returns the application protocol selected during the handshake; common protocols and custom protocols of up to 14 bytes are stored inline in a 16-byte compact layout, while longer protocols automatically fall back to slim-box storage. `TlsStream`, `TlsSplit`, and `TlsState` remain fully preserved after kernel offloading.
- Error fidelity: `TlsError::Io` carries `hio_trait::IoError` directly; the underlying error kind and original code are not lost when mapping to `io::Error`, and the conversion is allocation-free.
- Full-duplex split: `into_split_with` splits the connection into `TlsReadHalf` and `TlsWriteHalf` based on a caller-provided closure; both deref to `TlsSplit<R, W>`, sharing the same TLS state with one spinlock per direction so that reads and writes can proceed concurrently. `TlsSplit` provides `is_ktls_offloaded`, `user_tls_size`, and `alpn_protocol`.

## Semantics After Kernel Offload

Once record protection is delegated to the kernel, userspace no longer parses any TLS records, giving rise to three differences:

- The Linux kTLS path identifies and consumes the 2-byte TLS `close_notify` alert, cleanly converting the `EIO` caused by a peer's graceful shutdown into an EOF `Ok(0)` while preserving all other genuine `EIO` errors. Other unhandled control records (such as TLS 1.3 `NewSessionTicket`) are still surfaced via `EIO`; if the offloaded server side is read by the peer using a plain `recv`/`read`, `send_tls13_tickets = 0` should be set.
- The kernel cannot proactively send `close_notify`; post-offload `shutdown` performs only a TCP half-close.
- KeyUpdate and the session ticket cache are released together with the userspace state machine. The kernel decrypts records; `KeyUpdate` and `NewSessionTicket` do not return to userspace, and kTLS has no interface for installing new keys. Therefore, an offloaded connection does not follow `KeyUpdate` and does not track the confidentiality limit of the cipher suite; long-lived connections must re-establish themselves before reaching the limit, or remain on userspace TLS.

## File layout

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract`, and `KtlsState`. Split by responsibility into `connector.rs` (client and server entry points), `state.rs` (state machine and record window), `record/` (record encryption/decryption: dispatch in `mod.rs`, decryption in `decrypt.rs`, encryption in `encrypt.rs`), `drive.rs` (transport driving), `rw.rs` (read/write transport), `handshake.rs` (handshaking, refreshing, and closing), `split.rs` (`TlsSplit` and read/write halves), `sni.rs` (incremental ClientHello SNI sniffing and slice parser), `ktls.rs` (kernel offloading), and `idle.rs` (`TlsState` and assembly/disassembly entry points).
- `src/ktls.rs`: pure-Rust conversion of traffic keys to `KtlsKey`; offload detection and socket installation belong to the `AsKtlsFd` transport contract, and this crate does not name any platform-specific crate.
- `src/error.rs`: `TlsError` and its mapping to `io::Error`; the `Io` variant preserves `hio_trait::IoError` as-is.
- `examples/tls_echo.rs`: a complete demo of handshake, echo, and close; `examples/sni_resolver.rs` demonstrates a handshake where the SNI resolution callback supplies the configuration.

## Usage and interfaces

Clients use `TlsConnector::connect`; servers use `TlsAcceptor::accept`. Both accept any stream implementing `TlsIo`, and both are clonable. The `Rc<BufPool>` passed at construction provides the per-stream window, sharing the same 1 Hz reclaim cycle as the core buffer.

In a regular build, `TlsIo` is equivalent to `AsyncReadRentVec + AsyncWriteRentVec`; on Linux with `ktls` enabled, it additionally requires `AsKtlsFd`. `TlsStream::get_ref` borrows the underlying transport.

When the certificate varies by SNI, use `TlsAcceptor::accept_with_resolver`. It reads the first ClientHello into a pooled buffer, waits for the resolution callback with the hostname supplied by the client, then passes the same buffer to the handshake, so ciphertext is not read again. If the callback returns `None`, the connection is terminated with `TlsError::NoCertificate`.

The following example corresponds to `examples/sni_resolver.rs`:

```rust
//! Resolve server configuration from SNI in a simulated TLS connection.
//!
//! Certificates are generated in-process; the resolution callback sees the hostname
//! supplied by the client. The server reads one payload then closes the connection.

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

/// The server name carried by the self-signed certificate.
const SERVER_NAME: &str = "tenant.example.com";

/// Bytes sent by the client.
const PAYLOAD: &[u8] = b"ping";

/// Construct the client and server configurations for the same self-signed certificate.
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

`parse_client_hello_sni` exposes the same slice parser for QUIC `CRYPTO` stream reuse: pass in the ClientHello handshake body (excluding the 1-byte type and 3-byte length) and it reads the first DNS name.

Caching policy is the caller's responsibility; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) provides a single-core certificate cache on top of this hook.

To enable kernel offload, first turn on key extraction, then enable the `ktls` feature in your Linux build:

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

## Kernel offload state

`TlsStream::ktls_state()` indicates how far this connection has progressed; `is_ktls_offloaded()` is equivalent to `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: still userspace TLS—`ktls` is not in the build, the transport cannot obtain a raw descriptor, the kernel has no `tls` module, or the userspace state machine still holds records that have not been drained;
- `CipherUnsupported`: the negotiated cipher suite has no kernel record format, so even if the kernel can offload other suites, it remains in userspace;
- `Offloaded`: the kernel takes over record protection, and the userspace state machine has been released;
- `Failed`: the key handoff has already taken away the userspace state machine but installation failed, and the connection reports errors as `ConnectionAborted` from then on.

`hio_trait::Cap::ktls` describes "available at compile time and detection time", while `KtlsState` describes "how far this particular stream has actually progressed" — do not conflate the two. `USER_TLS_SIZE` is the byte cap for a user-space connection state machine, and `user_tls_size` returns the stream's current usage, which becomes 0 after offload.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret`, and `ktls_key_of_raw` expose the rustls version, cipher suite, and the conversion from traffic keys to their kTLS representation; they are used only when constructing the driver-side installation parameters.

After setting `alpn_protocols` in the rustls configuration, the negotiated result can be queried once the handshake completes:

```rust
let proto = tls.alpn_protocol();
```

## Splitting Read and Write

After the handshake completes, `TlsStream` can be split into two halves so that reads and writes advance independently:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` accepts only a single `FnOnce(S) -> (R, W)`, so the TLS layer does not depend on a concrete socket type; any closure capable of splitting the transport will work.

Both halves share the TLS state and the single-core gates for each direction: reading ciphertext acquires only the read gate, and sending records acquires only the write gate, so one side can still send while the other is waiting on the network. Each half provides `is_ktls_offloaded`, `user_tls_size`, and `alpn_protocol`. Post-split ALPN is answered by a one-byte cache; protocols other than `h2` and `http/1.1` are reported only by `TlsStream` before the split.

The following fully runnable example corresponds to `examples/tls_echo.rs`:

```rust
//! Echo a payload through a TLS listener and a TLS client.
//!
//! The program runs on a deterministic in-memory backend: certificates are generated in-process, and the handshakes on both ends are
//! driven by polling through a single-core executor, so the printed payload length is the same on any platform.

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

/// The server name carried by the self-signed certificate.
const SERVER_NAME: &str = "localhost";

/// The number of bytes the client sends and expects to be echoed back.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Construct the client and server configurations for the same self-signed certificate.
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
    // The server accepts one connection, reads a payload, and echoes it back verbatim.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // The client closes first; before that, the echoed data is still readable.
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

    // The client's close notification ends the server's read, and the server sends its own close notification
    // before closing the transport.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Performance Benchmark Details

${ ./bench/detail.md }
