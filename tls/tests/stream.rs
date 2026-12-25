//! Public-API stream edge-case tests replacing inline unit hooks.

#[cfg(all(target_os = "linux", feature = "ktls"))]
use core::cell::Cell;
use core::{
  future::{Future, poll_fn},
  pin::pin,
  task::{Context, Poll, Waker},
};
#[cfg(all(target_os = "linux", feature = "ktls"))]
use std::os::fd::RawFd;
use std::{cell::RefCell, collections::VecDeque, io, rc::Rc, sync::Arc};

use hio_buf::BufPool;
#[cfg(all(target_os = "linux", feature = "ktls"))]
use hio_tls::SecretExtract;
use hio_tls::{TlsAcceptor, TlsConnector, TlsStream, USER_TLS_SIZE};
#[cfg(all(target_os = "linux", feature = "ktls"))]
use hio_trait::{AsKtlsFd, KtlsKey};
use hio_trait::{
  AsyncReadRent, AsyncReadRentVec, AsyncReadable, AsyncWriteRent, AsyncWriteRentVec, BufResult,
  ErrorKind, IoBuf, IoBufMut, IoError, IoResult, IoVecBuf, IoVecBufMut,
};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

#[derive(Default)]
struct PipeSide {
  bytes: VecDeque<u8>,
  closed: bool,
  fail_write: bool,
  block_write: bool,
  shutdown_cnt: usize,
  read_cnt: usize,
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  eio_on_read: bool,
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  close_notify: bool,
}

#[derive(Clone)]
struct MemHalf {
  rx: Rc<RefCell<PipeSide>>,
  tx: Rc<RefCell<PipeSide>>,
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  ktls: Rc<Cell<bool>>,
}

impl MemHalf {
  fn pair() -> (Self, Self) {
    let a = Rc::new(RefCell::new(PipeSide::default()));
    let b = Rc::new(RefCell::new(PipeSide::default()));
    #[cfg(all(target_os = "linux", feature = "ktls"))]
    let ktls_a = Rc::new(Cell::new(false));
    #[cfg(all(target_os = "linux", feature = "ktls"))]
    let ktls_b = Rc::new(Cell::new(false));
    (
      Self {
        rx: Rc::clone(&b),
        tx: Rc::clone(&a),
        #[cfg(all(target_os = "linux", feature = "ktls"))]
        ktls: ktls_a,
      },
      Self {
        rx: a,
        tx: b,
        #[cfg(all(target_os = "linux", feature = "ktls"))]
        ktls: ktls_b,
      },
    )
  }

  fn into_split(self) -> (MemRead, MemWrite) {
    (MemRead { rx: self.rx }, MemWrite { tx: self.tx })
  }
}

struct MemRead {
  rx: Rc<RefCell<PipeSide>>,
}

struct MemWrite {
  tx: Rc<RefCell<PipeSide>>,
}

impl AsyncReadRent for MemRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let res = poll_fn(|_cx| {
      let mut side = self.rx.borrow_mut();
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      if side.eio_on_read {
        side.read_cnt += 1;
        return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(5))));
      }
      if !side.bytes.is_empty() {
        side.read_cnt += 1;
        let cnt = buf.buf_cap().min(side.bytes.len());
        let dst = buf.buf_mut_ptr();
        for idx in 0..cnt {
          let byte = side.bytes.pop_front().unwrap_or(0);
          // SAFETY: `idx < cnt <= buf.buf_cap()` stays inside the destination allocation.
          unsafe { dst.add(idx).write(byte) };
        }
        // SAFETY: `cnt` bytes were initialized at `dst`.
        unsafe { buf.set_len(cnt) };
        return Poll::Ready(Ok(cnt));
      }
      if side.closed {
        side.read_cnt += 1;
        return Poll::Ready(Ok(0));
      }
      Poll::Pending
    })
    .await;
    (res, buf)
  }
}

impl AsyncReadRentVec for MemRead {
  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (Err(IoError::new(ErrorKind::Unsupported)), buf)
  }
}

#[cfg(all(target_os = "linux", feature = "ktls"))]
impl AsKtlsFd for MemRead {
  fn ktls_consume_close_notify(&self) -> bool {
    self.rx.borrow().close_notify
  }
}

impl AsyncWriteRent for MemWrite {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let res = poll_fn(|_cx| {
      let mut side = self.tx.borrow_mut();
      if side.fail_write {
        return Poll::Ready(Err(IoError::from(io::Error::new(
          io::ErrorKind::BrokenPipe,
          "peer gone",
        ))));
      }
      if side.block_write {
        return Poll::Pending;
      }
      let slice = buf.as_init();
      side.bytes.extend(slice);
      Poll::Ready(Ok(slice.len()))
    })
    .await;
    (res, buf)
  }

  async fn flush(&mut self) -> IoResult<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    let mut side = self.tx.borrow_mut();
    side.shutdown_cnt += 1;
    side.closed = true;
    Ok(())
  }
}

impl AsyncWriteRentVec for MemWrite {
  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    (Err(IoError::new(ErrorKind::Unsupported)), buf)
  }
}

impl AsyncReadRent for MemHalf {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let res = poll_fn(|_cx| {
      let mut side = self.rx.borrow_mut();
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      if side.eio_on_read {
        side.read_cnt += 1;
        return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(5))));
      }
      if !side.bytes.is_empty() {
        side.read_cnt += 1;
        let cnt = buf.buf_cap().min(side.bytes.len());
        let dst = buf.buf_mut_ptr();
        for idx in 0..cnt {
          let byte = side.bytes.pop_front().unwrap_or(0);
          // SAFETY: `idx < cnt <= buf.buf_cap()` stays inside the destination allocation.
          unsafe { dst.add(idx).write(byte) };
        }
        // SAFETY: `cnt` bytes were initialized at `dst`.
        unsafe { buf.set_len(cnt) };
        return Poll::Ready(Ok(cnt));
      }
      if side.closed {
        side.read_cnt += 1;
        return Poll::Ready(Ok(0));
      }
      Poll::Pending
    })
    .await;
    (res, buf)
  }
}

impl AsyncReadRentVec for MemHalf {
  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (Err(IoError::new(ErrorKind::Unsupported)), buf)
  }
}

impl AsyncWriteRent for MemHalf {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let res = poll_fn(|_cx| {
      let mut side = self.tx.borrow_mut();
      if side.fail_write {
        return Poll::Ready(Err(IoError::from(io::Error::new(
          io::ErrorKind::BrokenPipe,
          "peer gone",
        ))));
      }
      if side.block_write {
        return Poll::Pending;
      }
      let slice = buf.as_init();
      side.bytes.extend(slice);
      Poll::Ready(Ok(slice.len()))
    })
    .await;
    (res, buf)
  }

  async fn flush(&mut self) -> IoResult<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    let mut side = self.tx.borrow_mut();
    side.shutdown_cnt += 1;
    side.closed = true;
    Ok(())
  }
}

impl AsyncWriteRentVec for MemHalf {
  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    (Err(IoError::new(ErrorKind::Unsupported)), buf)
  }
}

impl AsyncReadable for MemHalf {
  fn has_buffered_read(&self) -> bool {
    let rx = self.rx.borrow();
    !rx.bytes.is_empty() || rx.closed
  }

  async fn readable(&self) -> IoResult<()> {
    Ok(())
  }
}

#[cfg(all(target_os = "linux", feature = "ktls"))]
impl AsKtlsFd for MemHalf {
  fn ktls_raw_fd(&self) -> Option<RawFd> {
    self.ktls.get().then_some(0)
  }

  fn ktls_supported(&self) -> bool {
    self.ktls.get()
  }

  fn install_ktls(&self, _tx: &KtlsKey, _rx: &KtlsKey) -> IoResult<()> {
    Ok(())
  }

  fn ktls_consume_close_notify(&self) -> bool {
    self.rx.borrow().close_notify
  }
}

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg(alpn: &[&[u8]], extract: bool) -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut roots = RootCertStore::empty();
  roots.add(cert.clone()).expect("trust anchor");
  let mut client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(roots)
    .with_no_client_auth();
  let mut server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert], key)
    .expect("server configuration");
  client.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
  server.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  if extract {
    client.enable_secret_extraction();
    server.enable_secret_extraction();
    server.send_tls13_tickets = 0;
  }
  #[cfg(not(all(target_os = "linux", feature = "ktls")))]
  let _ = extract;
  (Arc::new(client), Arc::new(server))
}

fn run_one<F: Future>(fut: F) -> F::Output {
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = pin!(fut);
  for _ in 0..8_192 {
    if let Poll::Ready(val) = fut.as_mut().poll(&mut cx) {
      return val;
    }
  }
  panic!("future did not settle");
}

fn handshake_mem(
  pool: &Rc<BufPool>,
  alpn: &[&[u8]],
  enable_ktls: bool,
) -> (TlsStream<MemHalf>, TlsStream<MemHalf>) {
  let (client_cfg, server_cfg) = pair_cfg(alpn, enable_ktls);
  let connector = TlsConnector::new(client_cfg, Rc::clone(pool));
  let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(pool));
  let (client_io, server_io) = MemHalf::pair();
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  if enable_ktls {
    client_io.ktls.set(true);
    server_io.ktls.set(true);
  }
  let mut cx = Context::from_waker(Waker::noop());
  let mut c_fut = pin!(connector.connect("localhost", client_io));
  let mut s_fut = pin!(acceptor.accept(server_io));
  let mut c_out = None;
  let mut s_out = None;
  for _ in 0..8_192 {
    if c_out.is_none()
      && let Poll::Ready(val) = c_fut.as_mut().poll(&mut cx)
    {
      c_out = Some(val.expect("client handshake"));
    }
    if s_out.is_none()
      && let Poll::Ready(val) = s_fut.as_mut().poll(&mut cx)
    {
      s_out = Some(val.expect("server handshake"));
    }
    if let (Some(c), Some(s)) = (c_out.take(), s_out.take()) {
      return (c, s);
    }
  }
  panic!("handshake did not settle");
}

#[test]
fn inline_alpn_boundaries_and_user_tls_size() {
  let pool = Rc::new(BufPool::new());
  let exact_14 = b"12345678901234";
  let (client, server) = handshake_mem(&pool, &[exact_14.as_slice()], false);
  assert_eq!(client.user_tls_size(), USER_TLS_SIZE);
  assert_eq!(client.alpn_protocol(), Some(exact_14.as_slice()));
  assert_eq!(server.alpn_protocol(), Some(exact_14.as_slice()));
  let (rd, wr) = client.into_split_with(MemHalf::into_split);
  assert_eq!(rd.alpn_protocol(), Some(exact_14.as_slice()));
  assert_eq!(wr.alpn_protocol(), Some(exact_14.as_slice()));
}

#[test]
fn a_failed_close_notification_still_half_closes_the_transport() {
  let pool = Rc::new(BufPool::new());
  let (mut client, _server) = handshake_mem(&pool, &[], false);
  client.get_ref().tx.borrow_mut().fail_write = true;
  let err = run_one(client.shutdown()).expect_err("refused close_notify must report error");
  assert_eq!(err.kind(), ErrorKind::BrokenPipe);
  assert_eq!(
    client.get_ref().tx.borrow().shutdown_cnt,
    1,
    "transport shutdown still runs after failed close notification"
  );
}

#[test]
fn split_write_abort_poisons_read_half_without_touching_rx() {
  let pool = Rc::new(BufPool::new());
  let (client, _server) = handshake_mem(&pool, &[], false);
  let rx_side = Rc::clone(&client.get_ref().rx);
  let reads_before = rx_side.borrow().read_cnt;
  client.get_ref().tx.borrow_mut().block_write = true;
  let (mut rd, mut wr) = client.into_split_with(MemHalf::into_split);
  let mut cx = Context::from_waker(Waker::noop());
  {
    let mut fut = pin!(wr.write(vec![1u8; 8]));
    assert!(
      fut.as_mut().poll(&mut cx).is_pending(),
      "blocked write stays in flight"
    );
  }
  let mut rd_fut = pin!(rd.read(vec![0u8; 8]));
  match rd_fut.as_mut().poll(&mut cx) {
    Poll::Ready((res, _)) => {
      assert_eq!(
        res.expect_err("poisoned stream fails read").kind(),
        ErrorKind::ConnectionAborted
      );
    }
    Poll::Pending => panic!("poisoned read must fail immediately"),
  }
  assert_eq!(
    rx_side.borrow().read_cnt,
    reads_before,
    "poisoned read never touched transport"
  );
}

#[test]
fn parked_overflow_reports_would_block_and_preserves_queued_records() {
  let pool = Rc::new(BufPool::new());
  let (mut client, mut server) = handshake_mem(&pool, &[], false);

  // Send more than one K64 block (~65 KiB) across multiple writes so the client
  // fills its parked plaintext window and leaves trailing decrypted records inside rustls.
  let total = 80 * 1024;
  let sent: Vec<u8> = (0..total).map(|idx| (idx % 251) as u8).collect();
  let mut off = 0usize;
  while off < sent.len() {
    let chunk = sent[off..].to_vec();
    let (res, _) = run_one(server.write(chunk));
    let cnt = res.expect("server write");
    assert!(cnt > 0);
    off += cnt;
  }

  // A short read drains 1000 bytes, parking the rest of the batch into `PlainBuf`
  // until the 64 KiB pool cap fills and leaves remaining records queued in rustls.
  let (res, head) = run_one(client.read(vec![0u8; 1000]));
  let head_cnt = res.expect("head read");
  assert_eq!(head_cnt, 1000);
  assert_eq!(&head[..head_cnt], &sent[..head_cnt]);

  // Triggering a write while the parked window is full reports `WouldBlock`
  // without losing any queued records.
  let (wr_res, _) = run_one(client.write(vec![0xAA; 16]));
  if let Err(err) = wr_res {
    assert_eq!(err.kind(), ErrorKind::WouldBlock);
  }

  let mut got = Vec::with_capacity(total);
  got.extend_from_slice(&head[..head_cnt]);
  while got.len() < total {
    let (res, buf) = run_one(client.read(vec![0u8; 8192]));
    let cnt = res.expect("drain queued plaintext");
    assert!(cnt > 0);
    got.extend_from_slice(&buf[..cnt]);
  }
  assert_eq!(got, sent);

  let (wr_res, _) = run_one(client.write(vec![0xAA; 16]));
  assert_eq!(wr_res.expect("write succeeds once drained"), 16);
}

#[cfg(all(target_os = "linux", feature = "ktls"))]
#[test]
fn kernel_eio_maps_close_notify_to_eof_and_preserves_real_eio() {
  const EIO: i32 = 5;

  let pool = Rc::new(BufPool::new());
  let (mut client, _server) = handshake_mem(&pool, &[], true);
  assert!(client.is_ktls_offloaded());
  assert_eq!(client.user_tls_size(), 0);

  let rx_side = Rc::clone(&client.get_ref().rx);
  rx_side.borrow_mut().eio_on_read = true;
  rx_side.borrow_mut().close_notify = false;
  let (res, _) = run_one(client.read(vec![0u8; 8]));
  let err = res.expect_err("non-close_notify EIO must propagate");
  assert_eq!(err.raw_os_error(), Some(EIO));

  rx_side.borrow_mut().close_notify = true;
  let (res, _) = run_one(client.read(vec![0u8; 8]));
  assert_eq!(res.expect("close_notify turns EIO into Ok(0)"), 0);
  let reads_after_eof = rx_side.borrow().read_cnt;

  let (res, _) = run_one(client.read(vec![0u8; 8]));
  assert_eq!(res.expect("latched EOF stays Ok(0)"), 0);
  assert_eq!(rx_side.borrow().read_cnt, reads_after_eof);
}
