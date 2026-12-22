use std::{
  cell::{Cell, RefCell},
  future::Future,
  io,
  mem::size_of,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::{BufPool, PooledBuf, SizeClass};
use hio_sync::Mutex;
#[cfg(all(target_os = "linux", feature = "ktls"))]
use hio_trait::AsKtlsFd;
use hio_trait::{
  AsyncReadRent, AsyncReadRentVec, AsyncReadable, AsyncWriteRent, AsyncWriteRentVec, BufResult,
  ErrorKind, IoBuf, IoBufMut, IoError, IoResult, IoVecBuf, IoVecBufMut,
};

use super::{
  Alpn, KtlsState, PlainBuf, RECORD_PLAIN_MAX, Result, Session, SplitIo, SplitShared, Step,
  TlsCore, TlsMode, WRITE_BATCH_MAX, Want, shutdown_via, state::next_rx_class,
};

/// Transport that fails the test the moment it is touched.
struct Untouched;

impl AsyncReadRent for Untouched {
  async fn read<B: IoBufMut>(&mut self, _buf: B) -> BufResult<usize, B> {
    panic!("a poisoned transfer must not read the transport")
  }
}

impl AsyncReadRentVec for Untouched {
  async fn read_vec<B: IoVecBufMut>(&mut self, _buf: B) -> BufResult<usize, B> {
    panic!("a poisoned transfer must not read the transport")
  }
}

impl AsyncWriteRent for Untouched {
  async fn write<B: IoBuf>(&mut self, _buf: B) -> BufResult<usize, B> {
    panic!("a poisoned transfer must not write the transport")
  }

  async fn flush(&mut self) -> IoResult<()> {
    panic!("a poisoned transfer must not flush the transport")
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    panic!("a poisoned transfer must not shut down the transport")
  }
}

impl AsyncWriteRentVec for Untouched {
  async fn write_vec<B: IoVecBuf>(&mut self, _buf: B) -> BufResult<usize, B> {
    panic!("a poisoned transfer must not write the transport")
  }
}

impl AsyncReadable for Untouched {
  fn has_buffered_read(&self) -> bool {
    false
  }

  async fn readable(&self) -> IoResult<()> {
    Ok(())
  }
}

#[cfg(all(target_os = "linux", feature = "ktls"))]
impl AsKtlsFd for Untouched {}

/// Empty core with both inert locks; no record window is leased.
fn probe_split() -> Rc<SplitShared<Untouched, Untouched>> {
  Rc::new(SplitShared {
    core: RefCell::new(core_at(None, KtlsState::Failed)),
    rx: Mutex::new(Untouched),
    tx: Mutex::new(Untouched),
    alpn: Alpn::None,
    #[cfg(all(target_os = "linux", feature = "ktls"))]
    consume_close_notify: |_| false,
  })
}

#[test]
fn a_plain_block_refuses_more_than_one_pooled_block() {
  let pool = BufPool::new();
  let mut plain = PlainBuf::new();
  let batch = vec![0u8; WRITE_BATCH_MAX];
  assert!(plain.reserve(batch.len(), &pool));
  plain.push(&batch);
  // `WRITE_BATCH_MAX` fills the largest pool block up to its record
  // wrappers, so parking one more record reports `WouldBlock` instead.
  assert!(!plain.reserve(RECORD_PLAIN_MAX, &pool));
}

#[test]
fn alpn_fits_compactly_while_core_stays_three_words() {
  assert_eq!(size_of::<Alpn>(), 16);
  // `TlsCore` stores only the mode enum + boolean/enum flags, keeping idle
  // state within three machine words even when `Kernel(Alpn)` is compiled in.
  assert!(size_of::<TlsCore>() <= 3 * size_of::<usize>());

  assert!(Alpn::from_proto(None).as_slice().is_none());
  assert!(Alpn::from_proto(Some(b"")).as_slice().is_none());
  assert_eq!(
    Alpn::from_proto(Some(b"h2")).as_slice(),
    Some(b"h2".as_slice())
  );
  assert_eq!(
    Alpn::from_proto(Some(b"http/1.1")).as_slice(),
    Some(b"http/1.1".as_slice())
  );

  let inline = b"postgresql-v3";
  let inline_alpn = Alpn::from_proto(Some(inline));
  assert_eq!(inline_alpn.as_slice(), Some(inline.as_slice()));

  let exact_14 = b"12345678901234";
  assert_eq!(
    Alpn::from_proto(Some(exact_14)).as_slice(),
    Some(exact_14.as_slice())
  );

  let long = b"anydb-custom-protocol-v1";
  let heap_alpn = Alpn::from_proto(Some(long));
  let cloned = heap_alpn.clone();
  assert_eq!(heap_alpn.as_slice(), Some(long.as_slice()));
  assert_eq!(cloned.as_slice(), Some(long.as_slice()));
  drop(heap_alpn);
  assert_eq!(cloned.as_slice(), Some(long.as_slice()));
}

#[test]
fn a_filled_window_grows_and_a_small_window_shrinks_back() {
  use SizeClass::{K4, K16, K64};
  assert_eq!(next_rx_class(K4, true, 0), K16);
  assert_eq!(next_rx_class(K16, true, 0), K64);
  assert_eq!(next_rx_class(K64, true, 0), K64);
  // A bulk read that leaves at most one small block backs off for the next
  // lease; a larger tail keeps the larger class.
  assert_eq!(next_rx_class(K64, false, 100), K4);
  assert_eq!(next_rx_class(K64, false, K4.block_size() + 1), K64);
  assert_eq!(next_rx_class(K16, false, 100), K4);
}

/// Core in `state` with the kernel-TLS sink set to `ktls`.
fn core_at(state: Option<TlsMode>, ktls: KtlsState) -> TlsCore {
  TlsCore {
    state,
    broken: false,
    ktls,
    #[cfg(all(target_os = "linux", feature = "ktls"))]
    kernel_peer_closed: false,
  }
}

#[test]
fn ktls_state_reports_every_stage_of_one_stream() {
  // A consumed machine reports the failed hand-off, and each other sink value
  // passes through unchanged, so one stream never loses the reason it stayed
  // on userspace TLS.
  assert_eq!(
    core_at(None, KtlsState::Failed).ktls_state(),
    KtlsState::Failed
  );
  assert_eq!(
    core_at(None, KtlsState::Unsupported).ktls_state(),
    KtlsState::Unsupported
  );
  assert_eq!(
    core_at(None, KtlsState::CipherUnsupported).ktls_state(),
    KtlsState::CipherUnsupported
  );
  assert_eq!(
    core_at(None, KtlsState::Offloaded).ktls_state(),
    KtlsState::Offloaded
  );
}

#[test]
fn fill_refuses_a_poisoned_stream_released_by_the_lock() {
  let shared = probe_split();
  let control = Rc::clone(&shared);
  let mut session = SplitIo { shared: &shared };
  let mut cx = Context::from_waker(Waker::noop());

  // Another transfer holds the direction while this fill queues behind it.
  let mut hold = pin!(shared.rx.lock());
  let held = match hold.as_mut().poll(&mut cx) {
    Poll::Ready(held) => held,
    Poll::Pending => panic!("the idle lock must hand out the direction"),
  };

  let mut fill = pin!(Session::fill(&mut session));
  assert!(
    fill.as_mut().poll(&mut cx).is_pending(),
    "the fill waits for the direction"
  );
  // The sibling half aborts while the fill is parked on the lock.
  control.core.borrow_mut().broken = true;
  drop(held);

  match fill.as_mut().poll(&mut cx) {
    Poll::Ready(Err(err)) => {
      assert_eq!(IoError::from(err).kind(), ErrorKind::ConnectionAborted);
    }
    Poll::Ready(Ok(_)) => panic!("a poisoned fill must not report an idle window"),
    Poll::Pending => panic!("the released lock must let the fill finish"),
  }
}

#[test]
fn write_cipher_refuses_a_poisoned_stream_released_by_the_lock() {
  let shared = probe_split();
  let control = Rc::clone(&shared);
  let mut session = SplitIo { shared: &shared };
  let mut cx = Context::from_waker(Waker::noop());

  // Another transfer holds the direction while this write queues behind it.
  let mut hold = pin!(shared.tx.lock());
  let held = match hold.as_mut().poll(&mut cx) {
    Poll::Ready(held) => held,
    Poll::Pending => panic!("the idle lock must hand out the direction"),
  };
  let buf = BufPool::new().alloc(SizeClass::K4);

  let mut write = pin!(Session::write_cipher(&mut session, buf));
  assert!(
    write.as_mut().poll(&mut cx).is_pending(),
    "the write waits for the direction"
  );
  // The sibling half aborts while the write is parked on the lock.
  control.core.borrow_mut().broken = true;
  drop(held);

  match write.as_mut().poll(&mut cx) {
    Poll::Ready((Err(err), _buf)) => {
      assert_eq!(err.kind(), ErrorKind::ConnectionAborted);
    }
    Poll::Ready((Ok(()), _)) => panic!("a poisoned write must not reach the transport"),
    Poll::Pending => panic!("the released lock must let the write finish"),
  }
}

/// Effects one transport half-close leaves for the test to observe.
#[derive(Default)]
struct CloseLog {
  /// Number of transport shutdowns that ran.
  shutdown_cnt: Cell<usize>,
}

/// Session whose close notification the transport refuses to send.
struct UnsendableClose {
  /// Pool the fake control record block is leased from.
  pool: BufPool,
  /// Whether the close-notification record is still queued.
  pending: bool,
  /// Shared record of the transport calls.
  log: Rc<CloseLog>,
}

impl Session for UnsendableClose {
  fn step(&mut self, _want: Want<'_>) -> Result<Step> {
    // One close notification, then the write direction has nothing queued.
    if self.pending {
      self.pending = false;
      return Ok(Step::Control(self.pool.alloc(SizeClass::K1)));
    }
    Ok(Step::Closed)
  }

  fn with_core<R>(&mut self, _f: impl FnOnce(&mut TlsCore) -> R) -> R {
    panic!("the fake session has no shared core")
  }

  fn with_core_ref<R>(&self, f: impl FnOnce(&TlsCore) -> R) -> R {
    f(&core_at(None, KtlsState::Unsupported))
  }

  async fn write_cipher(&mut self, buf: PooledBuf) -> (IoResult<()>, PooledBuf) {
    (
      Err(IoError::from(io::Error::new(
        io::ErrorKind::BrokenPipe,
        "peer gone",
      ))),
      buf,
    )
  }

  async fn flush_io(&mut self) -> IoResult<()> {
    Ok(())
  }

  async fn shutdown_io(&mut self) -> IoResult<()> {
    self.log.shutdown_cnt.set(self.log.shutdown_cnt.get() + 1);
    Ok(())
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read<B: IoBufMut>(&mut self, _buf: B) -> BufResult<usize, B> {
    panic!("the fake session has no kernel path")
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read_vec<B: IoVecBufMut>(&mut self, _buf: B) -> BufResult<usize, B> {
    panic!("the fake session has no kernel path")
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write<B: IoBuf>(&mut self, _buf: B) -> BufResult<usize, B> {
    panic!("the fake session has no kernel path")
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write_vec<B: IoVecBuf>(&mut self, _buf: B) -> BufResult<usize, B> {
    panic!("the fake session has no kernel path")
  }

  async fn fill(&mut self) -> Result<usize> {
    panic!("a shutdown never reads ciphertext")
  }
}

/// A refused close notification still ends the write direction, and the
/// notification error is the one the caller sees.
#[test]
fn a_failed_close_notification_still_half_closes_the_transport() {
  let log = Rc::new(CloseLog::default());
  let session = UnsendableClose {
    pool: BufPool::new(),
    pending: true,
    log: Rc::clone(&log),
  };
  let mut cx = Context::from_waker(Waker::noop());
  let mut shutdown = pin!(shutdown_via(session));
  match shutdown.as_mut().poll(&mut cx) {
    Poll::Ready(Err(err)) => {
      assert_eq!(IoError::from(err).kind(), ErrorKind::BrokenPipe);
    }
    Poll::Ready(Ok(())) => panic!("the refused close notification must be reported"),
    Poll::Pending => panic!("the fake session completes without parking"),
  }
  assert_eq!(
    log.shutdown_cnt.get(),
    1,
    "the transport shutdown must run after the failed notification"
  );
}

#[cfg(all(target_os = "linux", feature = "ktls"))]
#[test]
fn kernel_eio_maps_close_notify_to_eof_and_preserves_real_eio() {
  use hio_trait::{AsKtlsFd, AsyncReadable};

  use super::{Whole, rw::read_via};

  const EIO: i32 = 5;

  struct EioMock {
    close_notify: bool,
    reads: Rc<Cell<usize>>,
  }

  impl AsyncReadRent for EioMock {
    async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
      self.reads.set(self.reads.get() + 1);
      (Err(IoError::from(io::Error::from_raw_os_error(EIO))), buf)
    }
  }

  impl AsyncReadRentVec for EioMock {
    async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
      self.reads.set(self.reads.get() + 1);
      (Err(IoError::from(io::Error::from_raw_os_error(EIO))), buf)
    }
  }

  impl AsyncWriteRent for EioMock {
    async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
      (Ok(0), buf)
    }

    async fn flush(&mut self) -> IoResult<()> {
      Ok(())
    }

    async fn shutdown(&mut self) -> IoResult<()> {
      Ok(())
    }
  }

  impl AsyncWriteRentVec for EioMock {
    async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
      (Ok(0), buf)
    }
  }

  impl AsyncReadable for EioMock {
    fn has_buffered_read(&self) -> bool {
      false
    }

    async fn readable(&self) -> IoResult<()> {
      Ok(())
    }
  }

  impl AsKtlsFd for EioMock {
    fn ktls_consume_close_notify(&self) -> bool {
      self.close_notify
    }
  }

  let mut cx = Context::from_waker(Waker::noop());

  // 1. Spurious/non-close_notify EIO must stay Err(EIO).
  let reads = Rc::new(Cell::new(0));
  let mut io = EioMock {
    close_notify: false,
    reads: Rc::clone(&reads),
  };
  let mut core = core_at(
    Some(TlsMode::Kernel(Alpn::from_proto(Some(b"anydb-v1")))),
    KtlsState::Offloaded,
  );
  let res = {
    let session = Whole {
      io: &mut io,
      core: &mut core,
    };
    let mut fut = pin!(read_via(session, vec![0u8; 8]));
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready((res, _)) => res,
      Poll::Pending => panic!("mock read completes synchronously"),
    }
  };
  assert_eq!(res.unwrap_err().raw_os_error(), Some(EIO));
  assert!(!core.peer_closed());

  // 2. Real TLS close_notify EIO converts to Ok(0) and latches peer_closed.
  let reads = Rc::new(Cell::new(0));
  let mut io = EioMock {
    close_notify: true,
    reads: Rc::clone(&reads),
  };
  let mut core = core_at(
    Some(TlsMode::Kernel(Alpn::from_proto(Some(b"anydb-v1")))),
    KtlsState::Offloaded,
  );
  let first = {
    let session = Whole {
      io: &mut io,
      core: &mut core,
    };
    let mut fut = pin!(read_via(session, vec![0u8; 8]));
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready((res, _)) => res.expect("close_notify turns into Ok(0)"),
      Poll::Pending => panic!("mock read completes synchronously"),
    }
  };
  assert_eq!(first, 0);
  assert_eq!(reads.get(), 1);
  assert!(core.peer_closed());

  // Second read hits the latched peer_closed flag without touching transport.
  let second = {
    let session = Whole {
      io: &mut io,
      core: &mut core,
    };
    let mut fut = pin!(read_via(session, vec![0u8; 8]));
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready((res, _)) => res.expect("latched EOF stays Ok(0)"),
      Poll::Pending => panic!("mock read completes synchronously"),
    }
  };
  assert_eq!(second, 0);
  assert_eq!(reads.get(), 1);
}

/// Decrypted records parked in rustls' own queue are independent of the parked
/// plaintext window: a window that ran out of pooled room must not hide the
/// record rustls already holds.
///
/// The handshake and the sealing run the ring provider, so Miri skips these.
#[cfg(not(miri))]
mod rustls_plain {
  use std::{
    io::Write,
    mem::MaybeUninit,
    pin::pin,
    rc::Rc,
    sync::Arc,
    task::{Context, Waker},
  };

  use hio_buf::{BufPool, SizeClass};
  use rustls::{
    ClientConfig, RootCertStore, ServerConfig, ServerConnection,
    client::UnbufferedClientConnection,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName},
    unbuffered::ConnectionState,
  };
  use rustls_graviola_quic::default_provider;

  use super::{
    super::{Whole, rw::read_via, state::UserConn},
    *,
  };

  /// Server name the self-signed certificate carries.
  const SERVER_NAME: &str = "localhost";

  /// Rounds the handshake relay may run before the test fails.
  const RELAY_MAX: usize = 32;

  /// Builds a client and server configuration trusting a fresh loopback
  /// certificate.
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
    let cert = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
    let mut roots = RootCertStore::empty();
    roots.add(cert.clone()).expect("trust anchor");
    let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
      .with_safe_default_protocol_versions()
      .expect("safe protocol versions")
      .with_root_certificates(roots)
      .with_no_client_auth();
    let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
      .with_safe_default_protocol_versions()
      .expect("safe protocol versions")
      .with_no_client_auth()
      .with_single_cert(vec![cert], key)
      .expect("server configuration");
    (Arc::new(client), Arc::new(server))
  }

  /// Completes one handshake between an unbuffered client core and a buffered
  /// server, leaving both ready for application data.
  fn handshake(pool: Rc<BufPool>) -> (TlsCore, ServerConnection) {
    let (client_cfg, server_cfg) = pair_cfg();
    let client = UnbufferedClientConnection::new(
      client_cfg,
      ServerName::try_from(SERVER_NAME).expect("server name"),
    )
    .expect("client connection");
    let mut server = ServerConnection::new(server_cfg).expect("server connection");
    let mut core = TlsCore::new(pool, UserConn::Client(client), false);
    let mut to_server: Vec<u8> = Vec::new();
    let mut to_client: Vec<u8> = Vec::new();
    let mut ready = false;
    for _ in 0..RELAY_MAX {
      let Some(TlsMode::User(user)) = core.state.as_mut() else {
        panic!("a fresh core owns the userspace machine")
      };
      let UserConn::Client(client) = &mut user.conn else {
        panic!("a fresh core drives the client role")
      };
      // Feed the client and collect every record it wants to send.
      let (discard, done, emitted) = {
        let status = client.process_tls_records(to_client.as_mut_slice());
        let mut emitted: Vec<u8> = Vec::new();
        let done = match status.state.expect("client handshake state") {
          ConnectionState::EncodeTlsData(mut encode) => {
            let mut out = vec![0u8; 32 * 1024];
            let cnt = encode.encode(&mut out).expect("encode handshake record");
            emitted.extend_from_slice(&out[..cnt]);
            false
          }
          ConnectionState::TransmitTlsData(done) => {
            done.done();
            false
          }
          ConnectionState::WriteTraffic(_) => true,
          ConnectionState::BlockedHandshake => false,
          _ => panic!("unexpected client handshake state"),
        };
        (status.discard, done, emitted)
      };
      to_client.drain(..discard);
      to_server.extend_from_slice(&emitted);
      if !to_server.is_empty() {
        let mut cur = to_server.as_slice();
        server.read_tls(&mut cur).expect("relay to server");
        to_server.clear();
        server
          .process_new_packets()
          .expect("server handshake progress");
      }
      let mut out = Vec::new();
      server.write_tls(&mut out).expect("server output");
      to_client.extend_from_slice(&out);
      ready |= done;
      if ready && !server.is_handshaking() && to_client.is_empty() {
        break;
      }
    }
    assert!(ready && !server.is_handshaking(), "the handshake completed");
    (core, server)
  }

  /// Seals `payload` as application records on `server` and returns the wire
  /// bytes in one batch.
  fn seal(server: &mut ServerConnection, payload: &[u8]) -> Vec<u8> {
    server
      .writer()
      .write_all(payload)
      .expect("buffer plaintext");
    let mut out = Vec::new();
    server.write_tls(&mut out).expect("seal records");
    out
  }

  /// Seeds the ciphertext window of `core` with `wire`.
  fn seed(core: &mut TlsCore, pool: &BufPool, wire: &[u8]) {
    let class = SizeClass::for_size(wire.len()).expect("the batch fits one block");
    let mut buf = pool.alloc(class);
    buf.open_mut(0, wire.len()).copy_from_slice(wire);
    core.seed_window(buf);
  }

  /// Drains the parked plaintext window and returns how many bytes it held.
  fn drain_plain(core: &mut TlsCore) -> usize {
    let mut sink = vec![MaybeUninit::<u8>::uninit(); 16 * 1024];
    let mut total = 0usize;
    loop {
      match core.copy_plain_into(&mut sink) {
        0 => return total,
        cnt => total += cnt,
      }
    }
  }

  /// Fills the parked plaintext window to the largest pooled block, so the next
  /// record cannot be parked.
  fn fill_plain(core: &mut TlsCore, pool: &BufPool) {
    let Some(TlsMode::User(user)) = core.state.as_mut() else {
      panic!("the userspace machine is alive")
    };
    assert!(user.plain.reserve(WRITE_BATCH_MAX, pool));
    user.plain.push(&vec![0u8; WRITE_BATCH_MAX]);
  }

  /// Whether rustls still reports a queued decrypted record.
  fn rustls_plain(core: &TlsCore) -> bool {
    match core.state.as_ref() {
      Some(TlsMode::User(user)) => user.rustls_plain,
      _ => panic!("the userspace machine is alive"),
    }
  }

  /// Polls one read to completion without touching the transport.
  fn read_untouched(core: &mut TlsCore, cap: usize) -> (usize, Vec<u8>) {
    let mut io = Untouched;
    let mut cx = Context::from_waker(Waker::noop());
    let out = vec![0u8; cap];
    {
      let mut fut = pin!(read_via(
        Whole {
          io: &mut io,
          core: &mut *core,
        },
        out
      ));
      match fut.as_mut().poll(&mut cx) {
        Poll::Ready((res, buf)) => (
          res.expect("a queued record reads without the transport"),
          buf,
        ),
        Poll::Pending => panic!("a queued record must not park the read"),
      }
    }
  }

  #[test]
  fn a_full_park_window_keeps_the_queued_record_readable() {
    let pool = Rc::new(BufPool::new());
    let (mut core, mut server) = handshake(Rc::clone(&pool));
    fill_plain(&mut core, &pool);
    let payload: Vec<u8> = (0..4096).map(|i| (i % 251) as u8).collect();
    seed(&mut core, &pool, &seal(&mut server, &payload));

    // The window is full, so parking the record fails and the record stays in
    // rustls while the ciphertext window is already consumed.
    let step = core.step(Want::Park).expect("one park step");
    assert!(
      matches!(step, Step::Parked { left: true }),
      "a full window reports pool exhaustion"
    );
    assert_eq!(drain_plain(&mut core), WRITE_BATCH_MAX);
    assert!(rustls_plain(&core), "the record stays queued inside rustls");
    assert!(core.has_buffered_read());
    assert!(core.has_read_step());

    let (cnt, buf) = read_untouched(&mut core, payload.len());
    assert_eq!(cnt, payload.len());
    assert_eq!(&buf[..cnt], payload.as_slice());
    assert!(!core.has_buffered_read());
    assert!(!rustls_plain(&core));
  }

  #[test]
  fn a_full_copy_drain_keeps_the_queued_record_readable() {
    let pool = Rc::new(BufPool::new());
    let (mut core, mut server) = handshake(Rc::clone(&pool));
    fill_plain(&mut core, &pool);
    let payload: Vec<u8> = (0..4096).map(|i| (i % 241) as u8).collect();
    seed(&mut core, &pool, &seal(&mut server, &payload));

    // A destination below the record size asks to park the tail, which fails on
    // the full window, so the record stays in rustls and the copy reports zero.
    let mut dst = vec![MaybeUninit::<u8>::uninit(); 1000];
    let step = core.step(Want::Copy(&mut dst)).expect("one copy step");
    assert!(
      matches!(step, Step::Read(0)),
      "no byte fits the destination"
    );
    assert_eq!(drain_plain(&mut core), WRITE_BATCH_MAX);
    assert!(rustls_plain(&core), "the record stays queued inside rustls");
    assert!(core.has_buffered_read());
    assert!(core.has_read_step());

    let (cnt, buf) = read_untouched(&mut core, payload.len());
    assert_eq!(cnt, payload.len());
    assert_eq!(&buf[..cnt], payload.as_slice());
    assert!(!core.has_buffered_read());
    assert!(!rustls_plain(&core));
  }
}
