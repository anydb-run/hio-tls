//! Failure vocabulary of certificate preparation.

use std::io::Error as IoError;

use rustls::Error as RustlsError;
use thiserror::Error as ThisError;

/// Why a [`CertBundle`](hio_cert_trait::CertBundle) could not become a
/// usable server configuration.
#[derive(Debug, ThisError)]
pub enum CertError {
  /// rustls rejected the chain, the key, or their pairing.
  #[error(transparent)]
  Rustls(#[from] RustlsError),
  /// A PEM field could not be decoded.
  #[error("invalid PEM input: {0}")]
  Pem(#[source] IoError),
  /// The bundle carries no certificate.
  #[error("the certificate chain is empty")]
  EmptyChain,
  /// The bundle carries no private key.
  #[error("the bundle holds no private key")]
  MissingKey,
  /// The DER key is neither PKCS#1, PKCS#8 nor SEC1.
  #[error("the DER private key is not PKCS#1, PKCS#8 or SEC1")]
  InvalidKey,
  /// The leaf certificate carries no RFC 5280 `notAfter` time.
  #[error("the leaf certificate validity is not a supported RFC 5280 time")]
  InvalidValidity,
  /// No usable trust anchor is available for client certificate verification.
  #[error("TLS trust anchors are unavailable: {0}")]
  TrustStore(String),
}
