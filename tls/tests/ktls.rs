#![cfg(all(target_os = "linux", feature = "ktls", not(miri)))]

//! End-to-end checks of the kernel TLS offload on a real io_uring backend.
//!
//! Every test first completes a normal TLS handshake over a loopback pair. When
//! the host kernel loaded its `tls` upper layer the stream reports the offload,
//! drops the userspace machine and carries plaintext straight through the
//! socket; a kernel without the module keeps the userspace path, so the suite
//! passes either way and prints which branch it took.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{
  fs,
  future::Future,
  net::Ipv4Addr,
  path::Path,
  pin::pin,
  process,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use hio_buf::{BufPool, ReadRentExt, Slice, WriteRentExt};
use hio_exec::Executor;
use hio_fs::{File, send_file, write as write_file};
use hio_linux::LinuxDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock, TcpStream};
use hio_tls::{KtlsState, SecretExtract, TlsAcceptor, TlsConnector, TlsStream};
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, ErrorKind, IoDriver, IoError, SockCfg,
};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
  version::TLS12,
};
use rustls_graviola_quic::default_provider;

/// Wall-clock bound of one asynchronous operation.
const OP_TIMEOUT: Duration = Duration::from_secs(10);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(5);

/// Server name the self-signed certificate carries.
const SERVER_NAME: &str = "localhost";

/// Bytes moved by the bulk transfer.
const BULK_LEN: usize = 2 * 1024 * 1024;

/// Bytes of the file handed to the zero-copy transfer.
const FILE_LEN: usize = 256 * 1024;

/// Executor-side TLS stream over the Linux transport.
type TlsTcp = TlsStream<TcpStream<LinuxDriver>>;

/// Builds a self-signed certificate and the store that trusts it.
fn trust_anchor() -> (
  CertificateDer<'static>,
  PrivateKeyDer<'static>,
  RootCertStore,
) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  (cert_der, key, root_store)
}

/// Fresh pool for a test that does not inspect its block counts.
fn test_pool() -> Rc<BufPool> {
  Rc::new(BufPool::new())
}

/// Builds one client and one server configuration trusting a fresh certificate.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let (cert_der, key, root_store) = trust_anchor();
  let mut client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  client.enable_secret_extraction();
  let mut server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  server.enable_secret_extraction();
  // A session ticket would reach a plain `recv` peer as an undecodable record.
  server.send_tls13_tickets = 0;
  (Arc::new(client), Arc::new(server))
}

/// Builds a pair restricted to TLS 1.2, whose offload folds the sequence number
/// into the explicit nonce.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg_tls12() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let (cert_der, key, root_store) = trust_anchor();
  let mut client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_protocol_versions(&[&TLS12])
    .expect("TLS 1.2 protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  client.enable_secret_extraction();
  let mut server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_protocol_versions(&[&TLS12])
    .expect("TLS 1.2 protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  server.enable_secret_extraction();
  (Arc::new(client), Arc::new(server))
}

/// Drives one future to completion on the io_uring driver.
fn block_on<F: Future>(driver: &LinuxDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => {
        assert!(Instant::now() < deadline, "operation did not complete");
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
      }
    }
  }
}

/// Polls two futures side by side on the same driver.
fn block_on2<A, B>(driver: &LinuxDriver, first: A, second: B) -> (A::Output, B::Output)
where
  A: Future,
  B: Future,
{
  let mut first = pin!(first);
  let mut second = pin!(second);
  let mut first_out = None;
  let mut second_out = None;
  let mut cx = Context::from_waker(Waker::noop());
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    if first_out.is_none()
      && let Poll::Ready(out) = first.as_mut().poll(&mut cx)
    {
      first_out = Some(out);
    }
    if second_out.is_none()
      && let Poll::Ready(out) = second.as_mut().poll(&mut cx)
    {
      second_out = Some(out);
    }
    if let (Some(_), Some(_)) = (&first_out, &second_out) {
      return (
        first_out.take().expect("first future completed"),
        second_out.take().expect("second future completed"),
      );
    }
    assert!(
      Instant::now() < deadline,
      "driver operation did not complete"
    );
    driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
  }
}

/// Opens one loopback pair and runs both TLS handshakes.
fn handshake(
  driver: &Rc<LinuxDriver>,
  connector: &TlsConnector,
  acceptor: &TlsAcceptor,
) -> (TlsTcp, TlsTcp) {
  let core = NetCore::new(Rc::clone(driver));
  let listener =
    TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");
  let (client, server) = block_on2(
    driver,
    async {
      TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
        .connect(addr)
        .await
    },
    async { listener.accept().await.map(|(stream, _peer)| stream) },
  );
  let client = client.expect("connect");
  let server = server.expect("accept");
  let (client, server) = block_on2(
    driver,
    connector.connect(SERVER_NAME, client),
    acceptor.accept(server),
  );
  let client = client.expect("client handshake");
  let server = server.expect("server handshake");
  block_on(driver, listener.close()).expect("close listener");
  (client, server)
}

/// Reports whether the kernel lacks the requested offload or splice feature.
fn is_unsupported(err: &IoError) -> bool {
  matches!(err.kind(), ErrorKind::Unsupported | ErrorKind::InvalidInput)
    || err.raw_os_error() == Some(libc::EOPNOTSUPP)
}

/// Bytes the peer must receive from `stream`.
fn payload(len: usize) -> Vec<u8> {
  (0..len).map(|idx| (idx as u8).wrapping_mul(7)).collect()
}

/// Moves one bulk payload in each direction and checks both copies.
fn bulk_both_way(driver: &LinuxDriver, client: &mut TlsTcp, server: &mut TlsTcp) {
  let up = payload(BULK_LEN);
  let down = payload(BULK_LEN);
  let (client_up, server_down) = block_on2(
    driver,
    client.write_all(up.clone()),
    server.read_exact(vec![0u8; BULK_LEN]),
  );
  client_up.0.expect("client upload");
  let (res, server_down) = server_down;
  res.expect("server download");
  assert_eq!(server_down, up);
  let (server_up, client_down) = block_on2(
    driver,
    server.write_all(down.clone()),
    client.read_exact(vec![0u8; BULK_LEN]),
  );
  server_up.0.expect("server upload");
  let (res, client_down) = client_down;
  res.expect("client download");
  assert_eq!(client_down, down);
}

#[test]
fn handshake_offloads_when_the_kernel_supports_it() {
  let (driver, _wake) = LinuxDriver::new(&DriverCfg::new()).expect("Linux driver");
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg, test_pool());
  let acceptor = TlsAcceptor::new(server_cfg, test_pool());
  let (mut client, mut server) = handshake(&driver, &connector, &acceptor);
  let offloaded = client.is_ktls_offloaded();
  eprintln!("ktls_offload: {offloaded}");
  // The sink reports the same stage the boolean does, and a stream that stayed
  // on userspace TLS never claims a failed hand-off it did not attempt.
  assert_eq!(client.ktls_state() == KtlsState::Offloaded, offloaded);
  assert_eq!(
    server.ktls_state() == KtlsState::Offloaded,
    server.is_ktls_offloaded()
  );
  if offloaded {
    assert_eq!(client.user_tls_size(), 0, "the userspace machine is gone");
  } else {
    assert!(client.user_tls_size() > 0, "the userspace machine remains");
    assert_ne!(
      client.ktls_state(),
      KtlsState::Failed,
      "an attempted hand-off would have poisoned the stream"
    );
  }

  // A multi-megabyte record stream crosses the pair in both directions.
  bulk_both_way(&driver, &mut client, &mut server);

  block_on(&driver, client.shutdown()).expect("client shutdown");
  block_on(&driver, server.shutdown()).expect("server shutdown");
}

#[test]
fn tls12_handshake_offloads_and_moves_bulk() {
  let (driver, _wake) = LinuxDriver::new(&DriverCfg::new()).expect("Linux driver");
  let (client_cfg, server_cfg) = pair_cfg_tls12();
  let connector = TlsConnector::new(client_cfg, test_pool());
  let acceptor = TlsAcceptor::new(server_cfg, test_pool());
  let (mut client, mut server) = handshake(&driver, &connector, &acceptor);
  if !client.is_ktls_offloaded() {
    eprintln!("tls12_offload: kernel offload unavailable, skipped");
    return;
  }
  assert_eq!(client.user_tls_size(), 0, "the userspace machine is gone");
  assert_eq!(server.user_tls_size(), 0, "the userspace machine is gone");

  // TLS 1.2 AES-GCM lets the kernel publish the explicit nonce, so this path
  // exercises the sequence number folded into the vector on both directions.
  bulk_both_way(&driver, &mut client, &mut server);

  block_on(&driver, client.shutdown()).expect("client shutdown");
  block_on(&driver, server.shutdown()).expect("server shutdown");
}

#[test]
fn send_file_crosses_an_offloaded_stream() {
  let (driver, _wake) = LinuxDriver::new(&DriverCfg::new()).expect("Linux driver");
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg, test_pool());
  let acceptor = TlsAcceptor::new(server_cfg, test_pool());
  let (client, mut server) = handshake(&driver, &connector, &acceptor);
  if !client.is_ktls_offloaded() {
    eprintln!("send_file: kernel offload unavailable, skipped");
    return;
  }

  let path = format!("/tmp/hio_tls_send_file_{}.bin", process::id());
  let body = payload(FILE_LEN);
  block_on(&driver, write_file(&driver, &path, &body)).expect("seed file");
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path)).expect("open file");

  // The reader runs on its own task, so a full socket buffer cannot block the
  // sender before the peer drains it.
  let exec = Executor::new(Rc::clone(&driver));
  let reader = exec.spawn(async move { server.read_exact(vec![0u8; FILE_LEN]).await });
  let sent = exec.block_on(send_file::<LinuxDriver, _, _>(
    &file,
    &client,
    0,
    FILE_LEN as u64,
  ));
  match sent {
    Ok(cnt) => {
      assert_eq!(cnt, FILE_LEN as u64);
      let (res, got) = exec.block_on(reader).expect("reader task");
      res.expect("receive the file");
      assert_eq!(got, body);
    }
    Err(err) if is_unsupported(&err) => {
      eprintln!("send_file: kernel refused the plaintext transfer, skipped");
    }
    Err(err) => panic!("send_file failed: {err}"),
  }
  block_on(&driver, file.close()).expect("close file");
  let _ = fs::remove_file(Path::new(&path));
}

#[test]
fn write_crosses_an_offloaded_stream() {
  let (driver, _wake) = LinuxDriver::new(&DriverCfg::new()).expect("Linux driver");
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg, test_pool());
  let acceptor = TlsAcceptor::new(server_cfg, test_pool());
  let (mut client, mut server) = handshake(&driver, &connector, &acceptor);
  if !client.is_ktls_offloaded() {
    eprintln!("write: kernel offload unavailable, skipped");
    return;
  }

  let body = payload(FILE_LEN);
  let exec = Executor::new(Rc::clone(&driver));
  let reader = exec.spawn(async move { server.read_exact(vec![0u8; FILE_LEN]).await });
  // One zero-copy call may stop at a TLS record boundary, exactly like a plain
  // `send`, so the loop drives the payload through in several pieces.
  let mut sent = 0;
  let mut data = body.clone();
  while sent < FILE_LEN {
    let view = Slice::new(data, sent, FILE_LEN).expect("valid payload slice");
    let (res, view) = exec.block_on(client.write(view));
    data = view.into_inner();
    match res {
      Ok(0) => panic!("write returned 0 before the payload finished"),
      Ok(cnt) => sent += cnt,
      Err(err) if is_unsupported(&err) => {
        eprintln!("write: kernel refused zero-copy on a kTLS socket, skipped");
        return;
      }
      Err(err) => panic!("write failed: {err}"),
    }
  }
  let (res, got) = exec.block_on(reader).expect("reader task");
  res.expect("receive the zero-copy payload");
  assert_eq!(got, body);
}

#[test]
fn accept_with_sni_survives_kernel_offload() {
  let (driver, _wake) = LinuxDriver::new(&DriverCfg::new()).expect("Linux driver");
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg, test_pool());
  let acceptor = TlsAcceptor::new(server_cfg, test_pool());
  let core = NetCore::new(Rc::clone(&driver));
  let listener =
    TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");
  let (client, server) = block_on2(
    &driver,
    async {
      TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
        .connect(addr)
        .await
    },
    async { listener.accept().await.map(|(stream, _peer)| stream) },
  );
  let (client, server) = block_on2(
    &driver,
    connector.connect(SERVER_NAME, client.expect("connect")),
    acceptor.accept_with_sni(server.expect("accept")),
  );
  let _client = client.expect("client handshake");
  let (_server, sni) = server.expect("server handshake");
  assert_eq!(sni.as_deref(), Some(SERVER_NAME));
  block_on(&driver, listener.close()).expect("close listener");
}

#[test]
fn ktls_close_notify_reads_as_clean_eof() {
  let (driver, _wake) = LinuxDriver::new(&DriverCfg::new()).expect("Linux driver");
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg, test_pool());
  let acceptor = TlsAcceptor::new(server_cfg, test_pool());
  let (mut client, mut server) = handshake(&driver, &connector, &acceptor);
  if !client.is_ktls_offloaded() || !server.is_ktls_offloaded() {
    eprintln!("close_notify: kernel offload unavailable, skipped");
    return;
  }

  let exec = Executor::new(Rc::clone(&driver));
  let sender = exec.spawn(async move {
    let (res, _) = server.write(b"bye".to_vec()).await;
    res.expect("write before shutdown");
    server.shutdown().await.expect("send TLS close_notify");
  });

  let (res, buf) = exec.block_on(client.read(vec![0u8; 8]));
  let cnt = res.expect("read payload before close_notify");
  assert_eq!(&buf[..cnt], b"bye");

  let (res, _) = exec.block_on(client.read(vec![0u8; 8]));
  assert_eq!(res.expect("kTLS close_notify must converge to Ok(0)"), 0);
  let (res, _) = exec.block_on(client.read(vec![0u8; 8]));
  assert_eq!(res.expect("repeated EOF read must remain Ok(0)"), 0);

  exec.block_on(sender).expect("sender task");
}
