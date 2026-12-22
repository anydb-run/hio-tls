//! Detached TLS state helpers for parking connections on an idle poll set.

use std::result::Result as StdResult;

use super::{KtlsState, TlsIo, TlsStream, state::TlsCore};

/// TLS state detached from the transport.
///
/// [`crate::TlsStream::into_parts`] hands this value back beside the transport
/// so a caller can drop or replace the transport while keeping the negotiated
/// state, and [`crate::TlsStream::from_parts`] installs it on another transport.
pub struct TlsState {
  /// Machine and record windows of the connection.
  core: TlsCore,
}

impl TlsState {
  /// Whether record protection moved into the kernel.
  #[inline]
  pub fn is_ktls_offloaded(&self) -> bool {
    matches!(self.core.ktls_state(), KtlsState::Offloaded)
  }

  /// Whether a read would make progress without touching the transport.
  #[inline]
  pub fn has_buffered_read(&self) -> bool {
    self.core.has_buffered_read()
  }

  /// Bytes the userspace TLS machine still occupies, or zero after offload.
  #[inline]
  pub fn user_tls_size(&self) -> usize {
    self.core.user_tls_size()
  }

  /// Application protocol the handshake negotiated.
  #[inline]
  pub fn alpn_protocol(&self) -> Option<&[u8]> {
    self.core.alpn_protocol()
  }
}

impl<S: TlsIo> TlsStream<S> {
  /// Takes the transport out of a kernel-offloaded stream.
  ///
  /// The stream is returned unchanged when record protection still runs in
  /// userspace, because dropping the state machine would lose the negotiated
  /// keys and any buffered record.
  ///
  /// # Errors
  ///
  /// Returns `self` when the stream is not kernel-offloaded.
  pub fn into_inner_ktls(self) -> StdResult<S, Self> {
    if !self.is_ktls_offloaded() {
      return Err(self);
    }
    Ok(self.io)
  }

  /// Splits the stream into its transport and its negotiated TLS state.
  #[inline]
  pub fn into_parts(self) -> (S, TlsState) {
    let Self { io, core } = self;
    (io, TlsState { core })
  }

  /// Rebuilds a stream from a transport and a previously detached state.
  #[inline]
  pub fn from_parts(io: S, state: TlsState) -> Self {
    Self {
      io,
      core: state.core,
    }
  }
}
