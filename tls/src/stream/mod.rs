//! Connector, acceptor and the unbuffered TLS stream.
//!
//! The stream drives rustls' unbuffered state machine directly over any
//! ownership-lending transport. Ciphertext is read into one pool block, handed
//! to `UnbufferedConnectionCommon::process_tls_records` in place, and the
//! block returns to the pool as soon as its last complete record is consumed.
//! rustls returns each decrypted record as an owned chunk, which is copied into
//! the caller's buffer, and a record that does not fit is parked in a second
//! block that is released the moment the reader catches up.
//!
//! On a Linux build with the `ktls` feature the stream hands its traffic keys
//! to the kernel as soon as the handshake reaches the write state and nothing
//! is buffered, then drops the whole rustls machine: record protection moves
//! into the socket and the userspace TLS footprint becomes zero. The machine
//! takes the post-handshake traffic-key handling with it, so an offloaded
//! connection does not follow a TLS 1.3 `KeyUpdate` and does not track the
//! cipher-suite confidentiality limit; see [`TlsStream`] and [`KtlsState`].
//!
//! The module splits along the state it drives: [`connector`] owns the client
//! and server fronts, [`state`] owns the machine and its record windows,
//! [`record`] seals and copies records, [`drive`] moves ciphertext over the
//! transport, [`rw`] runs the read and write transfers, [`handshake`] finishes
//! the negotiation, [`split`] owns the two halves, and [`ktls`] performs the
//! kernel hand-off.

use alloc::Layout;
use core::{mem::size_of, ptr::NonNull, slice};
use std::{alloc, cell::RefCell, ptr, rc::Rc, sync};

use hio_buf::{BufPool, SizeClass};
use hio_sync::Mutex;
#[cfg(all(target_os = "linux", feature = "ktls"))]
use hio_trait::AsKtlsFd;
use hio_trait::{
  AsDriverSock, AsyncReadRent, AsyncReadRentVec, AsyncReadable, AsyncWriteRent, AsyncWriteRentVec,
  BufResult, IoBuf, IoBufMut, IoResult, IoVecBuf, IoVecBufMut, NetDriver,
};
use rustls::{ClientConfig, ServerConfig};

use crate::error::Result;

mod connector;
mod drive;
mod handshake;
mod idle;
#[cfg(all(target_os = "linux", feature = "ktls"))]
mod ktls;
mod record;
mod rw;
mod sni;
mod split;
mod state;

pub use connector::{SniFuture, SniResolve, TlsAcceptor, TlsConnector};
#[cfg(test)]
use drive::{Session, SplitIo};
use drive::{SplitShared, Whole};
use handshake::{flush_via, handshake_via, shutdown_via};
pub use idle::TlsState;
use sni::SniSniffer;
pub use sni::parse_client_hello_sni;
pub use split::{TlsReadHalf, TlsSplit, TlsWriteHalf};
#[cfg(test)]
use state::{PlainBuf, Step, TlsMode, Want};
use state::{TlsCore, UserTlsState};

/// Shared rustls configuration; rustls itself requires the `Arc`.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
type SharedCfg<T> = sync::Arc<T>;

/// Largest number of bytes a record wrapper adds: header, explicit nonce, tag.
const RECORD_OVERHEAD_MAX: usize = 5 + 8 + 16;
/// Largest plaintext a single TLS record carries.
///
/// One wrapper below the full 16 KiB record keeps plaintext plus wrapper
/// inside one `K16` pool block, so a full-size record no longer forces the
/// `K64` class on the windows and the pack paths. rustls accepts records
/// smaller than the maximum, and the 29 bytes per record cost about 0.2% of
/// the payload.
const RECORD_PLAIN_MAX: usize = 16 * 1024 - RECORD_OVERHEAD_MAX;
/// Largest plaintext one write batches: four records fit in one `K64` pooled block.
///
/// Four capped records plus their wrappers fill the `K64` class (65,536 bytes)
/// so the full write batch packs into a single block and transport call.
const WRITE_BATCH_MAX: usize = 4 * RECORD_PLAIN_MAX;
/// Smallest block a ciphertext window starts from; it grows on demand.
///
/// A filled read raises the class, so a bulk stream soon leases the `K64` class
/// and reads four records per transport call, while an interactive stream keeps
/// a small block.
const RECORD_BLOCK: SizeClass = SizeClass::K4;
/// Scratch block for a handshake record, grown only when a message is larger.
const HANDSHAKE_BLOCK: SizeClass = SizeClass::K16;
/// Scatter/gather entries one call inspects.
const VEC_ENTRY_MAX: usize = 16;

/// Bytes the userspace state machine of one connection occupies.
///
/// A stream that handed its keys to the kernel reports zero through
/// [`TlsStream::user_tls_size`]; this constant is the ceiling a userspace
/// connection adds on top of its transport.
pub const USER_TLS_SIZE: usize = size_of::<UserTlsState>();

/// Transport a [`TlsStream`] runs over.
///
/// On a Linux build with the `ktls` feature the transport must also report a
/// kernel TLS descriptor through [`hio_trait::AsKtlsFd`], because the stream
/// hands its traffic keys to the kernel as soon as the handshake completes.
/// Every other build accepts any ownership-lending stream.
#[cfg(all(target_os = "linux", feature = "ktls"))]
pub trait TlsIo: AsyncReadRentVec + AsyncWriteRentVec + AsyncReadable + AsKtlsFd {}

#[cfg(all(target_os = "linux", feature = "ktls"))]
impl<T: AsyncReadRentVec + AsyncWriteRentVec + AsyncReadable + AsKtlsFd> TlsIo for T {}

/// Transport a [`TlsStream`] runs over.
#[cfg(not(all(target_os = "linux", feature = "ktls")))]
pub trait TlsIo: AsyncReadRentVec + AsyncWriteRentVec {}

#[cfg(not(all(target_os = "linux", feature = "ktls")))]
impl<T: AsyncReadRentVec + AsyncWriteRentVec> TlsIo for T {}

/// Read half transport accepted by [`TlsStream::into_split_with`].
///
/// On Linux with `ktls`, the read half must also expose [`AsKtlsFd`] so a
/// post-offload `close_notify` alert reported as `EIO` can be verified and
/// consumed on the split reader.
#[cfg(all(target_os = "linux", feature = "ktls"))]
pub trait TlsReadIo: AsyncReadRentVec + AsKtlsFd {}

#[cfg(all(target_os = "linux", feature = "ktls"))]
impl<T: AsyncReadRentVec + AsKtlsFd> TlsReadIo for T {}

/// Read half transport accepted by [`TlsStream::into_split_with`].
#[cfg(not(all(target_os = "linux", feature = "ktls")))]
pub trait TlsReadIo: AsyncReadRentVec {}

#[cfg(not(all(target_os = "linux", feature = "ktls")))]
impl<T: AsyncReadRentVec> TlsReadIo for T {}

/// Turns on traffic-secret extraction for kernel TLS offload.
///
/// Offload needs the raw traffic keys, which rustls only keeps when the
/// configuration asks for them. The setting costs nothing when no offload is
/// attempted, so it can stay on for every server and client.
pub trait SecretExtract {
  /// Marks the configuration so a completed handshake can expose its secrets.
  fn enable_secret_extraction(&mut self);
}

impl SecretExtract for ClientConfig {
  #[inline]
  fn enable_secret_extraction(&mut self) {
    self.enable_secret_extraction = true;
  }
}

impl SecretExtract for ServerConfig {
  #[inline]
  fn enable_secret_extraction(&mut self) {
    self.enable_secret_extraction = true;
  }
}

/// How far one stream got towards kernel TLS record protection.
///
/// [`TlsStream::ktls_state`] reports the answer for the stream it is called on,
/// while [`crate::ktls_compiled`] and [`hio_trait::Cap`] describe the build and
/// the kernel in general. A stream that never reached an offload decision, or
/// that cannot offload at all, reports [`KtlsState::Unsupported`]; the variant
/// does not promise that a later call cannot offload, only that the stream is
/// not kernel-protected now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KtlsState {
  /// The stream runs userspace TLS: kernel TLS is absent from the build, the
  /// transport exposes no raw descriptor, the kernel lacks the `tls` module, or
  /// the userspace machine still owns buffered records.
  Unsupported,
  /// The negotiated cipher suite has no kernel record format, so the stream
  /// stays on userspace TLS even though the kernel could offload another suite.
  CipherUnsupported,
  /// The kernel owns record protection and the userspace machine is gone.
  ///
  /// kTLS has no interface for post-handshake traffic keys, so this state does
  /// not process a TLS 1.3 `KeyUpdate` from the peer and does not track the
  /// confidentiality limit of the cipher suite. A connection that must survive
  /// either has to be rebuilt before the limit, or kept on userspace TLS.
  Offloaded,
  /// The hand-off consumed the userspace machine but installing the keys
  /// failed; the stream is poisoned and reports `ConnectionAborted` from then on.
  Failed,
}

/// TLS stream over an ownership-lending transport.
///
/// # Kernel offload
///
/// Once [`Self::is_ktls_offloaded`] returns true the kernel protects the
/// records and the userspace machine is gone. Three consequences follow from the
/// kernel interface: on a transport that does not surface `TLS_GET_RECORD_TYPE`
/// control messages (`recvmsg` cmsg), a post-handshake control record, such as
/// a TLS 1.3 `NewSessionTicket` or a `close_notify`, makes kernel reads fail
/// with `EIO` instead of being returned as plain data; [`AsyncWriteRent::shutdown`]
/// can only half-close the transport, because the kernel has no interface to
/// originate an alert; and post-handshake traffic-key maintenance is not
/// performed, so a `KeyUpdate` from the peer and the cipher-suite
/// confidentiality limit are the caller's responsibility. Keep
/// `send_tls13_tickets = 0` on an offloaded server whose peer reads through
/// plain `recv`/`read`, and rebuild a long-lived offloaded connection before it
/// reaches the confidentiality limit of its cipher suite, or when the peer
/// requires a key update.
///
/// # Back-pressure
///
/// A write that finds more decrypted data waiting than one pooled block can
/// park returns [`ErrorKind::WouldBlock`](hio_trait::ErrorKind::WouldBlock)
/// until the application reads it.
///
/// Dropping the stream never sends a close notification; call
/// [`AsyncWriteRent::shutdown`] for a clean end of the userspace path.
pub struct TlsStream<S: TlsIo> {
  /// Wrapped transport.
  io: S,
  /// Shared TLS state and record window.
  core: TlsCore,
}

impl<S: TlsIo> TlsStream<S> {
  /// Wraps `io` with a fresh userspace state machine.
  fn new(io: S, pool: Rc<BufPool>, conn: state::UserConn, extract: bool) -> Self {
    Self {
      io,
      core: TlsCore::new(pool, conn, extract),
    }
  }

  /// Whether record protection moved into the kernel.
  #[inline]
  pub fn is_ktls_offloaded(&self) -> bool {
    matches!(self.ktls_state(), KtlsState::Offloaded)
  }

  /// How far this stream got towards kernel TLS record protection.
  ///
  /// The answer describes this connection, not the build: [`KtlsState::Unsupported`]
  /// covers both a kernel without the `tls` module and a userspace machine that
  /// still holds buffered records, while [`KtlsState::CipherUnsupported`] names
  /// the suite the kernel cannot protect.
  #[inline]
  pub fn ktls_state(&self) -> KtlsState {
    self.core.ktls_state()
  }

  /// Bytes the userspace TLS machine still occupies, or zero after offload.
  ///
  /// This is the size of the state machine itself; it excludes the transport and
  /// the record window, which is only leased while bytes are in flight.
  #[inline]
  pub fn user_tls_size(&self) -> usize {
    self.core.user_tls_size()
  }

  /// Application protocol the handshake negotiated.
  ///
  /// Both userspace connections and kernel-offloaded connections retain the
  /// negotiated protocol (with `h2`, `http/1.1`, and up to 14-byte custom
  /// protocols stored inline and longer protocols boxed behind a thin
  /// pointer).
  #[inline]
  pub fn alpn_protocol(&self) -> Option<&[u8]> {
    self.core.alpn_protocol()
  }

  /// Whether a read would make progress without touching the transport.
  #[inline]
  pub fn has_buffered_read(&self) -> bool {
    self.core.has_buffered_read()
  }

  /// Waits until a read would make progress.
  ///
  /// Decrypted bytes and a peer close answer at once; otherwise the transport's
  /// own readiness wait runs without consuming a byte.
  ///
  /// # Errors
  ///
  /// Reports a transport that cannot observe readiness.
  pub async fn readable(&self) -> IoResult<()>
  where
    S: AsyncReadable,
  {
    // A cancelled or failed transfer left the record stream misaligned, so a
    // readiness wait would park on a transport that can never deliver a valid
    // record again.
    if let Err(err) = self.core.check_alive() {
      return Err(err.into());
    }
    if self.has_buffered_read() {
      return Ok(());
    }
    self.io.readable().await
  }

  /// Borrows the wrapped transport.
  #[inline]
  pub fn get_ref(&self) -> &S {
    &self.io
  }

  /// Splits the stream into independently owned read and write halves.
  ///
  /// `split` divides the transport, which keeps `hio_tls` decoupled from every
  /// concrete socket crate: `into_split_with(TcpStream::into_split)` works as
  /// well as a hand-written closure. Both halves share one TLS state and two
  /// single-core locks, one per direction, so a read and a write run at the same
  /// time without ever borrowing the state machine across an `.await`.
  ///
  /// Kernel offload is decided before the split. A stream that could not hand
  /// its keys over, for example because the handshake left session tickets
  /// queued, keeps running the userspace machine: the two halves no longer own
  /// the transport as one value and cannot install the keys themselves.
  #[expect(
    clippy::type_complexity,
    reason = "the two halves are the point of the split and stay a single return value"
  )]
  pub fn into_split_with<R, W>(
    self,
    split: impl FnOnce(S) -> (R, W),
  ) -> (TlsReadHalf<R, W>, TlsWriteHalf<R, W>)
  where
    R: TlsReadIo,
    W: AsyncWriteRentVec,
  {
    let Self { io, core } = self;
    let alpn = Alpn::from_proto(core.alpn_protocol());
    let (rx, tx) = split(io);
    let shared = Rc::new(SplitShared {
      core: RefCell::new(core),
      rx: Mutex::new(rx),
      tx: Mutex::new(tx),
      alpn,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      consume_close_notify: AsKtlsFd::ktls_consume_close_notify,
    });
    (
      TlsReadHalf::new(Rc::clone(&shared)),
      TlsWriteHalf::new(shared),
    )
  }

  /// Rejects a desynchronised stream and performs a pending kernel offload.
  #[inline]
  fn prepare_io(&mut self) -> Result<()> {
    self.core.check_alive()?;
    #[cfg(all(target_os = "linux", feature = "ktls"))]
    self.offload()?;
    Ok(())
  }

  /// Borrows the shared driver over the whole transport.
  #[inline]
  fn whole(&mut self) -> Whole<'_, S> {
    Whole {
      io: &mut self.io,
      core: &mut self.core,
    }
  }

  /// Seeds the receive window with ciphertext already read from the transport.
  ///
  /// The handshake consumes the block in place, so a lazy server handshake
  /// never reads its first ClientHello twice.
  fn seed(&mut self, buf: hio_buf::PooledBuf) {
    self.core.seed_window(buf);
  }

  /// Drives the machine until the handshake can carry application data.
  async fn handshake(&mut self) -> Result<()> {
    handshake_via(self.whole(), None).await
  }

  /// Drives the server handshake and returns any SNI hostname presented by the client.
  async fn handshake_with_sni(&mut self) -> Result<Option<Box<str>>> {
    let mut sniffer = SniSniffer::new();
    handshake_via(self.whole(), Some(&mut sniffer)).await?;
    Ok(sniffer.into_sni())
  }
}

impl<S: TlsIo> AsyncReadRent for TlsStream<S> {
  async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    if let Err(err) = self.prepare_io() {
      return (Err(err.into()), buf);
    }
    rw::read_via(self.whole(), buf).await
  }
}

impl<S: TlsIo> AsyncReadRentVec for TlsStream<S> {
  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    if let Err(err) = self.prepare_io() {
      return (Err(err.into()), buf);
    }
    rw::read_vec_via(self.whole(), buf).await
  }
}

impl<S: TlsIo> AsyncWriteRent for TlsStream<S> {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    if let Err(err) = self.prepare_io() {
      return (Err(err.into()), buf);
    }
    rw::write_via(self.whole(), buf).await
  }

  async fn flush(&mut self) -> IoResult<()> {
    flush_via(self.whole()).await.map_err(Into::into)
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    shutdown_via(self.whole()).await.map_err(Into::into)
  }
}

impl<S: TlsIo> AsyncWriteRentVec for TlsStream<S> {
  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    if let Err(err) = self.prepare_io() {
      return (Err(err.into()), buf);
    }
    rw::write_vec_via(self.whole(), buf).await
  }
}

impl<S: TlsIo + AsyncReadable> AsyncReadable for TlsStream<S> {
  #[inline]
  fn has_buffered_read(&self) -> bool {
    TlsStream::has_buffered_read(self) || self.io.has_buffered_read()
  }

  async fn readable(&self) -> IoResult<()> {
    TlsStream::readable(self).await
  }
}

impl<S: TlsIo, D: NetDriver> AsDriverSock<D> for TlsStream<S>
where
  S: AsDriverSock<D>,
{
  #[inline]
  fn driver(&self) -> &Rc<D> {
    self.io.driver()
  }

  #[inline]
  fn driver_sock(&self) -> &D::Sock {
    self.io.driver_sock()
  }
}

/// Maximum inline ALPN byte length stored without a heap allocation.
const INLINE_ALPN_MAX: usize = 14;

/// Header bytes prepended to a heap-allocated ALPN string.
const HEAP_LEN_BYTES: usize = 2;

/// Non-zero inline ALPN byte length (`1..=14`), preserving enum niches.
#[repr(u8)]
#[derive(Clone, Copy)]
pub(super) enum InlineLen {
  One = 1,
  Two = 2,
  Three = 3,
  Four = 4,
  Five = 5,
  Six = 6,
  Seven = 7,
  Eight = 8,
  Nine = 9,
  Ten = 10,
  Eleven = 11,
  Twelve = 12,
  Thirteen = 13,
  Fourteen = 14,
}

impl InlineLen {
  /// Encodes a non-zero length within `1..=14`.
  #[inline]
  const fn from_len(len: usize) -> Option<Self> {
    match len {
      1 => Some(Self::One),
      2 => Some(Self::Two),
      3 => Some(Self::Three),
      4 => Some(Self::Four),
      5 => Some(Self::Five),
      6 => Some(Self::Six),
      7 => Some(Self::Seven),
      8 => Some(Self::Eight),
      9 => Some(Self::Nine),
      10 => Some(Self::Ten),
      11 => Some(Self::Eleven),
      12 => Some(Self::Twelve),
      13 => Some(Self::Thirteen),
      14 => Some(Self::Fourteen),
      _ => None,
    }
  }
}

/// Thin pointer owning a heap-allocated ALPN byte string.
///
/// Stores a native-endian `u16` byte count in the first two bytes followed by
/// the protocol bytes in a single byte-aligned allocation so `Alpn::Heap` adds
/// no extra size beyond one pointer.
pub(super) struct ThinAlpn {
  ptr: NonNull<u8>,
}

impl ThinAlpn {
  /// Allocates and copies `proto` (clamped to `u16::MAX` bytes).
  fn new(proto: &[u8]) -> Self {
    let len = proto.len().min(u16::MAX as usize);
    let layout =
      Layout::array::<u8>(HEAP_LEN_BYTES + len).expect("ALPN length fits in allocation layout");
    // SAFETY: `HEAP_LEN_BYTES + len` is at least 2, so `layout.size() > 0`.
    let raw = unsafe { alloc::alloc(layout) };
    let ptr = NonNull::new(raw).unwrap_or_else(|| alloc::handle_alloc_error(layout));
    let hdr = (len as u16).to_ne_bytes();
    // SAFETY: `raw` is freshly allocated with at least `HEAP_LEN_BYTES + len`
    // writable bytes and `hdr` does not overlap it.
    unsafe {
      ptr::copy_nonoverlapping(hdr.as_ptr(), raw, HEAP_LEN_BYTES);
      ptr::copy_nonoverlapping(proto.as_ptr(), raw.add(HEAP_LEN_BYTES), len);
    }
    Self { ptr }
  }

  /// Byte length stored in the leading header.
  #[inline]
  fn len(&self) -> usize {
    let mut hdr = [0u8; HEAP_LEN_BYTES];
    // SAFETY: `self.ptr` always points to an initialized `2 + len` allocation.
    unsafe {
      ptr::copy_nonoverlapping(self.ptr.as_ptr(), hdr.as_mut_ptr(), HEAP_LEN_BYTES);
    }
    u16::from_ne_bytes(hdr) as usize
  }

  /// Borrowed protocol slice.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    let len = self.len();
    // SAFETY: `self.ptr.as_ptr().add(2)` points to `len` initialized bytes
    // live for `&self`.
    unsafe { slice::from_raw_parts(self.ptr.as_ptr().add(HEAP_LEN_BYTES), len) }
  }
}

impl Clone for ThinAlpn {
  #[inline]
  fn clone(&self) -> Self {
    Self::new(self.as_slice())
  }
}

impl Drop for ThinAlpn {
  fn drop(&mut self) {
    let len = self.len();
    let layout = Layout::array::<u8>(HEAP_LEN_BYTES + len)
      .expect("stored ALPN length matches allocation layout");
    // SAFETY: `self.ptr` was allocated with `alloc::alloc(layout)` and has
    // not been freed yet.
    unsafe {
      alloc::dealloc(self.ptr.as_ptr(), layout);
    }
  }
}

/// Application protocol the handshake negotiated.
///
/// Well-known values (`h2`, `http/1.1`), empty, and custom strings up to 14
/// bytes are stored inline inside 16 bytes without touching the heap; longer
/// protocol names fall back to a single thin pointer. This value lives on
/// `TlsMode::Kernel` after offload and on `SplitShared` after a stream split,
/// keeping `TlsCore` at rest within 24 bytes.
#[derive(Clone)]
pub(super) enum Alpn {
  /// No protocol was negotiated (or an empty slice was returned).
  None,
  /// HTTP/2 (`h2`).
  H2,
  /// HTTP/1.1 (`http/1.1`).
  Http11,
  /// Inline custom protocol (`1..=14` bytes).
  Inline {
    len: InlineLen,
    buf: [u8; INLINE_ALPN_MAX],
  },
  /// Heap-allocated protocol exceeding 14 bytes.
  Heap(ThinAlpn),
}

impl Alpn {
  /// Classifies the protocol rustls recorded.
  pub(super) fn from_proto(proto: Option<&[u8]>) -> Self {
    let Some(bytes) = proto else {
      return Self::None;
    };
    if bytes.is_empty() {
      return Self::None;
    }
    if bytes == b"h2".as_slice() {
      return Self::H2;
    }
    if bytes == b"http/1.1".as_slice() {
      return Self::Http11;
    }
    if let Some(len) = InlineLen::from_len(bytes.len()) {
      let mut buf = [0u8; INLINE_ALPN_MAX];
      buf[..bytes.len()].copy_from_slice(bytes);
      return Self::Inline { len, buf };
    }
    Self::Heap(ThinAlpn::new(bytes))
  }

  /// Protocol bytes, or `None` when nothing was negotiated.
  #[inline]
  pub(super) fn as_slice(&self) -> Option<&[u8]> {
    match self {
      Self::None => None,
      Self::H2 => Some(b"h2".as_slice()),
      Self::Http11 => Some(b"http/1.1".as_slice()),
      Self::Inline { len, buf } => Some(&buf[..(*len as usize)]),
      Self::Heap(thin) => Some(thin.as_slice()),
    }
  }
}

#[cfg(test)]
#[path = "../../tests/unit/stream.rs"]
mod test;
