//! Owning read and write halves of a split stream.
//!
//! Both halves share one TLS state and two single-core locks, one per
//! direction, so a read and a write run at the same time without ever borrowing
//! the state machine across an `.await`.

use std::{ops::Deref, rc::Rc};

use hio_trait::{
  AsyncReadRent, AsyncReadRentVec, AsyncWriteRent, AsyncWriteRentVec, BufResult, IoBuf, IoBufMut,
  IoResult, IoVecBuf, IoVecBufMut,
};

use super::{
  drive::{SplitIo, SplitShared},
  handshake::{flush_via, shutdown_via},
  rw::{read_vec_via, read_via, write_vec_via, write_via},
};

/// Shared view of the two halves of a split stream.
///
/// Both halves dereference to this type, so the accessors that describe the
/// shared connection are written and documented once. A value of this type only
/// exists through [`TlsReadHalf`] or [`TlsWriteHalf`]; it is never constructed on
/// its own.
pub struct TlsSplit<R: AsyncReadRentVec, W: AsyncWriteRentVec> {
  /// State shared with the sibling half.
  shared: Rc<SplitShared<R, W>>,
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> TlsSplit<R, W> {
  /// Builds the shared view over `shared`.
  #[inline]
  fn new(shared: Rc<SplitShared<R, W>>) -> Self {
    Self { shared }
  }

  /// Whether record protection moved into the kernel.
  #[inline]
  pub fn is_ktls_offloaded(&self) -> bool {
    self.shared.core.borrow().kernel()
  }

  /// Bytes the userspace TLS machine still occupies, or zero after offload.
  #[inline]
  pub fn user_tls_size(&self) -> usize {
    self.shared.core.borrow().user_tls_size()
  }

  /// Application protocol the handshake negotiated.
  ///
  /// The halves read from the copy extracted at split time, so any protocol
  /// (including custom strings beyond `h2` and `http/1.1`) stays readable even
  /// after kernel offload dropped the rustls machine.
  #[inline]
  pub fn alpn_protocol(&self) -> Option<&[u8]> {
    self.shared.alpn.as_slice()
  }

  /// Borrows the shared driver.
  #[inline]
  fn driver(&self) -> SplitIo<'_, R, W> {
    SplitIo {
      shared: &self.shared,
    }
  }
}

/// Owning read half of a [`TlsStream`](super::TlsStream).
///
/// The half shares the TLS state and both transport directions with its write
/// counterpart, so a read and a write make progress at the same time. Only one
/// transfer at a time uses each direction; the locks queue the rest.
pub struct TlsReadHalf<R: AsyncReadRentVec, W: AsyncWriteRentVec> {
  /// Shared view of both halves.
  split: TlsSplit<R, W>,
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> TlsReadHalf<R, W> {
  /// Builds a read half over the shared state.
  #[inline]
  pub(super) fn new(shared: Rc<SplitShared<R, W>>) -> Self {
    Self {
      split: TlsSplit::new(shared),
    }
  }
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> Deref for TlsReadHalf<R, W> {
  type Target = TlsSplit<R, W>;

  #[inline]
  fn deref(&self) -> &Self::Target {
    &self.split
  }
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> AsyncReadRent for TlsReadHalf<R, W> {
  async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    read_via(self.split.driver(), buf).await
  }
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> AsyncReadRentVec for TlsReadHalf<R, W> {
  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    read_vec_via(self.split.driver(), buf).await
  }
}

/// Owning write half of a [`TlsStream`](super::TlsStream).
pub struct TlsWriteHalf<R: AsyncReadRentVec, W: AsyncWriteRentVec> {
  /// Shared view of both halves.
  split: TlsSplit<R, W>,
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> TlsWriteHalf<R, W> {
  /// Builds a write half over the shared state.
  #[inline]
  pub(super) fn new(shared: Rc<SplitShared<R, W>>) -> Self {
    Self {
      split: TlsSplit::new(shared),
    }
  }
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> Deref for TlsWriteHalf<R, W> {
  type Target = TlsSplit<R, W>;

  #[inline]
  fn deref(&self) -> &Self::Target {
    &self.split
  }
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> AsyncWriteRent for TlsWriteHalf<R, W> {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    write_via(self.split.driver(), buf).await
  }

  async fn flush(&mut self) -> IoResult<()> {
    flush_via(self.split.driver()).await.map_err(Into::into)
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    shutdown_via(self.split.driver()).await.map_err(Into::into)
  }
}

impl<R: AsyncReadRentVec, W: AsyncWriteRentVec> AsyncWriteRentVec for TlsWriteHalf<R, W> {
  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    write_vec_via(self.split.driver(), buf).await
  }
}
