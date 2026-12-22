//! Shared state machine and record windows of one connection.
//!
//! A whole stream owns [`TlsCore`] inline; a split stream moves it into
//! `SplitShared` behind an `Rc`, next to the two direction locks, so the two
//! halves step the same machine. The ciphertext window only exists while a
//! partial record or an unread buffer is in flight, and the parked plaintext
//! only while a record is larger than the caller's buffer, so an idle
//! connection holds no buffer.

use core::{mem::MaybeUninit, ptr::copy_nonoverlapping};
use std::rc::Rc;

use hio_buf::{BufPool, PooledBuf, SizeClass, Slice};
use hio_trait::{ErrorKind, IoError, IoResult, IoSliceMutRaw, IoSliceRaw};
#[cfg(all(target_os = "linux", feature = "ktls"))]
use rustls::{CipherSuite, ProtocolVersion};
use rustls::{
  client::{ClientConnectionData, UnbufferedClientConnection},
  server::{ServerConnectionData, UnbufferedServerConnection},
  unbuffered::ConnectionState,
};

use super::{RECORD_BLOCK, USER_TLS_SIZE, record::handle};
use crate::error::{Result, TlsError};

/// Shared TLS state of one connection.
///
/// No borrow of this value may live across an `.await`.
///
/// The buffer pool lives in the userspace machine, not here: a stream the
/// kernel offloaded drops that machine and with it the pool reference, so a
/// kTLS stream holds neither a record window nor a pool handle.
pub(super) struct TlsCore {
  /// Userspace state machine, or the kernel offload marker carrying ALPN.
  pub(super) state: Option<TlsMode>,
  /// Whether a cancelled or failed transfer left the record stream misaligned.
  pub(super) broken: bool,
  /// Kernel-TLS stage this stream reached.
  pub(super) ktls: super::KtlsState,
  /// Whether an offloaded Linux kTLS socket already consumed `close_notify`.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  pub(super) kernel_peer_closed: bool,
}

impl TlsCore {
  /// Builds a core around a fresh userspace state machine.
  pub(super) fn new(pool: Rc<BufPool>, conn: UserConn, extract: bool) -> Self {
    Self {
      state: Some(TlsMode::User(Box::new(UserTlsState::new(
        conn, extract, pool,
      )))),
      broken: false,
      ktls: super::KtlsState::Unsupported,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      kernel_peer_closed: false,
    }
  }

  /// Whether record protection belongs to the kernel.
  #[inline]
  pub(super) fn kernel(&self) -> bool {
    #[cfg(all(target_os = "linux", feature = "ktls"))]
    {
      matches!(self.state, Some(TlsMode::Kernel(_)))
    }
    #[cfg(not(all(target_os = "linux", feature = "ktls")))]
    {
      false
    }
  }

  /// Kernel-TLS stage this stream reached.
  #[inline]
  pub(super) fn ktls_state(&self) -> super::KtlsState {
    self.ktls
  }

  /// Bytes the userspace TLS machine occupies, or zero after offload.
  #[inline]
  pub(super) fn user_tls_size(&self) -> usize {
    match &self.state {
      Some(TlsMode::User(_)) => USER_TLS_SIZE,
      _ => 0,
    }
  }

  /// Application protocol the handshake negotiated.
  #[inline]
  pub(super) fn alpn_protocol(&self) -> Option<&[u8]> {
    match self.state.as_ref() {
      Some(TlsMode::User(user)) => user.conn.alpn_protocol(),
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Some(TlsMode::Kernel(alpn)) => alpn.as_slice(),
      None => None,
    }
  }

  /// Last `cnt` ciphertext bytes just committed to the receive window.
  #[inline]
  pub(super) fn rx_tail(&self, cnt: usize) -> Option<&[u8]> {
    let Some(TlsMode::User(user)) = self.state.as_ref() else {
      return None;
    };
    let buf = user.rx_buf.as_ref()?;
    let start = user.rx_len - cnt;
    Some(&buf.as_slice()[start..user.rx_len])
  }

  /// Copies parked plaintext into a contiguous destination.
  pub(super) fn copy_plain_into(&mut self, dst: &mut [MaybeUninit<u8>]) -> usize {
    match self.state.as_mut() {
      Some(TlsMode::User(user)) => user.plain.copy_into(dst),
      _ => 0,
    }
  }

  /// Copies parked plaintext into the entries of a vector.
  pub(super) fn copy_plain_into_entry_li(&mut self, entry_li: &[IoSliceMutRaw]) -> usize {
    match self.state.as_mut() {
      Some(TlsMode::User(user)) => user.plain.copy_into_entry_li(entry_li),
      _ => 0,
    }
  }

  /// Whether a read would make progress without touching the transport.
  ///
  /// Decrypted bytes, unread ciphertext, a peer close and a record still queued
  /// in rustls all let a read finish at once, so the caller does not have to
  /// park on the transport first.
  #[inline]
  pub(super) fn has_buffered_read(&self) -> bool {
    match &self.state {
      Some(TlsMode::User(user)) => {
        !user.plain.is_empty() || user.rx_len > user.rx_pos || user.peer_closed || user.rustls_plain
      }
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Some(TlsMode::Kernel(_)) => self.kernel_peer_closed,
      None => false,
    }
  }

  /// Whether the record stream is still aligned with the peer.
  #[inline]
  pub(super) fn check_alive(&self) -> Result<()> {
    if self.broken {
      return Err(IoError::new(ErrorKind::ConnectionAborted).into());
    }
    Ok(())
  }

  /// Whether a cancelled or failed transfer already desynchronised the stream.
  #[inline]
  pub(super) fn broken(&self) -> bool {
    self.broken
  }

  /// Whether the handshake still has records to exchange.
  #[inline]
  pub(super) fn handshaking(&self) -> bool {
    match self.state.as_ref() {
      Some(TlsMode::User(user)) => user.conn.is_handshaking(),
      _ => false,
    }
  }

  /// Whether the peer sent a close notification.
  #[inline]
  pub(super) fn peer_closed(&self) -> bool {
    match self.state.as_ref() {
      Some(TlsMode::User(user)) => user.peer_closed,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Some(TlsMode::Kernel(_)) => self.kernel_peer_closed,
      None => false,
    }
  }

  /// Marks an offloaded kTLS connection as cleanly closed by the peer.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  #[inline]
  pub(super) fn set_kernel_peer_closed(&mut self) {
    self.kernel_peer_closed = true;
  }

  /// Runs one state-machine step.
  pub(super) fn step(&mut self, want: Want<'_>) -> Result<Step> {
    match self.state.as_mut() {
      Some(TlsMode::User(user)) => user.step(want),
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Some(TlsMode::Kernel(_)) => Ok(Step::Kernel),
      None => Ok(Step::Closed),
    }
  }

  /// Whether `flush_via` needs to step the userspace machine before flushing transport.
  #[inline]
  pub(super) fn needs_flush_step(&self) -> bool {
    match self.state.as_ref() {
      Some(TlsMode::User(user)) => {
        user.conn.wants_write() || user.conn.is_handshaking() || user.rx_buf.is_some()
      }
      _ => false,
    }
  }

  /// Whether `read_via` / `read_vec_via` may receive data or control transitions from stepping.
  #[inline]
  pub(super) fn has_read_step(&self) -> bool {
    match self.state.as_ref() {
      Some(TlsMode::User(user)) => {
        user.rx_buf.is_some()
          || user.conn.is_handshaking()
          || user.conn.wants_write()
          || user.rustls_plain
      }
      _ => true,
    }
  }

  /// Pool used by the userspace record state, or `None` after offload.
  #[inline]
  pub(super) fn pool(&self) -> Option<&BufPool> {
    match self.state.as_ref() {
      Some(TlsMode::User(user)) => Some(user.pool.as_ref()),
      _ => None,
    }
  }

  /// Whether every condition for kernel offload holds.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  pub(super) fn can_offload(&self) -> bool {
    match self.state.as_ref() {
      Some(TlsMode::User(user)) => {
        user.extract
          && !user.conn.is_handshaking()
          && !user.conn.wants_write()
          && user.rx_buf.is_none()
          && user.plain.is_empty()
          && !user.rustls_plain
          && !user.peer_closed
      }
      _ => false,
    }
  }

  /// Leases the ciphertext block and empties the window.
  ///
  /// Returns the block, the offset its live span starts at and the offset the
  /// transport writes new ciphertext at. Live bytes compact to the front when
  /// the block is full or less than one eighth tail room remains, keeping full reads
  /// available without moving bytes on every small record. A block that is full,
  /// or smaller than the class the traffic asks for, moves its live span into a
  /// larger block and restarts it at offset zero. `None` means the machine no
  /// longer runs in userspace and therefore owns no window.
  pub(super) fn take_window(&mut self) -> Result<Option<RxWindow>> {
    let Some(TlsMode::User(user)) = self.state.as_mut() else {
      return Ok(None);
    };
    if user.rx_pos > 0
      && let Some(buf) = user.rx_buf.as_mut()
      && buf.cap() >= user.rx_class.block_size()
      && buf.cap() - user.rx_len < (buf.cap() >> 3)
    {
      let len = buf.len();
      buf.as_mut_slice().copy_within(user.rx_pos..len, 0);
      // SAFETY: moving the live bytes to the front keeps exactly
      // `len - pos` bytes initialized.
      unsafe { buf.set_len(len - user.rx_pos) };
      user.rx_len -= user.rx_pos;
      user.rx_pos = 0;
    }
    let mut buf = match user.rx_buf.take() {
      Some(buf) => buf,
      None => user.pool.alloc(user.rx_class),
    };
    // A full window has to grow, and a window below the class the traffic asks
    // for widens so a bulk stream reads a whole block per transport call. Both
    // moves keep the live span and restart it at offset zero.
    if user.rx_len >= buf.cap() || buf.cap() < user.rx_class.block_size() {
      let need = user
        .rx_len
        .saturating_add(1)
        .max(user.rx_class.block_size());
      let Some(next) = user.pool.alloc_for(need) else {
        // Only a window that already spans the largest class asks for more.
        user.rx_buf = Some(buf);
        return Err(TlsError::RecordOverflow);
      };
      buf = widen(buf, user.rx_pos, user.rx_len, next);
      user.rx_class = buf.class();
      user.rx_len -= user.rx_pos;
      user.rx_pos = 0;
    }
    let pos = user.rx_pos;
    let prev = user.rx_len;
    user.rx_len = 0;
    user.rx_pos = 0;
    Ok(Some((buf, pos, prev)))
  }

  /// Commits the bytes one read produced after `prev` live ones at `pos`.
  pub(super) fn commit_window(&mut self, mut buf: PooledBuf, pos: usize, prev: usize, cnt: usize) {
    let end = prev + cnt;
    // A read that filled every offered byte means the transport still has
    // ciphertext queued, so the next lease asks for the next block class. A
    // read that leaves at most one small block backs off to the smallest class,
    // so an idle keep-alive connection stops leasing a bulk block.
    let filled = cnt > 0 && cnt == buf.cap() - prev;
    // SAFETY: the transport initialized `cnt` bytes past a prefix that was
    // already initialized.
    unsafe { buf.set_len(end) };
    let Some(TlsMode::User(user)) = self.state.as_mut() else {
      return;
    };
    if end == 0 {
      return;
    }
    user.rx_class = next_rx_class(user.rx_class, filled, end);
    user.rx_buf = Some(buf);
    user.rx_len = end;
    user.rx_pos = pos;
  }

  /// Seeds the receive window with ciphertext the caller already read.
  ///
  /// The block keeps its visible prefix, so the handshake step parses it
  /// exactly like bytes a transport read had committed.
  pub(super) fn seed_window(&mut self, buf: PooledBuf) {
    let Some(TlsMode::User(user)) = self.state.as_mut() else {
      return;
    };
    user.rx_class = buf.class();
    user.rx_len = buf.len();
    user.rx_pos = 0;
    user.rx_buf = Some(buf);
  }

  /// Puts a block back after a read failed without consuming a byte.
  pub(super) fn restore_window(&mut self, mut buf: PooledBuf, pos: usize, prev: usize) {
    let Some(TlsMode::User(user)) = self.state.as_mut() else {
      return;
    };
    if prev == 0 {
      return;
    }
    // SAFETY: a failed read produced nothing, so the visible length returns to
    // the live prefix that was already initialized.
    unsafe { buf.set_len(prev) };
    user.rx_buf = Some(buf);
    user.rx_len = prev;
    user.rx_pos = pos;
  }

  /// Leases the next ciphertext window and builds its writable tail view.
  ///
  /// `None` means the machine no longer runs in userspace and owns no window.
  pub(super) fn plan_fill(&mut self) -> Result<Option<FillFrame>> {
    let Some((buf, pos, prev)) = self.take_window()? else {
      return Ok(None);
    };
    let cap = buf.cap();
    let view = Slice::new_mut(buf, prev, cap)
      .expect("take_window hands out a span that starts at the live end and ends at the capacity");
    Ok(Some(FillFrame { view, pos, prev }))
  }

  /// Commits the bytes one transport read produced, or restores the window
  /// after a failed read.
  pub(super) fn apply_fill(&mut self, frame: FillFrame, res: IoResult<usize>) -> Result<usize> {
    let FillFrame { view, pos, prev } = frame;
    let buf = view.into_inner();
    match res {
      Ok(cnt) => {
        self.commit_window(buf, pos, prev, cnt);
        Ok(cnt)
      }
      Err(err) => {
        self.restore_window(buf, pos, prev);
        Err(err.into())
      }
    }
  }
}

/// One ciphertext window prepared for a transport read.
pub(super) struct FillFrame {
  /// Writable view over the tail of the leased block.
  pub(super) view: Slice<PooledBuf>,
  /// Offset the live prefix starts at.
  pub(super) pos: usize,
  /// Number of live bytes before this read.
  pub(super) prev: usize,
}

/// Ciphertext buffer plus `(start, end)` offsets of its live window.
pub(super) type RxWindow = (PooledBuf, usize, usize);

/// Moves the live span `pos..len` of `buf` into `next` and drops `buf`.
///
/// `next` must be strictly larger than the live span. The returned block holds
/// the span at offset zero, which is where a widened window restarts.
fn widen(buf: PooledBuf, pos: usize, len: usize, mut next: PooledBuf) -> PooledBuf {
  debug_assert!(
    pos <= len && len <= buf.cap() && next.cap() > len - pos,
    "the widened block must hold the live span"
  );
  let live = &buf.as_slice()[pos..len];
  let head = next.as_mut_ptr();
  // SAFETY: the live span stays inside `buf` and `next` reserves that many
  // writable bytes at its base; the two blocks do not overlap.
  unsafe { copy_nonoverlapping(live.as_ptr(), head, live.len()) };
  // SAFETY: the copy initialized exactly the moved prefix.
  unsafe { next.set_len(live.len()) };
  drop(buf);
  next
}

/// Next block class a bulk read window asks for.
///
/// `K16` holds one whole capped record and `K64` holds the four records of one
/// bulk batch, so two filled reads carry a window from `K4` to the largest
/// class.
const fn larger_block(class: SizeClass) -> SizeClass {
  match class {
    SizeClass::K1 | SizeClass::K2 | SizeClass::K4 => SizeClass::K16,
    SizeClass::K16 => SizeClass::K64,
    SizeClass::K64 => SizeClass::K64,
  }
}

/// Class of the next leased receive window.
///
/// A filled window means the transport still has ciphertext queued, so the
/// class grows. A window that ends at or below one small block drops back to
/// the smallest class, so an interactive stream stops leasing a bulk block
/// after a single large read.
pub(super) const fn next_rx_class(class: SizeClass, filled: bool, end: usize) -> SizeClass {
  if filled {
    larger_block(class)
  } else if end <= RECORD_BLOCK.block_size() {
    RECORD_BLOCK
  } else {
    class
  }
}

/// TLS state of one stream.
pub(super) enum TlsMode {
  /// Userspace rustls machine.
  User(Box<UserTlsState>),
  /// Kernel owns record protection; retains the negotiated ALPN after dropping `UserTlsState`.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  Kernel(super::Alpn),
}

/// Userspace state machine of one connection.
pub(super) struct UserTlsState {
  /// Pool every record window is leased from.
  ///
  /// Only the userspace machine needs the pool, so kernel offload releases it
  /// together with the rest of the machine.
  pool: Rc<BufPool>,
  /// Connection state machine.
  pub(super) conn: UserConn,
  /// Ciphertext read from the transport but not yet consumed.
  rx_buf: Option<PooledBuf>,
  /// Size class the next ciphertext window starts from.
  ///
  /// A filled read raises it one class, and only the hint survives a drained
  /// window: the block itself returns to the pool.
  rx_class: SizeClass,
  /// First live byte of `rx_buf`.
  rx_pos: usize,
  /// End of the live bytes of `rx_buf`.
  rx_len: usize,
  /// Decrypted bytes waiting for a caller.
  pub(super) plain: PlainBuf,
  /// Whether rustls still holds decrypted records this reader has not taken.
  ///
  /// A parked drain that ran out of pooled room leaves the tail record inside
  /// rustls, and a copy drain can stop on a destination of finite capacity.
  /// Either way a read must step the machine before asking the transport for
  /// more ciphertext.
  pub(super) rustls_plain: bool,
  /// Whether the configuration allows traffic-secret extraction.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  pub(super) extract: bool,
  /// Whether the peer sent a close notification.
  peer_closed: bool,
}

impl UserTlsState {
  /// Wraps `conn` with empty windows.
  fn new(conn: UserConn, extract: bool, pool: Rc<BufPool>) -> Self {
    #[cfg(not(all(target_os = "linux", feature = "ktls")))]
    let _ = extract;
    Self {
      pool,
      conn,
      rx_buf: None,
      rx_class: RECORD_BLOCK,
      rx_pos: 0,
      rx_len: 0,
      plain: PlainBuf::new(),
      rustls_plain: false,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      extract,
      peer_closed: false,
    }
  }

  /// Releases the ciphertext window and forgets its live span.
  fn clear_window(rx_buf: &mut Option<PooledBuf>, rx_pos: &mut usize, rx_len: &mut usize) {
    *rx_buf = None;
    *rx_pos = 0;
    *rx_len = 0;
  }

  /// Releases the window of a failed step and returns its error.
  ///
  /// A protocol error may leave unread bytes in the window; they are released
  /// instead of keeping a pooled block alive. Cold: a failed step ends the
  /// connection, so its teardown stays off the hot path.
  #[cold]
  #[inline(never)]
  fn fail(
    rx_buf: &mut Option<PooledBuf>,
    rx_pos: &mut usize,
    rx_len: &mut usize,
    rustls_plain: &mut bool,
    err: TlsError,
  ) -> Result<Step> {
    Self::clear_window(rx_buf, rx_pos, rx_len);
    *rustls_plain = false;
    Err(err)
  }

  /// Runs one state-machine step and applies its discard count.
  fn step(&mut self, want: Want<'_>) -> Result<Step> {
    let Self {
      pool,
      conn,
      rx_buf,
      rx_pos,
      rx_len,
      plain,
      rustls_plain,
      peer_closed,
      ..
    } = self;
    let empty: &mut [u8] = &mut [];
    let span = match rx_buf {
      Some(buf) if *rx_len > *rx_pos => &mut buf.as_mut_slice()[*rx_pos..*rx_len],
      _ => empty,
    };
    let (state, discard) = conn.process(span);
    let step = match state {
      Ok(RoleState::Client(state)) => handle(state, pool.as_ref(), plain, want, rustls_plain),
      Ok(RoleState::Server(state)) => handle(state, pool.as_ref(), plain, want, rustls_plain),
      Err(err) => Err(err),
    };
    let step = match step {
      Ok(step) => step,
      Err(err) => return Self::fail(rx_buf, rx_pos, rx_len, rustls_plain, err),
    };
    let end = *rx_pos + discard;
    debug_assert!(end <= *rx_len);
    *rx_pos = end;
    if *rx_pos >= *rx_len {
      Self::clear_window(rx_buf, rx_pos, rx_len);
    }
    match step {
      Step::PeerClosed | Step::Closed => {
        *peer_closed = true;
        Self::clear_window(rx_buf, rx_pos, rx_len);
      }
      _ => {}
    }
    Ok(step)
  }
}

/// Decrypted bytes decoupled from the rustls state machine.
pub(super) struct PlainBuf {
  /// Block holding the bytes, dropped as soon as they are drained.
  buf: Option<PooledBuf>,
  /// First live byte of `buf`.
  pos: usize,
}

impl PlainBuf {
  /// Builds an empty window.
  pub(super) const fn new() -> Self {
    Self { buf: None, pos: 0 }
  }

  /// Number of live bytes.
  #[inline]
  fn len(&self) -> usize {
    self.buf.as_ref().map_or(0, PooledBuf::len)
  }

  /// Whether no byte is waiting.
  pub(super) fn is_empty(&self) -> bool {
    self.pos >= self.len()
  }

  /// Releases the block once its last byte was copied out.
  #[inline]
  fn release_if_drained(&mut self) {
    if self.is_empty() {
      self.buf = None;
      self.pos = 0;
    }
  }

  /// Copies up to `dst.len()` waiting bytes into `dst`.
  pub(super) fn copy_into(&mut self, dst: &mut [MaybeUninit<u8>]) -> usize {
    let Some(buf) = self.buf.as_mut() else {
      return 0;
    };
    let src = &buf.as_slice()[self.pos..];
    let cnt = src.len().min(dst.len());
    if cnt == 0 {
      return 0;
    }
    // SAFETY: `src` holds `cnt` initialized bytes and `dst` holds at least
    // `cnt` writable slots that do not overlap it.
    unsafe { copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr().cast::<u8>(), cnt) };
    self.pos += cnt;
    self.release_if_drained();
    cnt
  }

  /// Copies up to the entry capacity waiting bytes into `entry_li`.
  pub(super) fn copy_into_entry_li(&mut self, entry_li: &[IoSliceMutRaw]) -> usize {
    let Some(buf) = self.buf.as_mut() else {
      return 0;
    };
    let src = &buf.as_slice()[self.pos..];
    let mut idx = 0usize;
    let mut off = 0usize;
    let cnt = super::record::fill_entry_li(entry_li, &mut idx, &mut off, src);
    if cnt == 0 {
      return 0;
    }
    self.pos += cnt;
    self.release_if_drained();
    cnt
  }

  /// Makes room for `need` more bytes past the live ones.
  ///
  /// Returns false when the pool owns no block large enough, which only happens
  /// when the window already holds a full block.
  pub(super) fn reserve(&mut self, need: usize, pool: &BufPool) -> bool {
    if self.pos > 0
      && let Some(buf) = self.buf.as_mut()
    {
      let len = buf.len();
      buf.as_mut_slice().copy_within(self.pos..len, 0);
      // SAFETY: the move keeps exactly `len - pos` bytes initialized.
      unsafe { buf.set_len(len - self.pos) };
      self.pos = 0;
    }
    let want = self.len() + need;
    if self.buf.as_ref().is_some_and(|buf| buf.cap() >= want) {
      return true;
    }
    let Some(mut next) = pool.alloc_for(want) else {
      return false;
    };
    if let Some(old) = self.buf.take() {
      let live = old.as_slice();
      let head = next.as_mut_ptr();
      // SAFETY: `live` holds `live.len()` readable bytes and `next` reserves
      // that many writable bytes at its base; the two blocks do not overlap.
      unsafe { copy_nonoverlapping(live.as_ptr(), head, live.len()) };
      // SAFETY: the copy initialized exactly the copied prefix.
      unsafe { next.set_len(live.len()) };
    }
    self.buf = Some(next);
    true
  }

  /// Appends `src` after the live bytes, which `reserve` made room for.
  pub(super) fn push(&mut self, src: &[u8]) {
    let Some(buf) = self.buf.as_mut() else {
      return;
    };
    let base = buf.len();
    let head = buf.as_mut_ptr();
    // SAFETY: `reserve` reserved `src.len()` bytes past `base` and `src` does
    // not overlap the block.
    unsafe { copy_nonoverlapping(src.as_ptr(), head.add(base), src.len()) };
    // SAFETY: the copy initialized exactly the appended bytes.
    unsafe { buf.set_len(base + src.len()) };
  }
}

/// One role-specific unbuffered connection.
pub(super) enum UserConn {
  /// Client role.
  Client(UnbufferedClientConnection),
  /// Server role.
  Server(UnbufferedServerConnection),
}

/// Dispatches one call to the client or server connection of a [`UserConn`].
///
/// rustls keeps the two roles as distinct types, so each arm names the payload
/// `conn`. A method that builds a role-specific value passes one body per role;
/// every other method passes one body for both.
macro_rules! dispatch_conn {
  ($target:expr, |$client:ident| $client_body:expr, |$server:ident| $server_body:expr) => {
    match $target {
      UserConn::Client($client) => $client_body,
      UserConn::Server($server) => $server_body,
    }
  };
  ($target:expr, |$c:ident| $body:expr) => {
    match $target {
      UserConn::Client($c) => $body,
      UserConn::Server($c) => $body,
    }
  };
}

impl UserConn {
  /// Processes the records in `span` up to the next state.
  ///
  /// Kept out of line: rustls' record parser carries cold error and handshake
  /// paths whose `Arc`-backed types must not reach the hot decryption frame.
  #[inline(never)]
  fn process<'c, 'i>(&'c mut self, span: &'i mut [u8]) -> (Result<RoleState<'c, 'i>>, usize) {
    dispatch_conn!(
      self,
      |conn| {
        let status = conn.process_tls_records(span);
        (
          status
            .state
            .map(RoleState::Client)
            .map_err(super::record::rustls_err),
          status.discard,
        )
      },
      |conn| {
        let status = conn.process_tls_records(span);
        (
          status
            .state
            .map(RoleState::Server)
            .map_err(super::record::rustls_err),
          status.discard,
        )
      }
    )
  }

  /// Application protocol the handshake negotiated.
  #[inline]
  pub(super) fn alpn_protocol(&self) -> Option<&[u8]> {
    dispatch_conn!(self, |conn| conn.alpn_protocol())
  }

  /// Whether a control record is buffered for transmission.
  #[inline]
  fn wants_write(&self) -> bool {
    dispatch_conn!(self, |conn| conn.wants_write())
  }

  /// Whether the handshake still has records to exchange.
  #[inline]
  fn is_handshaking(&self) -> bool {
    dispatch_conn!(self, |conn| conn.is_handshaking())
  }

  /// Negotiated protocol version, once the handshake picked one.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  #[inline]
  pub(super) fn protocol_version(&self) -> Option<ProtocolVersion> {
    dispatch_conn!(self, |conn| conn.protocol_version())
  }

  /// Negotiated record cipher suite, once the handshake picked one.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  #[inline]
  pub(super) fn cipher_suite(&self) -> Option<CipherSuite> {
    dispatch_conn!(self, |conn| conn
      .negotiated_cipher_suite()
      .map(|suite| suite.suite()))
  }
}

/// State of either role.
enum RoleState<'c, 'i> {
  /// Client state.
  Client(ConnectionState<'c, 'i, ClientConnectionData>),
  /// Server state.
  Server(ConnectionState<'c, 'i, ServerConnectionData>),
}

/// What the caller wants from the data state.
pub(super) enum Want<'a> {
  /// Advance without handling application data.
  Park,
  /// Copy decrypted bytes into the destination.
  Copy(&'a mut [MaybeUninit<u8>]),
  /// Copy decrypted bytes straight into the entries of a vector.
  CopyVec(&'a [IoSliceMutRaw]),
  /// Encrypt the source once the write direction opens.
  Encrypt(&'a [u8]),
  /// Encrypt the contiguous entries of a vector without staging their bytes.
  EncryptVec(&'a [IoSliceRaw]),
  /// Queue a close notification once the write direction opens.
  Close,
}

/// One driven outcome.
pub(super) enum Step {
  /// A handshake, alert or key-update record ready to transmit.
  Control(PooledBuf),
  /// Encrypted application records ready to transmit, with the plaintext count
  /// they consumed.
  Record(PooledBuf, usize),
  /// The machine advanced; run another step.
  Again,
  /// Decrypted bytes were copied to the caller's destination.
  Read(usize),
  /// Decrypted bytes were parked; `left` marks a parking destination that ran
  /// out of pooled room, so the peer must be asked to slow down.
  Parked { left: bool },
  /// The write direction is open and nothing is pending.
  Open,
  /// More ciphertext is required.
  Input,
  /// The peer sent a close notification.
  PeerClosed,
  /// Both directions are closed.
  Closed,
  /// The kernel owns record protection.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  Kernel,
}
