//! Read and write transfers over one [`Session`].
//!
//! A contiguous transfer copies into or encrypts from one buffer; a vectored
//! transfer keeps the caller's entries owned across the whole transfer and
//! lets rustls copy into them directly. Both retry through the same machine
//! driver until a record reaches the wire or input is needed.

use core::mem::{ManuallyDrop, MaybeUninit};

use hio_trait::{
  BufResult, ErrorKind, IoBuf, IoBufMut, IoError, IoSliceMutRaw, IoSliceRaw, IoVecBuf, IoVecBufMut,
};

use super::{
  VEC_ENTRY_MAX, WRITE_BATCH_MAX,
  drive::Session,
  state::{Step, Want},
};
use crate::error::TlsError;

/// Destination of one read batch, either contiguous or split across a vector.
enum ReadDst<'a> {
  /// One contiguous plaintext run.
  One(&'a mut [MaybeUninit<u8>]),
  /// Entries of a scattered vector, decrypted straight into their owners.
  Vec(&'a [IoSliceMutRaw]),
}

impl ReadDst<'_> {
  /// Request that fills this destination.
  fn want(&mut self) -> Want<'_> {
    match self {
      Self::One(dst) => Want::Copy(dst),
      Self::Vec(entry_li) => Want::CopyVec(entry_li),
    }
  }
}

/// Advances the machine until plaintext reaches `dst` or input is needed.
async fn drive_read_via<D: Session>(session: &mut D, mut dst: ReadDst<'_>) -> ReadOut {
  loop {
    // The sibling half can park plaintext while this future waits on a
    // control record, so every round delivers parked bytes before the machine
    // is asked for more.
    let cnt = session.with_core(|core| match &mut dst {
      ReadDst::One(d) => core.copy_plain_into(d),
      ReadDst::Vec(entry_li) => core.copy_plain_into_entry_li(entry_li),
    });
    if cnt > 0 {
      return ReadOut::Copied(cnt);
    }
    let step = match session.step(dst.want()) {
      Ok(step) => step,
      Err(err) => return ReadOut::Failed(err),
    };
    match step {
      Step::Control(buf) => {
        if let Err(err) = session.transmit(buf).await {
          return ReadOut::Failed(err);
        }
      }
      Step::Record(..) => {}
      Step::Again | Step::Parked { .. } => {}
      Step::Read(cnt) if cnt > 0 => return ReadOut::Copied(cnt),
      Step::Read(_) => {}
      Step::Open | Step::Input => return ReadOut::NeedInput,
      Step::PeerClosed => return ReadOut::PeerClosed,
      Step::Closed => return ReadOut::Closed,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Step::Kernel => return ReadOut::Kernel,
    }
  }
}

/// Source of one write batch, either contiguous or split across a vector.
#[derive(Clone, Copy)]
enum WriteSrc<'a> {
  /// One contiguous plaintext run.
  One(&'a [u8]),
  /// Entries of a scattered vector, encrypted straight from their owners.
  Vec(&'a [IoSliceRaw]),
}

impl<'a> WriteSrc<'a> {
  /// Request that encrypts this source.
  fn want(&self) -> Want<'a> {
    match self {
      Self::One(src) => Want::Encrypt(src),
      Self::Vec(src_li) => Want::EncryptVec(src_li),
    }
  }
}

/// Advances the machine until one encrypted record is on the wire.
async fn drive_write_via<D: Session>(session: &mut D, src: WriteSrc<'_>) -> WriteOut {
  loop {
    let step = match session.step(src.want()) {
      Ok(step) => step,
      Err(err) => return WriteOut::Failed(err),
    };
    match step {
      Step::Control(buf) => {
        if let Err(err) = session.transmit(buf).await {
          return WriteOut::Failed(err);
        }
      }
      Step::Record(buf, done) => {
        if let Err(err) = session.transmit(buf).await {
          return WriteOut::Failed(err);
        }
        return WriteOut::Sent(done);
      }
      Step::Again | Step::Read(_) | Step::PeerClosed => {}
      Step::Parked { left } => {
        if left {
          return WriteOut::Failed(IoError::new(ErrorKind::WouldBlock).into());
        }
      }
      Step::Open | Step::Input => return WriteOut::NeedInput,
      Step::Closed => return WriteOut::Closed,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Step::Kernel => return WriteOut::Kernel,
    }
  }
}

/// Outcome of [`drive_read_via`].
enum ReadOut {
  /// Plaintext was copied to the destination.
  Copied(usize),
  /// More ciphertext is required.
  NeedInput,
  /// The peer sent a close notification.
  PeerClosed,
  /// Both directions are closed.
  Closed,
  /// The kernel owns record protection.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  Kernel,
  /// The machine or the transport failed.
  Failed(TlsError),
}

/// Outcome of [`drive_write_via`].
enum WriteOut {
  /// The records consumed this many plaintext bytes reached the transport.
  Sent(usize),
  /// More ciphertext is required.
  NeedInput,
  /// Both directions are closed.
  Closed,
  /// The kernel owns record protection.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  Kernel,
  /// The machine or the transport failed.
  Failed(TlsError),
}

/// Splits a vector container into its owner token and live entry table.
///
/// A vector within [`VEC_ENTRY_MAX`] entries uses the caller's stack array, so
/// the common case rents nothing; a larger vector fills a heap table of exactly
/// `len` entries. `into_raw` consumes the container and fills `dst` from its
/// entries.
fn split_entry<'a, Raw, T, F>(
  stack: &'a mut [T; VEC_ENTRY_MAX],
  heap: &'a mut Vec<T>,
  len: usize,
  empty: T,
  into_raw: F,
) -> (Raw, &'a [T])
where
  T: Clone,
  F: FnOnce(&mut [T]) -> (Raw, usize),
{
  if len <= VEC_ENTRY_MAX {
    let (raw, cnt) = into_raw(&mut stack[..]);
    (raw, &stack[..cnt])
  } else {
    *heap = vec![empty; len];
    let (raw, cnt) = into_raw(&mut heap[..]);
    (raw, &heap[..cnt])
  }
}

/// Reads plaintext into `buf`.
pub(super) async fn read_via<D: Session, B: IoBufMut>(
  mut session: D,
  mut buf: B,
) -> BufResult<usize, B> {
  if let Err(err) = session.check_alive() {
    return (Err(err.into()), buf);
  }
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  if session.kernel() {
    if session.peer_closed() {
      return (Ok(0), buf);
    }
    return session.kernel_read(buf).await;
  }
  if buf.buf_cap() == 0 {
    return (Ok(0), buf);
  }
  loop {
    // SAFETY: `copy_plain_into` writes at most `buf_cap()` bytes at the base
    // and reports how many it initialized, which `set_len` publishes.
    let cnt = session.with_core(|core| core.copy_plain_into(unsafe { buf.as_uninit() }));
    if cnt > 0 {
      // SAFETY: the parked plaintext copy initialized exactly `cnt` bytes.
      unsafe { buf.set_len(cnt) };
      return (Ok(cnt), buf);
    }
    if session.peer_closed() {
      return (Ok(0), buf);
    }
    if session.has_read_step() {
      // SAFETY: `drive_read_via` writes at most `buf_cap()` bytes at the base
      // and reports how many it initialized, which `set_len` publishes.
      match drive_read_via(&mut session, ReadDst::One(unsafe { buf.as_uninit() })).await {
        ReadOut::Copied(cnt) => {
          // SAFETY: the copy initialized exactly `cnt` bytes.
          unsafe { buf.set_len(cnt) };
          return (Ok(cnt), buf);
        }
        #[cfg(all(target_os = "linux", feature = "ktls"))]
        ReadOut::Kernel => {
          if session.peer_closed() {
            return (Ok(0), buf);
          }
          return session.kernel_read(buf).await;
        }
        ReadOut::NeedInput => {}
        ReadOut::PeerClosed | ReadOut::Closed => return (Ok(0), buf),
        ReadOut::Failed(err) => return (Err(err.into()), buf),
      }
    }
    match session.fill().await {
      Ok(0) => return (Err(TlsError::UnexpectedEof.into()), buf),
      Ok(_) => {}
      Err(err) => return (Err(err.into()), buf),
    }
  }
}

/// Encrypts and writes up to [`WRITE_BATCH_MAX`] bytes of `buf` as batched
/// records.
pub(super) async fn write_via<D: Session, B: IoBuf>(mut session: D, buf: B) -> BufResult<usize, B> {
  if let Err(err) = session.check_alive() {
    return (Err(err.into()), buf);
  }
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  if session.kernel() {
    return session.kernel_write(buf).await;
  }
  let len = buf.buf_len().min(WRITE_BATCH_MAX);
  if len == 0 {
    return (Ok(0), buf);
  }
  let src = &buf.as_init()[..len];
  loop {
    match drive_write_via(&mut session, WriteSrc::One(src)).await {
      WriteOut::Sent(done) => return (Ok(done), buf),
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      WriteOut::Kernel => return session.kernel_write(buf).await,
      WriteOut::NeedInput => {}
      WriteOut::Closed => {
        return (Err(IoError::new(ErrorKind::BrokenPipe)), buf);
      }
      WriteOut::Failed(err) => return (Err(err.into()), buf),
    }
    match session.fill().await {
      Ok(0) => return (Err(TlsError::UnexpectedEof.into()), buf),
      Ok(_) => {}
      Err(err) => return (Err(err.into()), buf),
    }
  }
}

/// Reads a scattered vector straight into its entries.
///
/// The entries stay owned by the vector across the whole transfer, so rustls
/// copies every decrypted record directly into them: no stage block and no
/// second copy, mirroring the write side that seals straight out of the
/// entries. A record longer than the vector fills every entry and parks its
/// tail, exactly like a contiguous read parks it in the plaintext window.
pub(super) async fn read_vec_via<D: Session, B: IoVecBufMut>(
  mut session: D,
  buf: B,
) -> BufResult<usize, B> {
  if let Err(err) = session.check_alive() {
    return (Err(err.into()), buf);
  }
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  if session.kernel() {
    if session.peer_closed() {
      return (Ok(0), buf);
    }
    return session.kernel_read_vec(buf).await;
  }
  if buf.total_cap() == 0 {
    return (Ok(0), buf);
  }
  // Keep the entry table in the future's own frame so it stays valid across
  // the awaits below; the owner token in `restore` keeps every entry writable.
  let len = buf.vec_len();
  let mut stack = [IoSliceMutRaw::EMPTY; VEC_ENTRY_MAX];
  let mut heap: Vec<IoSliceMutRaw> = Vec::new();
  let (raw, table) = split_entry(&mut stack, &mut heap, len, IoSliceMutRaw::EMPTY, |dst| {
    buf.into_raw_mut_vec(dst)
  });
  let restore = RawRestore::new(raw, |raw: B::Raw| {
    // SAFETY: `raw` comes from one un-restored `into_raw_mut_vec` on `B`.
    drop(unsafe { B::from_raw(raw) });
  });
  let res = loop {
    // Parked plaintext from a previous call is served first, entry by entry.
    let cnt = session.with_core(|core| core.copy_plain_into_entry_li(table));
    if cnt > 0 {
      break Ok(cnt);
    }
    if session.peer_closed() {
      break Ok(0);
    }
    if session.has_read_step() {
      match drive_read_via(&mut session, ReadDst::Vec(table)).await {
        ReadOut::Copied(cnt) => break Ok(cnt),
        // The transfer returned at the `kernel()` check above, and the machine
        // cannot take over record protection mid-transfer.
        #[cfg(all(target_os = "linux", feature = "ktls"))]
        ReadOut::Kernel => break Err(TlsError::UnexpectedState.into()),
        ReadOut::NeedInput => {}
        ReadOut::PeerClosed | ReadOut::Closed => break Ok(0),
        ReadOut::Failed(err) => break Err(err.into()),
      }
    }
    match session.fill().await {
      Ok(0) => break Err(TlsError::UnexpectedEof.into()),
      Ok(_) => {}
      Err(err) => break Err(err.into()),
    }
  };
  // SAFETY: the guard holds the one owner token produced by `into_raw_mut_vec`
  // on this buffer and it was not restored yet.
  let mut buf = unsafe { B::from_raw(restore.into_raw()) };
  match res {
    Ok(cnt) => {
      // SAFETY: exactly `cnt` bytes were written into the entries, which never
      // exceed the total capacity.
      unsafe { buf.set_vec_len(cnt) };
      (Ok(cnt), buf)
    }
    Err(err) => (Err(err), buf),
  }
}

/// Releases a split vector token if the transfer future is dropped mid-transfer.
///
/// `into_raw_vec` and `into_raw_mut_vec` hand out owner tokens that the caller
/// must give back through `from_raw`; the tokens have no `Drop` of their own, so
/// a future cancelled on a timeout or a closed connection would otherwise leak
/// every element buffer. The guard rebuilds the container through `restore` and
/// drops it unless the token was handed back first.
struct RawRestore<Raw> {
  /// Owner token taken once on normal completion or restored on drop.
  raw: ManuallyDrop<Raw>,
  /// Rebuilds and drops the owner from its token.
  restore: fn(Raw),
}

impl<Raw> RawRestore<Raw> {
  /// Guards `raw`, releasing it through `restore` when the guard is dropped.
  #[inline]
  fn new(raw: Raw, restore: fn(Raw)) -> Self {
    Self {
      raw: ManuallyDrop::new(raw),
      restore,
    }
  }

  /// Releases the guard and returns the owned token without running `restore`.
  #[inline]
  fn into_raw(self) -> Raw {
    let mut this = ManuallyDrop::new(self);
    // SAFETY: `ManuallyDrop` suppresses `Drop`, so `this.raw` is moved once
    // and never accessed again.
    unsafe { ManuallyDrop::take(&mut this.raw) }
  }
}

impl<Raw> Drop for RawRestore<Raw> {
  fn drop(&mut self) {
    // SAFETY: `drop` only runs when `into_raw` was not called, so `self.raw`
    // is still live and never taken again.
    let raw = unsafe { ManuallyDrop::take(&mut self.raw) };
    (self.restore)(raw);
  }
}

/// Writes a scattered vector straight from its entries.
///
/// The entries stay owned by the vector across the whole transfer, so rustls
/// seals records directly out of them: one pooled block carries a whole batch,
/// and no plaintext stage is allocated or copied.
pub(super) async fn write_vec_via<D: Session, B: IoVecBuf>(
  mut session: D,
  buf: B,
) -> BufResult<usize, B> {
  if let Err(err) = session.check_alive() {
    return (Err(err.into()), buf);
  }
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  if session.kernel() {
    return session.kernel_write_vec(buf).await;
  }
  if buf.total_len() == 0 {
    return (Ok(0), buf);
  }
  // Keep the entry table in the future's own frame so it stays valid across the
  // awaits below; the owner token in `raw` keeps every entry readable.
  let len = buf.vec_len();
  let mut stack = [IoSliceRaw::EMPTY; VEC_ENTRY_MAX];
  let mut heap: Vec<IoSliceRaw> = Vec::new();
  let (raw, table) = split_entry(&mut stack, &mut heap, len, IoSliceRaw::EMPTY, |dst| {
    buf.into_raw_vec(dst)
  });
  let restore = RawRestore::new(raw, |raw: B::Raw| {
    // SAFETY: `raw` comes from one un-restored `into_raw_vec` on `B`.
    drop(unsafe { B::from_raw(raw) });
  });
  let src = WriteSrc::Vec(table);
  let res = loop {
    match drive_write_via(&mut session, src).await {
      WriteOut::Sent(done) => break Ok(done),
      WriteOut::NeedInput => {}
      WriteOut::Closed => break Err(IoError::new(ErrorKind::BrokenPipe)),
      WriteOut::Failed(err) => break Err(err.into()),
      // The transfer returned at the `kernel()` check above, and the machine
      // cannot take over record protection mid-transfer.
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      WriteOut::Kernel => break Err(TlsError::UnexpectedState.into()),
    }
    match session.fill().await {
      Ok(0) => break Err(TlsError::UnexpectedEof.into()),
      Ok(_) => {}
      Err(err) => break Err(err.into()),
    }
  };
  // SAFETY: the guard holds the one owner token produced by `into_raw_vec` on
  // this buffer and it was not restored yet.
  let buf = unsafe { B::from_raw(restore.into_raw()) };
  (res, buf)
}
