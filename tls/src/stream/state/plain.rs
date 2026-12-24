//! Plaintext parking buffer, role connection dispatch, and step types.

use core::{mem::MaybeUninit, ptr::copy_nonoverlapping};

use hio_buf::{BufPool, PooledBuf};
use hio_trait::{IoSliceMutRaw, IoSliceRaw};
#[cfg(all(target_os = "linux", feature = "ktls"))]
use rustls::{CipherSuite, ProtocolVersion};
use rustls::{
  client::{ClientConnectionData, UnbufferedClientConnection},
  server::{ServerConnectionData, UnbufferedServerConnection},
  unbuffered::ConnectionState,
};

use super::super::record::fill_entry_li;
use crate::error::Result;

/// Decrypted bytes decoupled from the rustls state machine.
pub(in crate::stream) struct PlainBuf {
  /// Block holding the bytes, dropped as soon as they are drained.
  buf: Option<PooledBuf>,
  /// First live byte of `buf`.
  pos: usize,
}

impl PlainBuf {
  /// Builds an empty window.
  pub(in crate::stream) const fn new() -> Self {
    Self { buf: None, pos: 0 }
  }

  /// Number of live bytes.
  #[inline]
  fn len(&self) -> usize {
    self.buf.as_ref().map_or(0, PooledBuf::len)
  }

  /// Whether no byte is waiting.
  pub(in crate::stream) fn is_empty(&self) -> bool {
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
    let cnt = fill_entry_li(entry_li, &mut idx, &mut off, src);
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
  pub(in crate::stream) fn reserve(&mut self, need: usize, pool: &BufPool) -> bool {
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
  pub(in crate::stream) fn push(&mut self, src: &[u8]) {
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
pub(in crate::stream) enum UserConn {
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
  pub(super) fn process<'c, 'i>(
    &'c mut self,
    span: &'i mut [u8],
  ) -> (Result<RoleState<'c, 'i>>, usize) {
    dispatch_conn!(
      self,
      |conn| {
        let status = conn.process_tls_records(span);
        (
          status
            .state
            .map(RoleState::Client)
            .map_err(super::super::record::rustls_err),
          status.discard,
        )
      },
      |conn| {
        let status = conn.process_tls_records(span);
        (
          status
            .state
            .map(RoleState::Server)
            .map_err(super::super::record::rustls_err),
          status.discard,
        )
      }
    )
  }

  /// Application protocol the handshake negotiated.
  #[inline]
  pub(in crate::stream) fn alpn_protocol(&self) -> Option<&[u8]> {
    dispatch_conn!(self, |conn| conn.alpn_protocol())
  }

  /// Whether a control record is buffered for transmission.
  #[inline]
  pub(in crate::stream) fn wants_write(&self) -> bool {
    dispatch_conn!(self, |conn| conn.wants_write())
  }

  /// Whether the handshake still has records to exchange.
  #[inline]
  pub(in crate::stream) fn is_handshaking(&self) -> bool {
    dispatch_conn!(self, |conn| conn.is_handshaking())
  }

  /// Negotiated protocol version, once the handshake picked one.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  #[inline]
  pub(in crate::stream) fn protocol_version(&self) -> Option<ProtocolVersion> {
    dispatch_conn!(self, |conn| conn.protocol_version())
  }

  /// Negotiated record cipher suite, once the handshake picked one.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  #[inline]
  pub(in crate::stream) fn cipher_suite(&self) -> Option<CipherSuite> {
    dispatch_conn!(self, |conn| conn
      .negotiated_cipher_suite()
      .map(|suite| suite.suite()))
  }
}

/// State of either role.
pub(super) enum RoleState<'c, 'i> {
  /// Client state.
  Client(ConnectionState<'c, 'i, ClientConnectionData>),
  /// Server state.
  Server(ConnectionState<'c, 'i, ServerConnectionData>),
}

/// What the caller wants from the data state.
pub(in crate::stream) enum Want<'a> {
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
pub(in crate::stream) enum Step {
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
