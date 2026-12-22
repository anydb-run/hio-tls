//! Failure vocabulary of the TLS layer.

use core::result::Result as CoreResult;
use std::io::Error as StdIoError;

use hio_trait::{ErrorKind, IoError};
use rustls::Error as RustlsError;
use thiserror::Error as ThisError;

/// Why a TLS operation failed.
#[derive(Debug, ThisError)]
pub enum TlsError {
  /// The rustls state machine rejected the operation; forwarded unchanged.
  #[error(transparent)]
  Rustls(#[from] RustlsError),
  /// A transport failure; forwarded unchanged.
  #[error(transparent)]
  Io(#[from] IoError),
  /// The server name is not a valid DNS name.
  #[error("invalid DNS name")]
  InvalidDnsName,
  /// The transport ended before the peer sent a close notification.
  #[error("TLS stream ended without a close notification")]
  UnexpectedEof,
  /// A record needs more room than the largest pool block.
  #[error("TLS record exceeds every pool block")]
  RecordOverflow,
  /// The handshake stopped before application data could flow.
  #[error("TLS handshake did not complete")]
  HandshakeIncomplete,
  /// The resolver found no configuration for the presented server name.
  #[error("no TLS configuration for the requested server name")]
  NoCertificate,
  /// The kernel refused the traffic keys, or this stream cannot carry an
  /// offload.
  #[error("kernel TLS offload is unavailable")]
  UnsupportedKtls,
  /// A state this driver never produces, or an internal ceiling such as an
  /// exhausted record sequence.
  #[error("TLS state machine reached an unexpected state")]
  UnexpectedState,
}

impl TlsError {
  /// Portable kind the I/O conversions publish.
  fn io_kind(&self) -> ErrorKind {
    match self {
      Self::Io(err) => err.kind(),
      Self::Rustls(_) | Self::RecordOverflow => ErrorKind::InvalidData,
      Self::InvalidDnsName => ErrorKind::InvalidInput,
      Self::UnexpectedEof => ErrorKind::UnexpectedEof,
      Self::HandshakeIncomplete => ErrorKind::NotConnected,
      Self::NoCertificate => ErrorKind::NotFound,
      Self::UnsupportedKtls => ErrorKind::Unsupported,
      Self::UnexpectedState => ErrorKind::Other,
    }
  }
}

/// Convenience alias shared by the TLS layer.
pub type Result<T> = CoreResult<T, TlsError>;

impl From<TlsError> for IoError {
  #[inline]
  fn from(err: TlsError) -> Self {
    match err {
      TlsError::Io(err) => err,
      other => IoError::new(other.io_kind()),
    }
  }
}

/// Standard-library view for callers that still speak `std::io::Error`.
impl From<TlsError> for StdIoError {
  fn from(err: TlsError) -> Self {
    match err {
      TlsError::Io(err) => err.into(),
      other => Self::new(other.io_kind().to_std(), other.to_string()),
    }
  }
}
