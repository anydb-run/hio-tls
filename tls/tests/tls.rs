//! Handshake, transfer and lifetime behaviour of the unbuffered TLS stream.
//!
//! Every network test runs on the deterministic in-memory backend: both
//! handshakes are polled side by side over the mock fabric, and no host socket
//! is opened. The certificate is generated in-process, so the suite needs no
//! fixture on disk.
//!
//! The pure checks run under Miri as well; the handshake tests drive the ring
//! provider, whose assembly implementations Miri cannot execute, so they are
//! skipped there.

use std::io::{Error as StdIoError, ErrorKind};

use hio_buf::{BufPool, SizeClass};
use hio_tls::{TlsError, USER_TLS_SIZE};
use hio_trait::{ErrorKind as IoKind, IoError};
use rustls::Error;

/// Bytes an idle connection may occupy, transport aside.
const IDLE_MAX: usize = 2048;

/// Buffer classes a drained connection must leave untouched.
const CLASS_LI: [SizeClass; 5] = [
  SizeClass::K1,
  SizeClass::K2,
  SizeClass::K4,
  SizeClass::K16,
  SizeClass::K64,
];

#[test]
fn tls_error_maps_to_io_kind() {
  assert_eq!(
    StdIoError::from(TlsError::InvalidDnsName).kind(),
    ErrorKind::InvalidInput
  );
  assert_eq!(
    StdIoError::from(TlsError::UnexpectedEof).kind(),
    ErrorKind::UnexpectedEof
  );
  assert_eq!(
    StdIoError::from(TlsError::RecordOverflow).kind(),
    ErrorKind::InvalidData
  );
  assert_eq!(
    StdIoError::from(TlsError::HandshakeIncomplete).kind(),
    ErrorKind::NotConnected
  );
  assert_eq!(
    StdIoError::from(TlsError::UnsupportedKtls).kind(),
    ErrorKind::Unsupported
  );
  // A transport failure keeps its own kind instead of being wrapped again.
  let inner = IoError::from(ErrorKind::ConnectionReset);
  assert_eq!(
    StdIoError::from(TlsError::Io(inner)).kind(),
    ErrorKind::ConnectionReset
  );
}

#[test]
fn io_error_round_trips_through_tls_error() {
  // A backend-built kind and raw code must survive a `TlsError` round trip
  // unchanged instead of being re-derived from the errno.
  let inner = IoError::from_os(IoKind::InvalidData, 5);
  let back = IoError::from(TlsError::from(inner));
  assert_eq!(back.kind(), IoKind::InvalidData);
  assert_eq!(back.raw_os_error(), Some(5));
}

#[test]
fn a_rustls_error_maps_to_invalid_data() {
  let err = StdIoError::from(TlsError::Rustls(Error::General(
    "record layer failure".to_string(),
  )));
  assert_eq!(err.kind(), ErrorKind::InvalidData);
}

#[test]
fn a_drained_pool_holds_no_block() {
  let pool = BufPool::new();
  for class in CLASS_LI {
    let buf = pool.alloc(class);
    assert_eq!(pool.live_block_cnt(class), 1, "one borrowed block");
    drop(buf);
    assert_eq!(pool.live_block_cnt(class), 0, "the block returned");
  }
}

/// The userspace machine must leave room for the transport inside the budget.
const _: () = assert!(USER_TLS_SIZE < IDLE_MAX);

#[cfg(not(miri))]
mod wire {
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  use std::sync::Arc;
  use std::{
    cell::RefCell,
    future::Future,
    io,
    mem::size_of,
    net::SocketAddr,
    pin::{Pin, pin},
    ptr,
    rc::Rc,
    task::{Context, Poll, Waker},
  };

  use hio_buf::{BufPool, ReadRentExt, SizeClass, WriteRentExt};
  use hio_exec::Executor;
  use hio_mock::MockDriver;
  use hio_net::{NetCore, Unbound};
  use hio_tcp::TcpStream;
  use hio_tls::{
    SecretExtract, SniResolve, TlsAcceptor, TlsConnector, TlsError as HioTlsTlsError, TlsStream,
  };
  use hio_trait::{
    AsDriverSock, AsyncReadManaged, AsyncReadRent, AsyncReadRentVec, AsyncReadable, AsyncWriteRent,
    AsyncWriteRentVec, Domain, DriverCfg, IoError, IoResult, NetDriver, SockCfg, SockType,
    TcpDriver,
  };
  use rustls::{
    ClientConfig, RootCertStore, ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
  };
  use rustls_graviola_quic::default_provider;

  use crate::{CLASS_LI, IDLE_MAX, USER_TLS_SIZE};

  /// Listener backlog of every mock listener.
  const BACKLOG: i32 = 128;

  /// Loop steps one driven future may spend before the test fails.
  const STEP_MAX: usize = 8_000_000;

  /// Bytes one full-duplex direction moves.
  const BULK_LEN: usize = 1024 * 1024;

  /// Bytes per record in the full-duplex transfer.
  const CHUNK_LEN: usize = 8 * 1024;

  /// Plaintext one `write` call batches at most: four records capped so their
  /// sealed ciphertext fills one 64 KiB block exactly.
  const WRITE_BATCH_MAX: usize = 4 * (16 * 1024 - (5 + 8 + 16));

  /// Payload sizes one batched write must carry.
  const BATCH_LEN_LI: [usize; 4] = [32 * 1024, 48 * 1024, 64 * 1024, 128 * 1024];

  /// Empty leading entries used to push a vector past the stack table.
  const EMPTY_LEAD_CNT: usize = 16;

  /// Server name the self-signed certificate carries.
  const SERVER_NAME: &str = "localhost";

  /// One TLS stream over the mock TCP transport.
  type MockTls = TlsStream<TcpStream<MockDriver>>;

  /// Fresh pool for a test that does not inspect its block counts.
  fn test_pool() -> Rc<BufPool> {
    Rc::new(BufPool::new())
  }

  /// Builds one client and one server configuration trusting a fresh
  /// self-signed certificate.
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
    pair_cfg_with(true)
  }

  /// Builds a pair whose configurations include traffic-secret extraction only
  /// when `extract` is set.
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for the crypto provider"
  )]
  fn base_cfg(extract: bool) -> (ClientConfig, ServerConfig) {
    let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
    let mut root_store = RootCertStore::empty();
    root_store.add(cert_der.clone()).expect("trust anchor");
    let mut client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
      .with_safe_default_protocol_versions()
      .expect("safe protocol versions")
      .with_root_certificates(root_store)
      .with_no_client_auth();
    let mut server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
      .with_safe_default_protocol_versions()
      .expect("safe protocol versions")
      .with_no_client_auth()
      .with_single_cert(vec![cert_der], key)
      .expect("server configuration");
    if extract {
      client.enable_secret_extraction();
      server.enable_secret_extraction();
    }
    (client, server)
  }

  /// Wraps a fresh pair in shared handles.
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  fn pair_cfg_with(extract: bool) -> (Arc<ClientConfig>, Arc<ServerConfig>) {
    let (client, server) = base_cfg(extract);
    (Arc::new(client), Arc::new(server))
  }

  /// Builds a pair that offers the given application protocols.
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  fn pair_cfg_alpn(
    client_proto: &[&[u8]],
    server_proto: &[&[u8]],
  ) -> (Arc<ClientConfig>, Arc<ServerConfig>) {
    let (mut client, mut server) = base_cfg(true);
    client.alpn_protocols = client_proto.iter().map(|proto| proto.to_vec()).collect();
    server.alpn_protocols = server_proto.iter().map(|proto| proto.to_vec()).collect();
    (Arc::new(client), Arc::new(server))
  }

  /// Wildcard loopback address of the mock fabric.
  fn any_addr() -> SocketAddr {
    "127.0.0.1:0".parse().expect("wildcard address")
  }

  /// Opens and adopts one listening mock socket.
  fn open_listener(driver: &Rc<MockDriver>) -> (hio_mock::MockSock, SocketAddr) {
    let unbound = driver
      .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
      .expect("open listener handle");
    let listener = driver.sock_adopt(unbound).expect("adopt listener");
    driver
      .tcp_bind(&listener, any_addr())
      .expect("bind listener");
    driver.tcp_listen(&listener, BACKLOG).expect("listen");
    let addr = driver.tcp_local_addr(&listener).expect("listener address");
    (listener, addr)
  }

  /// Creates one connected client/server pair over the mock fabric.
  fn open_pair(driver: &Rc<MockDriver>) -> (TcpStream<MockDriver>, TcpStream<MockDriver>) {
    let (listener, addr) = open_listener(driver);
    let core = NetCore::new(Rc::clone(driver));
    let client = block_on(driver, TcpStream::connect(core.clone(), addr)).expect("connect client");
    let (raw, _peer) =
      block_on(driver, driver.tcp_accept_unbound(&listener)).expect("accept connection");
    let unbound = Unbound::from_raw(raw);
    let server = TcpStream::from_unbound(core, unbound).expect("adopt accepted handle");
    (client, server)
  }

  /// Drives one future to completion between loop steps.
  fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..STEP_MAX {
      if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
        return out;
      }
      let _ = driver.tick();
    }
    panic!("mock TLS operation did not finish");
  }

  /// Polls one future once and reports the outcome.
  fn poll_once<F: Future>(fut: Pin<&mut F>) -> Poll<F::Output> {
    let mut cx = Context::from_waker(Waker::noop());
    fut.poll(&mut cx)
  }

  /// Polls both handshakes side by side on the same loop.
  fn block_on2<A, B>(driver: &MockDriver, first: A, second: B) -> (A::Output, B::Output)
  where
    A: Future,
    B: Future,
  {
    let mut first = pin!(first);
    let mut second = pin!(second);
    let mut first_out = None;
    let mut second_out = None;
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..STEP_MAX {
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
          first_out.take().expect("first handshake completed"),
          second_out.take().expect("second handshake completed"),
        );
      }
      let _ = driver.tick();
    }
    panic!("mock TLS handshake did not finish");
  }

  /// Runs both handshakes of one mock pair and returns the TLS streams.
  #[expect(
    clippy::type_complexity,
    reason = "the two streams are the pair the mock handshake hands back"
  )]
  fn handshake(
    driver: &MockDriver,
    connector: &TlsConnector,
    acceptor: &TlsAcceptor,
    client: TcpStream<MockDriver>,
    server: TcpStream<MockDriver>,
  ) -> (
    TlsStream<TcpStream<MockDriver>>,
    TlsStream<TcpStream<MockDriver>>,
  ) {
    let (client, server) = block_on2(
      driver,
      connector.connect(SERVER_NAME, client),
      acceptor.accept(server),
    );
    (
      client.expect("client handshake"),
      server.expect("server handshake"),
    )
  }

  /// Sends `data` in records of at most one chunk.
  async fn send<S: AsyncWriteRent>(stream: &mut S, data: &[u8]) -> IoResult<()> {
    let mut off = 0;
    while off < data.len() {
      let end = (off + CHUNK_LEN).min(data.len());
      let mut buf = data[off..end].to_vec();
      while !buf.is_empty() {
        let (res, back) = stream.write(buf).await;
        let cnt = res?;
        buf = back;
        if cnt == 0 {
          return Err(io::ErrorKind::WriteZero.into());
        }
        buf.drain(..cnt);
        off += cnt;
      }
    }
    Ok(())
  }

  /// Reads exactly `dst.len()` bytes.
  async fn recv<S: AsyncReadRent>(stream: &mut S, dst: &mut [u8]) -> IoResult<()> {
    let mut off = 0;
    while off < dst.len() {
      let mut buf = vec![0u8; dst.len() - off];
      let (res, back) = stream.read(buf).await;
      let cnt = res?;
      buf = back;
      if cnt == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
      }
      dst[off..off + cnt].copy_from_slice(&buf[..cnt]);
      off += cnt;
    }
    Ok(())
  }

  /// Sends `data` with one `write` call and drains any remainder afterwards.
  async fn write_batched<S: AsyncWriteRent>(stream: &mut S, data: &[u8]) -> IoResult<usize> {
    let (res, back) = stream.write(data.to_vec()).await;
    let cnt = res?;
    drop(back);
    if cnt < data.len() {
      let (res, back) = stream.write_all(data[cnt..].to_vec()).await;
      res?;
      drop(back);
    }
    Ok(cnt)
  }

  /// Reads exactly `dst.len()` bytes into `dst`.
  async fn read_filled<S: AsyncReadRent>(stream: &mut S, dst: &mut [u8]) -> IoResult<()> {
    let (res, back) = stream.read_exact(dst.to_vec()).await;
    res?;
    dst.copy_from_slice(&back[..dst.len()]);
    Ok(())
  }

  /// Sends one payload through a single `write` and verifies it end to end.
  fn assert_batched_write<W: AsyncWriteRent, R: AsyncReadRent>(
    driver: &MockDriver,
    wr: &mut W,
    rd: &mut R,
    pool: &BufPool,
    len: usize,
  ) {
    let data = payload(len, 0x5d);
    let cnt = block_on(driver, write_batched(wr, &data)).expect("batched write");
    assert_eq!(
      cnt,
      len.min(WRITE_BATCH_MAX),
      "one write must batch up to {WRITE_BATCH_MAX} bytes"
    );
    let mut got = vec![0u8; data.len()];
    block_on(driver, read_filled(rd, &mut got)).expect("exact read");
    assert_eq!(got, data, "the peer must observe every byte in order");
    for class in CLASS_LI {
      assert_eq!(pool.live_block_cnt(class), 0, "no idle block may remain");
    }
  }

  /// Payload byte at `idx`, distinct per direction.
  fn byte_of(idx: usize, seed: u8) -> u8 {
    (idx as u8).wrapping_mul(31).wrapping_add(seed)
  }

  /// Builds `len` bytes of deterministic payload.
  fn payload(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|idx| byte_of(idx, seed)).collect()
  }

  #[test]
  fn a_round_trip_carries_data_and_closes_cleanly() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
    let (client, server) = open_pair(&driver);
    let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

    assert!(!client.is_ktls_offloaded());
    assert_eq!(client.user_tls_size(), USER_TLS_SIZE);

    let request = b"GET / HTTP/1.1\r\n\r\n";
    block_on(&driver, send(&mut client, request)).expect("send request");
    let mut got = vec![0u8; request.len()];
    block_on(&driver, recv(&mut server, &mut got)).expect("receive request");
    assert_eq!(got, request);

    let reply = b"HTTP/1.1 200 OK\r\n\r\n";
    block_on(&driver, send(&mut server, reply)).expect("send reply");
    let mut got = vec![0u8; reply.len()];
    block_on(&driver, recv(&mut client, &mut got)).expect("receive reply");
    assert_eq!(got, reply);

    // Each side announces end of input; the peer reports it as a clean end.
    block_on(&driver, client.shutdown()).expect("client shutdown");
    let (res, eof) = block_on(&driver, server.read(vec![0u8; 8]));
    assert_eq!(res.expect("read after close"), 0, "close_notify ends input");
    let (res, _back) = block_on(&driver, server.read(eof));
    assert_eq!(res.expect("second read after close"), 0);

    block_on(&driver, server.shutdown()).expect("server shutdown");
    drop((client, server));

    // Every record window went back to the pool.
    for class in CLASS_LI {
      assert_eq!(pool.live_block_cnt(class), 0, "no idle block may remain");
    }
  }

  #[test]
  fn idle_connection_fits_the_memory_budget() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

    let budget = size_of::<TlsStream<TcpStream<MockDriver>>>() + client.user_tls_size();
    assert!(
      budget < IDLE_MAX,
      "one idle TLS stream occupies {budget} bytes"
    );
    assert_eq!(server.user_tls_size(), USER_TLS_SIZE);
  }

  #[test]
  fn a_cancelled_read_breaks_the_stream_instead_of_losing_bytes() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

    block_on(&driver, send(&mut client, &payload(100, 0x44))).expect("send payload");
    {
      // The transfer is still in flight when the future is dropped.
      let mut fut = pin!(server.read(vec![0u8; 16]));
      assert!(
        poll_once(fut.as_mut()).is_pending(),
        "the read is in flight"
      );
    }
    let (res, _buf) = block_on(&driver, server.read(vec![0u8; 16]));
    assert_eq!(
      res
        .expect_err("a cancelled read desynchronises the stream")
        .kind(),
      io::ErrorKind::ConnectionAborted
    );
  }

  #[test]
  fn readable_fails_fast_on_a_poisoned_stream() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

    block_on(&driver, send(&mut client, &payload(64, 0x55))).expect("send payload");
    {
      // Dropping the parked read desynchronises the record stream.
      let mut fut = pin!(server.read(vec![0u8; 16]));
      assert!(
        poll_once(fut.as_mut()).is_pending(),
        "the read is in flight"
      );
    }

    let err = block_on(&driver, server.readable())
      .expect_err("a poisoned stream must not park on the transport");
    assert_eq!(err.kind(), io::ErrorKind::ConnectionAborted);
  }

  #[test]
  fn a_scattered_read_never_overruns_its_entry() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

    let body = payload(4096, 0x33);
    block_on(&driver, send(&mut client, &body)).expect("send payload");
    // The vector holds 200 bytes while one record carries 4096; the read must
    // stop at the vector and leave the rest for the next call.
    let (res, entry_li) = block_on(&driver, server.read_vec([vec![0u8; 100], vec![0u8; 100]]));
    let cnt = res.expect("scattered read");
    assert_eq!(cnt, 200, "the count may not exceed the entries");
    assert_eq!(entry_li[0], body[..100]);
    assert_eq!(entry_li[1], body[100..200]);

    let mut rest = vec![0u8; body.len() - 200];
    block_on(&driver, recv(&mut server, &mut rest)).expect("receive the remainder");
    assert_eq!(rest, body[200..], "no byte may be skipped");
  }

  #[test]
  fn shutdown_sends_close_notify_after_peer_close() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

    let body = payload(64, 0x6d);
    block_on(&driver, send(&mut client, &body)).expect("send payload");
    block_on(&driver, client.shutdown()).expect("client shutdown");

    // A one-byte read parks the rest of the record and leaves the peer close
    // notification inside the ciphertext window.
    let (res, back) = block_on(&driver, server.read(vec![0u8; 1]));
    assert_eq!(res.expect("partial read"), 1);
    assert_eq!(back[0], body[0]);

    // The pending notification must not stop our own from being sent.
    block_on(&driver, server.shutdown()).expect("server shutdown");
    let (res, _buf) = block_on(&driver, client.read(vec![0u8; 8]));
    assert_eq!(res.expect("client reads the close notification"), 0);
  }

  #[test]
  fn an_unexpected_eof_releases_the_ciphertext_window() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
    let (client, server) = open_pair(&driver);
    let (client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

    // Dropping the transport without a close notification truncates the stream.
    drop(client);
    let (res, _buf) = block_on(&driver, server.read(vec![0u8; 8]));
    assert_eq!(
      res.expect_err("truncation is an error").kind(),
      io::ErrorKind::UnexpectedEof
    );
    assert_eq!(
      pool.live_block_cnt(SizeClass::K4),
      0,
      "the ciphertext window returned to the pool"
    );
  }

  #[test]
  fn a_vector_beyond_the_stack_table_carries_every_entry() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

    let body = payload(100, 0x3e);
    let mut write_li: Vec<Vec<u8>> = (0..EMPTY_LEAD_CNT).map(|_| Vec::new()).collect();
    write_li.push(body[..10].to_vec());
    write_li.push(body[10..30].to_vec());
    write_li.push(body[30..60].to_vec());
    write_li.push(body[60..].to_vec());
    let (res, _back) = block_on(&driver, client.write_vec(write_li));
    assert_eq!(res.expect("scattered write"), body.len());

    let mut read_li: Vec<Vec<u8>> = (0..EMPTY_LEAD_CNT).map(|_| Vec::new()).collect();
    read_li.extend([vec![0u8; 10], vec![0u8; 20], vec![0u8; 30], vec![0u8; 40]]);
    let (res, read_li) = block_on(&driver, server.read_vec(read_li));
    assert_eq!(res.expect("scattered read"), body.len());
    let got: Vec<u8> = read_li.iter().flatten().copied().collect();
    assert_eq!(got, body);
  }

  #[test]
  fn offload_is_skipped_without_secret_extraction() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg_with(false);
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

    assert!(!client.is_ktls_offloaded());
    assert_eq!(client.user_tls_size(), USER_TLS_SIZE);
    assert_eq!(server.user_tls_size(), USER_TLS_SIZE);
  }

  #[test]
  fn offload_is_skipped_without_a_kernel_fd() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

    // The mock fabric exposes no kernel descriptor, so extraction alone cannot
    // move record protection out of userspace.
    assert!(!client.is_ktls_offloaded());
    assert_eq!(client.user_tls_size(), USER_TLS_SIZE);
    assert_eq!(server.user_tls_size(), USER_TLS_SIZE);
  }

  #[test]
  fn a_tls_stream_forwards_the_driver_handle() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (client, _server) = handshake(&driver, &connector, &acceptor, client, server);

    assert!(Rc::ptr_eq(client.driver(), client.get_ref().driver()));
    assert!(ptr::eq(
      client.driver_sock(),
      client.get_ref().driver_sock()
    ));
  }

  #[test]
  fn a_small_buffer_receives_a_large_record_in_order() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

    let body = payload(3000, 0x5a);
    block_on(&driver, send(&mut client, &body)).expect("send payload");
    let mut got = vec![0u8; body.len()];
    for slot in got.chunks_mut(1000) {
      let (res, back) = block_on(&driver, server.read(vec![0u8; slot.len()]));
      let cnt = res.expect("partial read");
      assert_eq!(cnt, slot.len(), "a partial read fills the caller buffer");
      slot.copy_from_slice(&back[..cnt]);
    }
    assert_eq!(got, body, "parked bytes keep their order");
  }

  #[test]
  fn full_duplex_transfer_moves_a_megabyte_each_way() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);
    let exec = Executor::with_driver_clock(Rc::clone(&driver));

    let up = payload(BULK_LEN, 0x11);
    let down = payload(BULK_LEN, 0x77);

    let client_task = exec.spawn({
      let mut stream = client;
      let up = up.clone();
      let down = down.clone();
      async move {
        let mut got = vec![0u8; down.len()];
        for (chunk_idx, chunk) in up.chunks(CHUNK_LEN).enumerate() {
          send(&mut stream, chunk).await?;
          let off = chunk_idx * CHUNK_LEN;
          let end = (off + chunk.len()).min(down.len());
          recv(&mut stream, &mut got[off..end]).await?;
        }
        stream.shutdown().await?;
        Ok::<_, IoError>(got)
      }
    });
    let server_task = exec.spawn({
      let mut stream = server;
      let up = up.clone();
      let down = down.clone();
      async move {
        let mut got = vec![0u8; up.len()];
        for (chunk_idx, chunk) in down.chunks(CHUNK_LEN).enumerate() {
          send(&mut stream, chunk).await?;
          let off = chunk_idx * CHUNK_LEN;
          let end = (off + chunk.len()).min(up.len());
          recv(&mut stream, &mut got[off..end]).await?;
        }
        stream.shutdown().await?;
        Ok::<_, IoError>(got)
      }
    });

    let (client_got, server_got) = exec
      .block_on(async {
        let client_got = client_task.await.expect("client task")?;
        let server_got = server_task.await.expect("server task")?;
        Ok::<_, IoError>((client_got, server_got))
      })
      .expect("full-duplex transfer");

    assert_eq!(client_got, down);
    assert_eq!(server_got, up);
    for class in CLASS_LI {
      assert_eq!(pool.live_block_cnt(class), 0, "no idle block may remain");
    }
  }

  /// Runs one handshake with the given ALPN offers and checks both sides.
  fn assert_alpn(client_proto: &[&[u8]], server_proto: &[&[u8]], expect: Option<&[u8]>) {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg_alpn(client_proto, server_proto);
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

    assert_eq!(client.alpn_protocol(), expect, "client protocol");
    assert_eq!(server.alpn_protocol(), expect, "server protocol");
    // The tag lives in padding next to `broken`, so the userspace machine and
    // the idle stream keep their size.
    assert_eq!(client.user_tls_size(), USER_TLS_SIZE);
    assert_eq!(server.user_tls_size(), USER_TLS_SIZE);
    // Two pointers for the machine slot and one flags word, so the idle stream
    // stays at the transport plus four words even with the protocol tag.
    assert!(size_of::<TlsStream<TcpStream<MockDriver>>>() <= 64);
  }

  #[test]
  fn alpn_reports_h2_on_client_and_server() {
    assert_alpn(
      &[b"h2".as_slice(), b"http/1.1".as_slice()],
      &[b"h2".as_slice()],
      Some(b"h2".as_slice()),
    );
  }

  #[test]
  fn alpn_reports_http11_when_only_http11_is_shared() {
    assert_alpn(
      &[b"h2".as_slice(), b"http/1.1".as_slice()],
      &[b"http/1.1".as_slice()],
      Some(b"http/1.1".as_slice()),
    );
  }

  #[test]
  fn alpn_reads_none_without_a_negotiation() {
    assert_alpn(&[], &[], None);
  }

  #[test]
  fn split_transfer_moves_full_duplex_payload() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg_alpn(&[b"h2".as_slice()], &[b"h2".as_slice()]);
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

    let (client_rd, client_wr) = client.into_split_with(TcpStream::into_split);
    let (server_rd, server_wr) = server.into_split_with(TcpStream::into_split);
    // The one-byte tag answers on each half, including after a kernel offload
    // would have dropped the rustls machine.
    for half_alpn in [
      client_rd.alpn_protocol(),
      client_wr.alpn_protocol(),
      server_rd.alpn_protocol(),
      server_wr.alpn_protocol(),
    ] {
      assert_eq!(half_alpn, Some(b"h2".as_slice()));
    }
    assert!(!client_rd.is_ktls_offloaded());
    assert!(!client_wr.is_ktls_offloaded());
    assert_eq!(client_rd.user_tls_size(), USER_TLS_SIZE);
    assert_eq!(client_wr.user_tls_size(), USER_TLS_SIZE);

    let exec = Executor::with_driver_clock(Rc::clone(&driver));
    let up = payload(BULK_LEN, 0x21);
    let down = payload(BULK_LEN, 0x8c);

    let client_wr_task = exec.spawn({
      let mut wr = client_wr;
      let up = up.clone();
      async move {
        send(&mut wr, &up).await?;
        wr.shutdown().await?;
        Ok::<_, IoError>(())
      }
    });
    let client_rd_task = exec.spawn({
      let mut rd = client_rd;
      let down = down.clone();
      async move {
        let mut got = vec![0u8; down.len()];
        recv(&mut rd, &mut got).await?;
        let (res, _buf) = rd.read(vec![0u8; 1]).await;
        if res? != 0 {
          return Err(io::ErrorKind::InvalidData.into());
        }
        Ok::<_, IoError>(got)
      }
    });
    let server_wr_task = exec.spawn({
      let mut wr = server_wr;
      let down = down.clone();
      async move {
        send(&mut wr, &down).await?;
        wr.shutdown().await?;
        Ok::<_, IoError>(())
      }
    });
    let server_rd_task = exec.spawn({
      let mut rd = server_rd;
      let up = up.clone();
      async move {
        let mut got = vec![0u8; up.len()];
        recv(&mut rd, &mut got).await?;
        let (res, _buf) = rd.read(vec![0u8; 1]).await;
        if res? != 0 {
          return Err(io::ErrorKind::InvalidData.into());
        }
        Ok::<_, IoError>(got)
      }
    });

    let (client_got, server_got) = exec
      .block_on(async {
        client_wr_task.await.expect("client writer")?;
        let client_got = client_rd_task.await.expect("client reader")?;
        server_wr_task.await.expect("server writer")?;
        let server_got = server_rd_task.await.expect("server reader")?;
        Ok::<_, IoError>((client_got, server_got))
      })
      .expect("split full-duplex transfer");

    assert_eq!(client_got, down);
    assert_eq!(server_got, up);
    for class in CLASS_LI {
      assert_eq!(pool.live_block_cnt(class), 0, "no idle block may remain");
    }
  }

  #[test]
  fn split_abort_poisons_the_other_half() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

    let (mut client_rd, mut client_wr) = client.into_split_with(TcpStream::into_split);
    // Both peer halves stay alive so only the local cancellation can abort the
    // shared machine.
    let (_server_rd, _server_wr) = server.into_split_with(TcpStream::into_split);

    // A read parked on the empty transport carries an abort guard, so dropping
    // the future desynchronises the machine shared with the write half.
    {
      let mut fut = pin!(client_rd.read(vec![0u8; 16]));
      assert!(
        poll_once(fut.as_mut()).is_pending(),
        "the read is in flight"
      );
    }

    // The sibling half must fail on its first poll, without touching the
    // transport or waiting for the peer.
    let mut fut = pin!(client_wr.write(vec![0u8; 4]));
    match poll_once(fut.as_mut()) {
      Poll::Ready((res, _buf)) => assert_eq!(
        res
          .expect_err("the poisoned stream refuses the write")
          .kind(),
        io::ErrorKind::ConnectionAborted
      ),
      Poll::Pending => panic!("the sibling half must fail without the transport"),
    }
  }

  /// Reads exactly `dst.len()` bytes through buffers far smaller than one
  /// record, so every record keeps a parked tail between calls.
  async fn recv_tiny<S: AsyncReadRent>(stream: &mut S, dst: &mut [u8]) -> IoResult<()> {
    const TINY: usize = 7;
    let mut off = 0;
    while off < dst.len() {
      let want = TINY.min(dst.len() - off);
      let mut buf = vec![0u8; want];
      let (res, back) = stream.read(buf).await;
      let cnt = res?;
      buf = back;
      match cnt {
        0 => return Err(io::ErrorKind::UnexpectedEof.into()),
        // A read never reports more than the offered capacity.
        _ if cnt > want => return Err(io::ErrorKind::InvalidData.into()),
        _ => {}
      }
      dst[off..off + cnt].copy_from_slice(&buf[..cnt]);
      off += cnt;
    }
    Ok(())
  }

  #[test]
  fn split_tiny_reads_keep_order_under_concurrent_sends() {
    // A reader that offers less than one record parks the tail of each record.
    // The sibling write half steps the same machine between the reader's
    // awaits, so it may park inbound plaintext first; the reader must deliver
    // that parked plaintext in order instead of consuming a later record or
    // waiting for more ciphertext.
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) = pair_cfg_alpn(&[b"h2".as_slice()], &[b"h2".as_slice()]);
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

    let (client_rd, client_wr) = client.into_split_with(TcpStream::into_split);
    let (server_rd, server_wr) = server.into_split_with(TcpStream::into_split);

    let exec = Executor::with_driver_clock(Rc::clone(&driver));
    let up = payload(BULK_LEN, 0x21);
    let down = payload(BULK_LEN, 0x8c);

    let client_wr_task = exec.spawn({
      let mut wr = client_wr;
      let up = up.clone();
      async move {
        send(&mut wr, &up).await?;
        wr.shutdown().await?;
        Ok::<_, IoError>(())
      }
    });
    let client_rd_task = exec.spawn({
      let mut rd = client_rd;
      let down = down.clone();
      async move {
        let mut got = vec![0u8; down.len()];
        recv_tiny(&mut rd, &mut got).await?;
        Ok::<_, IoError>(got)
      }
    });
    let server_wr_task = exec.spawn({
      let mut wr = server_wr;
      let down = down.clone();
      async move {
        send(&mut wr, &down).await?;
        wr.shutdown().await?;
        Ok::<_, IoError>(())
      }
    });
    let server_rd_task = exec.spawn({
      let mut rd = server_rd;
      let up = up.clone();
      async move {
        let mut got = vec![0u8; up.len()];
        recv_tiny(&mut rd, &mut got).await?;
        Ok::<_, IoError>(got)
      }
    });

    let (client_got, server_got) = exec
      .block_on(async {
        client_wr_task.await.expect("client writer")?;
        let client_got = client_rd_task.await.expect("client reader")?;
        server_wr_task.await.expect("server writer")?;
        let server_got = server_rd_task.await.expect("server reader")?;
        Ok::<_, IoError>((client_got, server_got))
      })
      .expect("split tiny-buffer transfer");

    assert_eq!(client_got, down);
    assert_eq!(server_got, up);
    for class in CLASS_LI {
      assert_eq!(pool.live_block_cnt(class), 0, "no idle block may remain");
    }
  }

  #[test]
  fn write_batches_multiple_record_up_to_batch_ceiling() {
    for len in BATCH_LEN_LI {
      let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
      let (client_cfg, server_cfg) = pair_cfg();
      let pool = Rc::new(BufPool::new());
      let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
      let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
      let (client, server) = open_pair(&driver);
      let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

      assert_batched_write(&driver, &mut client, &mut server, &pool, len);
    }
  }

  #[test]
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  fn write_batches_records_under_a_small_fragment_size() {
    // rustls splits one chunk into several records at these sizes; the batch
    // must offer each chunk the whole remaining block instead of one record's
    // window.
    for frag in [512, 4096] {
      let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
      let (mut client_cfg, mut server_cfg) = base_cfg(true);
      client_cfg.max_fragment_size = Some(frag);
      server_cfg.max_fragment_size = Some(frag);
      let pool = Rc::new(BufPool::new());
      let connector = TlsConnector::new(Arc::new(client_cfg), Rc::clone(&pool));
      let acceptor = TlsAcceptor::new(Arc::new(server_cfg), Rc::clone(&pool));
      let (client, server) = open_pair(&driver);
      let (mut client, mut server) = handshake(&driver, &connector, &acceptor, client, server);

      let data = payload(WRITE_BATCH_MAX, 0x5d);
      let cnt = block_on(&driver, write_batched(&mut client, &data)).expect("batched write");
      assert!(
        cnt > 16 * 1024,
        "fragment {frag} must still pack several records into one write: {cnt}"
      );
      assert!(cnt <= data.len(), "a write never claims more than offered");
      let mut got = vec![0u8; data.len()];
      block_on(&driver, read_filled(&mut server, &mut got)).expect("exact read");
      assert_eq!(got, data, "the peer must observe every byte in order");
    }
  }

  #[test]
  fn split_half_write_batches_multiple_records() {
    for len in BATCH_LEN_LI {
      let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
      let (client_cfg, server_cfg) = pair_cfg();
      let pool = Rc::new(BufPool::new());
      let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
      let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
      let (client, server) = open_pair(&driver);
      let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

      let (client_rd, mut client_wr) = client.into_split_with(TcpStream::into_split);
      let (mut server_rd, server_wr) = server.into_split_with(TcpStream::into_split);

      assert_batched_write(&driver, &mut client_wr, &mut server_rd, &pool, len);
      drop((client_rd, server_wr));
    }
  }

  #[test]
  fn an_invalid_name_is_refused_before_the_handshake() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, _server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let (client, _server) = open_pair(&driver);
    let err = block_on(&driver, connector.connect("not a name", client))
      .err()
      .expect("invalid name is refused");
    assert!(matches!(err, HioTlsTlsError::InvalidDnsName));
  }

  /// Runs one handshake pair and hands back the two TLS streams.
  fn handshake_pair(driver: &Rc<MockDriver>) -> (MockTls, MockTls) {
    let (client_cfg, server_cfg) = pair_cfg();
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(driver);
    handshake(driver, &connector, &acceptor, client, server)
  }

  #[test]
  fn state_parts_round_trip_keeps_the_stream_usable() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (mut client, server) = handshake_pair(&driver);

    let (io, state) = server.into_parts();
    assert!(!state.is_ktls_offloaded(), "the mock never offloads");
    assert!(state.user_tls_size() > 0, "userspace machine is alive");
    assert!(!state.has_buffered_read(), "nothing is parked yet");

    let mut server = TlsStream::from_parts(io, state);
    block_on(&driver, send(&mut client, b"ping")).expect("send plaintext");
    let (res, buf) = block_on(&driver, server.read(vec![0u8; 4]));
    let read = res.expect("read plaintext");
    assert_eq!(read, 4);
    assert_eq!(&buf[..read], b"ping");
  }

  #[test]
  fn readable_answers_once_the_peer_sent_plaintext() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (mut client, server) = handshake_pair(&driver);

    block_on(&driver, send(&mut client, b"x")).expect("send plaintext");
    assert!(block_on(&driver, server.readable()).is_ok());
    assert!(block_on(&driver, <MockTls as AsyncReadable>::readable(&server)).is_ok());
  }

  #[test]
  fn into_inner_ktls_refuses_a_userspace_stream() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (_client, server) = handshake_pair(&driver);
    assert!(
      server.into_inner_ktls().is_err(),
      "a userspace stream keeps its state machine"
    );
  }

  #[test]
  fn async_readable_reports_buffered_bytes_on_the_transport() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (mut client, server) = handshake_pair(&driver);

    let (mut io, state) = server.into_parts();
    block_on(&driver, send(&mut client, b"hello")).expect("send record");
    {
      let pending = block_on(&driver, io.fill_buf()).expect("fill transport window");
      assert!(
        !pending.is_empty(),
        "the underlying TCP window holds ciphertext"
      );
    }

    let mut server = TlsStream::from_parts(io, state);
    assert!(
      <MockTls as AsyncReadable>::has_buffered_read(&server),
      "AsyncReadable must observe bytes buffered in the inner transport"
    );
    assert!(block_on(&driver, <MockTls as AsyncReadable>::readable(&server)).is_ok());
    // Ciphertext parked in the transport must keep the userspace machine alive:
    // a kernel offload here would hand those bytes back as plaintext.
    assert!(
      !server.is_ktls_offloaded(),
      "a buffered transport defers the hand-off"
    );
    let (res, buf) = block_on(&driver, server.read(vec![0u8; 5]));
    assert_eq!(res.expect("read plaintext"), 5);
    assert_eq!(&buf[..5], b"hello");
  }

  #[test]
  fn server_accept_with_sni_reports_client_hostname() {
    let (client_cfg, server_cfg) = pair_cfg();
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let connector = TlsConnector::new(client_cfg, test_pool());
    let acceptor = TlsAcceptor::new(server_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (client, server) = block_on2(
      &driver,
      connector.connect("tenant-a.example.com", client),
      acceptor.accept_with_sni(server),
    );
    let _client = client.expect("client handshake");
    let (_server, sni) = server.expect("server handshake");
    assert_eq!(sni.as_deref(), Some("tenant-a.example.com"));
  }

  #[test]
  fn accept_with_resolver_picks_the_config_from_the_presented_sni() {
    let (client_cfg, server_cfg) = pair_cfg();
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let seen = RefCell::new(None);
    let (client, server) = open_pair(&driver);
    let (client, server) = block_on2(
      &driver,
      connector.connect("tenant-b.example.com", client),
      TlsAcceptor::accept_with_resolver(&pool, server, |sni: Option<&str>| {
        seen.replace(sni.map(str::to_owned));
        let cfg = server_cfg.clone();
        async move { Some(cfg) }
      }),
    );
    let mut client = client.expect("client handshake");
    let mut server = server.expect("server handshake");
    assert_eq!(seen.borrow().as_deref(), Some("tenant-b.example.com"));

    block_on(&driver, send(&mut client, b"ping")).expect("send payload");
    let mut got = vec![0u8; 4];
    block_on(&driver, recv(&mut server, &mut got)).expect("receive payload");
    assert_eq!(got, b"ping");
    for class in CLASS_LI {
      assert_eq!(pool.live_block_cnt(class), 0, "no idle block may remain");
    }
  }

  /// Resolver that records the SNI and always returns one static config.
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  struct RecordingResolver {
    cfg: Arc<ServerConfig>,
    seen: Rc<RefCell<Option<String>>>,
  }

  impl SniResolve for RecordingResolver {
    #[expect(
      clippy::disallowed_types,
      reason = "rustls requires Arc for shared TLS config"
    )]
    fn resolve<'a>(
      &'a self,
      sni: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Option<Arc<ServerConfig>>> + 'a>> {
      *self.seen.borrow_mut() = sni.map(str::to_owned);
      let cfg = Arc::clone(&self.cfg);
      Box::pin(async move { Some(cfg) })
    }
  }

  #[test]
  fn acceptor_with_resolver_resolves_per_handshake() {
    let (client_cfg, server_cfg) = pair_cfg();
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let seen = Rc::new(RefCell::new(None));
    let acceptor = TlsAcceptor::with_resolver(
      RecordingResolver {
        cfg: server_cfg,
        seen: Rc::clone(&seen),
      },
      test_pool(),
    );
    let connector = TlsConnector::new(client_cfg, test_pool());
    let (client, server) = open_pair(&driver);
    let (client, server) = block_on2(
      &driver,
      connector.connect("tenant-c.example.com", client),
      acceptor.accept(server),
    );
    client.expect("client handshake");
    server.expect("server handshake");
    assert_eq!(
      seen.borrow().as_deref(),
      Some("tenant-c.example.com"),
      "the dynamic acceptor must pass the presented SNI"
    );
  }

  #[test]
  fn accept_with_resolver_refuses_a_host_without_a_config() {
    let (client_cfg, _server_cfg) = pair_cfg();
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let (client, server) = open_pair(&driver);
    let (client, server) = block_on2(
      &driver,
      connector.connect("tenant-c.example.com", client),
      TlsAcceptor::accept_with_resolver(&pool, server, |_sni: Option<&str>| async { None }),
    );
    assert!(client.is_err(), "the client cannot complete the handshake");
    let err = server.err().expect("the resolver found no config");
    assert!(matches!(err, HioTlsTlsError::NoCertificate));
  }

  #[test]
  fn accept_with_resolver_reports_no_sni_for_an_ip_client() {
    let (client_cfg, server_cfg) = pair_cfg();
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let seen = RefCell::new(None);
    let (client, server) = open_pair(&driver);
    let (client, server) = block_on2(
      &driver,
      connector.connect("127.0.0.1", client),
      TlsAcceptor::accept_with_resolver(&pool, server, |sni: Option<&str>| {
        seen.replace(sni.map(str::to_owned));
        let cfg = server_cfg.clone();
        async move { Some(cfg) }
      }),
    );
    let mut client = client.expect("client handshake");
    let mut server = server.expect("server handshake");
    assert!(seen.borrow().is_none(), "an IP client sends no SNI");

    block_on(&driver, send(&mut client, b"pong")).expect("send payload");
    let mut got = vec![0u8; 4];
    block_on(&driver, recv(&mut server, &mut got)).expect("receive payload");
    assert_eq!(got, b"pong");
  }

  #[test]
  fn custom_alpn_survives_split_and_idle_parts() {
    let long_proto = b"anydb-custom-wire-protocol-v1";
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let (client_cfg, server_cfg) =
      pair_cfg_alpn(&[long_proto.as_slice()], &[long_proto.as_slice()]);
    let pool = Rc::new(BufPool::new());
    let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
    let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
    let (client, server) = open_pair(&driver);
    let (client, server) = handshake(&driver, &connector, &acceptor, client, server);

    assert_eq!(client.alpn_protocol(), Some(long_proto.as_slice()));
    assert_eq!(server.alpn_protocol(), Some(long_proto.as_slice()));

    let (raw_client, state) = client.into_parts();
    assert_eq!(state.alpn_protocol(), Some(long_proto.as_slice()));
    let client = TlsStream::from_parts(raw_client, state);
    assert_eq!(client.alpn_protocol(), Some(long_proto.as_slice()));

    let (client_rd, client_wr) = client.into_split_with(TcpStream::into_split);
    assert_eq!(client_rd.alpn_protocol(), Some(long_proto.as_slice()));
    assert_eq!(client_wr.alpn_protocol(), Some(long_proto.as_slice()));
    drop((client_rd, client_wr, server));
  }
}
