//! Driver over one state machine and the transport directions it reads and
//! writes.
//!
//! The same [`Session`] runs a whole [`TlsStream`](super::TlsStream) and each
//! half of a split one. It hands the caller the state machine plus the two
//! transport directions; every `.await` happens inside a primitive that touches
//! only one direction, never while the state machine is borrowed.

use std::cell::RefCell;

use hio_buf::{PooledBuf, Slice, WriteRentExt};
use hio_sync::Mutex;
#[cfg(all(target_os = "linux", feature = "ktls"))]
use hio_trait::{AsKtlsFd, BufResult, IoBuf, IoBufMut, IoVecBuf, IoVecBufMut};
use hio_trait::{AsyncReadRent, AsyncReadRentVec, AsyncWriteRent, AsyncWriteRentVec, IoResult};

use super::{
  Alpn, TlsIo,
  state::{FillFrame, Step, TlsCore, Want},
};
use crate::error::{Result, TlsError};

/// Linux `EIO` errno value returned by kTLS `recv` on non-data control records
/// such as TLS `close_notify` alerts.
#[cfg(all(target_os = "linux", feature = "ktls"))]
const LINUX_EIO: i32 = 5;

/// One driven TLS session.
pub(super) trait Session {
  /// Runs `f` on the state machine without awaiting.
  fn with_core<R>(&mut self, f: impl FnOnce(&mut TlsCore) -> R) -> R;
  /// Runs `f` on the state machine through a shared borrow.
  fn with_core_ref<R>(&self, f: impl FnOnce(&TlsCore) -> R) -> R;

  /// Whether record protection belongs to the kernel.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  #[inline]
  fn kernel(&self) -> bool {
    self.with_core_ref(TlsCore::kernel)
  }
  /// Whether the record stream is still aligned.
  #[inline]
  fn check_alive(&self) -> Result<()> {
    self.with_core_ref(TlsCore::check_alive)
  }
  /// Whether a transfer already desynchronised the stream.
  #[inline]
  fn broken(&self) -> bool {
    self.with_core_ref(TlsCore::broken)
  }
  /// Whether the peer sent a close notification.
  #[inline]
  fn peer_closed(&self) -> bool {
    self.with_core_ref(TlsCore::peer_closed)
  }
  /// Whether the handshake still has records to exchange.
  #[inline]
  fn handshaking(&self) -> bool {
    self.with_core_ref(TlsCore::handshaking)
  }
  /// Whether `flush_via` needs to step the state machine.
  #[inline]
  fn needs_flush_step(&self) -> bool {
    self.with_core_ref(TlsCore::needs_flush_step)
  }
  /// Whether `read` needs to step the state machine before filling ciphertext.
  #[inline]
  fn has_read_step(&self) -> bool {
    self.with_core_ref(TlsCore::has_read_step)
  }
  /// Runs one state-machine step.
  fn step(&mut self, want: Want<'_>) -> Result<Step>;

  /// Writes every ciphertext byte of `buf`.
  ///
  /// A failed or cancelled write poisons the connection, because the peer may
  /// have received part of a record the machine already considers sent.
  async fn write_cipher(&mut self, buf: PooledBuf) -> (IoResult<()>, PooledBuf);

  /// Pushes buffered bytes towards the transport.
  async fn flush_io(&mut self) -> IoResult<()>;
  /// Ends the output direction.
  async fn shutdown_io(&mut self) -> IoResult<()>;
  /// Reads plaintext straight from the transport after offload.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B>;
  /// Reads a scattered vector straight from the transport after offload.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B>;
  /// Writes one buffer straight to the transport after offload.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B>;
  /// Writes a scattered vector straight to the transport after offload.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B>;

  /// Sends one encoded record.
  async fn transmit(&mut self, buf: PooledBuf) -> Result<()> {
    let (res, back) = self.write_cipher(buf).await;
    drop(back);
    res.map_err(TlsError::from)
  }

  /// Reads one block of ciphertext into the state window.
  ///
  /// Dropping the future mid-read poisons the connection, because the bytes
  /// prepared for it are gone with it.
  async fn fill(&mut self) -> Result<usize>;
}

/// Session over a transport the caller owns outright.
pub(super) struct Whole<'a, S> {
  /// Wrapped transport.
  pub(super) io: &'a mut S,
  /// Shared TLS state.
  pub(super) core: &'a mut TlsCore,
}

impl<S: TlsIo> Whole<'_, S> {
  /// Translates a Linux kTLS `EIO` from a peer TLS `close_notify` alert into
  /// clean EOF `Ok(0)` while preserving genuine transport `EIO` failures.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  fn finish_kernel_read<B>(&mut self, res: IoResult<usize>, buf: B) -> BufResult<usize, B> {
    if let Err(ref err) = res
      && err.raw_os_error() == Some(LINUX_EIO)
      && self.io.ktls_consume_close_notify()
    {
      self.core.set_kernel_peer_closed();
      return (Ok(0), buf);
    }
    (res, buf)
  }
}

impl<S: TlsIo> Session for Whole<'_, S> {
  #[inline]
  fn step(&mut self, want: Want<'_>) -> Result<Step> {
    self.core.step(want)
  }

  #[inline]
  fn with_core<R>(&mut self, f: impl FnOnce(&mut TlsCore) -> R) -> R {
    f(self.core)
  }

  #[inline]
  fn with_core_ref<R>(&self, f: impl FnOnce(&TlsCore) -> R) -> R {
    f(self.core)
  }

  async fn fill(&mut self) -> Result<usize> {
    let Self { io, core } = self;
    let Some(FillFrame { view, pos, prev }) = core.plan_fill()? else {
      return Ok(0);
    };
    let mut abort = AbortGuard::new(&mut core.broken);
    let (res, view) = fill_guarded(&mut abort, io, view).await;
    drop(abort);
    core.apply_fill(FillFrame { view, pos, prev }, res)
  }

  async fn write_cipher(&mut self, buf: PooledBuf) -> (IoResult<()>, PooledBuf) {
    let Self { io, core } = self;
    let mut abort = AbortGuard::new(&mut core.broken);
    let res = write_guarded(&mut abort, io, buf).await;
    drop(abort);
    res
  }

  async fn flush_io(&mut self) -> IoResult<()> {
    self.io.flush().await
  }

  async fn shutdown_io(&mut self) -> IoResult<()> {
    self.io.shutdown().await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    let (res, buf) = self.io.read(buf).await;
    self.finish_kernel_read(res, buf)
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    let (res, buf) = self.io.read_vec(buf).await;
    self.finish_kernel_read(res, buf)
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.io.write(buf).await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.io.write_vec(buf).await
  }
}

/// State shared by the two halves of a split stream.
pub(super) struct SplitShared<R, W> {
  /// Shared TLS state and record windows.
  pub(super) core: RefCell<TlsCore>,
  /// Lock that serialises ciphertext reads.
  pub(super) rx: Mutex<R>,
  /// Lock that serialises record and alert writes.
  pub(super) tx: Mutex<W>,
  /// Negotiated ALPN protocol retained across kernel offload and state teardown.
  pub(super) alpn: Alpn,
  /// Probes and consumes a pending TLS `close_notify` control record on Linux kTLS.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  pub(super) consume_close_notify: fn(&R) -> bool,
}

/// Session over the state shared by a split stream.
pub(super) struct SplitIo<'a, R, W> {
  /// Shared state of the two halves.
  pub(super) shared: &'a SplitShared<R, W>,
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> Session for SplitIo<'_, R, W> {
  #[inline]
  fn step(&mut self, want: Want<'_>) -> Result<Step> {
    self.shared.core.borrow_mut().step(want)
  }

  #[inline]
  fn with_core<R2>(&mut self, f: impl FnOnce(&mut TlsCore) -> R2) -> R2 {
    let mut core = self.shared.core.borrow_mut();
    f(&mut core)
  }

  #[inline]
  fn with_core_ref<R2>(&self, f: impl FnOnce(&TlsCore) -> R2) -> R2 {
    f(&self.shared.core.borrow())
  }

  async fn fill(&mut self) -> Result<usize> {
    // The lock covers prepare, read and commit, so two fills that race never
    // swap each other's ciphertext window.
    let mut hold = self.shared.rx.lock().await;
    // The sibling half may have aborted the shared machine while this fill
    // waited for the direction; fail before the transport is touched.
    self.check_alive()?;
    let Some(FillFrame { view, pos, prev }) = self.with_core(TlsCore::plan_fill)? else {
      return Ok(0);
    };
    let mut abort = AbortGuard::new(self.shared);
    let (res, view) = fill_guarded(&mut abort, &mut *hold, view).await;
    drop(abort);
    let out = self.with_core(|core| core.apply_fill(FillFrame { view, pos, prev }, res));
    drop(hold);
    out
  }

  async fn write_cipher(&mut self, buf: PooledBuf) -> (IoResult<()>, PooledBuf) {
    // The machine already advanced past this record, so a writer cancelled even
    // while queued must poison the stream: dropping its ciphertext would leave
    // the peer expecting a record that never arrives.
    let mut abort = AbortGuard::new(self.shared);
    let mut hold = self.shared.tx.lock().await;
    // The sibling half may have aborted the shared machine while this write
    // waited for the direction; fail before the transport is touched.
    if let Err(err) = self.check_alive() {
      return (Err(err.into()), buf);
    }
    let res = write_guarded(&mut abort, &mut *hold, buf).await;
    drop(abort);
    drop(hold);
    res
  }

  async fn flush_io(&mut self) -> IoResult<()> {
    let mut hold = self.shared.tx.lock().await;
    hold.flush().await
  }

  async fn shutdown_io(&mut self) -> IoResult<()> {
    let mut hold = self.shared.tx.lock().await;
    hold.shutdown().await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut hold = self.shared.rx.lock().await;
    let (res, buf) = hold.read(buf).await;
    if let Err(ref err) = res
      && err.raw_os_error() == Some(LINUX_EIO)
    {
      let notified = (self.shared.consume_close_notify)(&*hold);
      drop(hold);
      if notified {
        self.with_core(TlsCore::set_kernel_peer_closed);
        return (Ok(0), buf);
      }
    }
    (res, buf)
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut hold = self.shared.rx.lock().await;
    let (res, buf) = hold.read_vec(buf).await;
    if let Err(ref err) = res
      && err.raw_os_error() == Some(LINUX_EIO)
    {
      let notified = (self.shared.consume_close_notify)(&*hold);
      drop(hold);
      if notified {
        self.with_core(TlsCore::set_kernel_peer_closed);
        return (Ok(0), buf);
      }
    }
    (res, buf)
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut hold = self.shared.tx.lock().await;
    hold.write(buf).await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut hold = self.shared.tx.lock().await;
    hold.write_vec(buf).await
  }
}

/// Runs one ciphertext read into `view`, poisoning the session only when the
/// read is cancelled.
///
/// A read that returns an error consumed no byte, so the window is restored by
/// the caller; dropping the future mid-read instead loses the bytes prepared
/// for it, which is why the guard stays armed until the read returns.
async fn fill_guarded<A, R>(
  abort: &mut AbortGuard<A>,
  io: &mut R,
  view: Slice<PooledBuf>,
) -> (IoResult<usize>, Slice<PooledBuf>)
where
  A: Abort,
  R: AsyncReadRent,
{
  let (res, view) = io.read(view).await;
  abort.defuse();
  (res, view)
}

/// Runs one ciphertext write through `io`, poisoning the session unless it
/// completes.
///
/// A failed or cancelled transfer may have published part of a record the
/// machine already considers sent, so dropping the guard leaves the stream
/// poisoned.
async fn write_guarded<A, W>(
  abort: &mut AbortGuard<A>,
  io: &mut W,
  buf: PooledBuf,
) -> (IoResult<()>, PooledBuf)
where
  A: Abort,
  W: AsyncWriteRent,
{
  let (res, back) = io.write_all(buf).await;
  if res.is_ok() {
    abort.defuse();
  }
  (res, back)
}

/// Target that records an interrupted transfer.
trait Abort {
  /// Marks the connection unusable.
  fn abort(&mut self);
}

impl Abort for &mut bool {
  #[inline]
  fn abort(&mut self) {
    **self = true;
  }
}

impl<R, W> Abort for &SplitShared<R, W> {
  #[inline]
  fn abort(&mut self) {
    self.core.borrow_mut().broken = true;
  }
}

/// Marks a connection unusable unless the guarded transfer completed.
///
/// A cancelled or failed transfer may have consumed or published part of a
/// record, so the state machine no longer agrees with the peer on the next
/// record boundary. The guard records that instead of letting a later call read
/// misaligned bytes.
///
/// A whole stream hands the guard a borrow of its `broken` flag; a split half
/// hands it the shared state, because no borrow of the core may live across an
/// `.await`.
struct AbortGuard<A: Abort> {
  /// Connection that records the interruption.
  target: A,
  /// Whether the guarded transfer completed.
  armed: bool,
}

impl<A: Abort> AbortGuard<A> {
  /// Guards a transfer owned by `target`.
  #[inline]
  fn new(target: A) -> Self {
    Self {
      target,
      armed: true,
    }
  }

  /// Records that the guarded transfer completed.
  #[inline]
  fn defuse(&mut self) {
    self.armed = false;
  }
}

impl<A: Abort> Drop for AbortGuard<A> {
  fn drop(&mut self) {
    if self.armed {
      self.target.abort();
    }
  }
}
