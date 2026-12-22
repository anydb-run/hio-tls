//! Client TLS connector construction, system root-store loading and
//! certificate verifiers.

use core::fmt::{Debug, Formatter, Result as FmtResult};
use std::{env, fs, io, path::Path, rc::Rc, sync::Arc};

use hio_buf::BufPool;
use hio_tls::TlsConnector;
use rustls::{
  ClientConfig, ConfigBuilder, DigitallySignedStruct, Error as RustlsError, RootCertStore,
  SignatureScheme, WantsVerifier,
  client::{
    danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    verify_server_cert_signed_by_trust_anchor,
  },
  crypto::{
    CryptoProvider, WebPkiSupportedAlgorithms, verify_tls12_signature, verify_tls13_signature,
  },
  pki_types::{CertificateDer, ServerName, UnixTime},
  server::ParsedCertificate,
};
use rustls_graviola_quic::default_provider;
use webpki_roots::TLS_SERVER_ROOTS;

use crate::error::CertError;

/// Default TLS certificate bundles probed by the verifying modes when neither
/// `SSL_CERT_FILE` nor `SSL_CERT_DIR` is set.
pub const DEFAULT_CA_FILE_LI: &[&str] = &[
  "/etc/ssl/certs/ca-certificates.crt",
  "/etc/pki/tls/certs/ca-bundle.crt",
  "/etc/ssl/cert.pem",
  "/etc/ssl/ca-bundle.pem",
];

/// Certificate verification policy of one outbound TLS connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientVerifyMode {
  /// Encrypt without verifying the server certificate.
  NoVerify,
  /// Verify the certificate chain against trusted roots, ignoring the host name.
  VerifyCa,
  /// Verify both the certificate chain and the host name.
  VerifyFull,
}

/// Wraps a crypto provider in the shared handle required by rustls.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared CryptoProvider"
)]
#[inline]
fn share_provider(provider: CryptoProvider) -> Arc<CryptoProvider> {
  Arc::new(provider)
}

/// Wraps a custom verifier in the shared trait object required by rustls.
#[expect(
  clippy::disallowed_types,
  reason = "rustls stores custom verifiers behind Arc"
)]
#[inline]
fn share_verifier<V: ServerCertVerifier + 'static>(verifier: V) -> Arc<dyn ServerCertVerifier> {
  Arc::new(verifier)
}

/// Starts a client configuration builder on the workspace TLS provider.
///
/// # Errors
///
/// Returns [`CertError::Rustls`] when the provider cannot serve the safe
/// default protocol versions.
pub fn client_config_builder() -> Result<ConfigBuilder<ClientConfig, WantsVerifier>, CertError> {
  client_config_builder_with(default_provider())
}

/// Builds a client configuration builder from an explicit crypto provider.
///
/// # Errors
///
/// Returns [`CertError::Rustls`] when the provider cannot serve the safe
/// default protocol versions.
pub fn client_config_builder_with(
  provider: CryptoProvider,
) -> Result<ConfigBuilder<ClientConfig, WantsVerifier>, CertError> {
  Ok(
    ClientConfig::builder_with_provider(share_provider(provider))
      .with_safe_default_protocol_versions()?,
  )
}

/// Builds a [`RootCertStore`] preloaded with Mozilla's WebPKI server roots.
#[must_use]
pub fn webpki_root_store() -> RootCertStore {
  let mut store = RootCertStore::empty();
  store.extend(TLS_SERVER_ROOTS.iter().cloned());
  store
}

/// Uses `SSL_CERT_FILE` if set, otherwise `SSL_CERT_DIR`. Only when both are
/// unset does the loader probe the bundle paths in [`DEFAULT_CA_FILE_LI`].
///
/// `SSL_CERT_DIR` uses the platform's path list separator (`:` on Unix, `;` on
/// Windows). Each directory contributes its usable PEM certificates.
///
/// # Errors
///
/// Returns [`CertError::TrustStore`] when the configured file/directory or OS
/// bundles yield no usable trust anchor.
pub fn load_system_root_store() -> Result<RootCertStore, CertError> {
  if let Some(path) = env::var_os("SSL_CERT_FILE") {
    return load_pem_root_store(Path::new(&path));
  }
  if let Some(dir_li) = env::var_os("SSL_CERT_DIR") {
    let mut cert_li = Vec::new();
    for dir in env::split_paths(&dir_li) {
      collect_pem_dir(&dir, &mut cert_li);
    }
    return add_parsable(cert_li, || {
      format!("SSL_CERT_DIR `{}`", dir_li.to_string_lossy())
    });
  }
  for path in DEFAULT_CA_FILE_LI {
    if let Ok(store) = load_pem_root_store(Path::new(path)) {
      return Ok(store);
    }
  }
  Err(CertError::TrustStore(format!(
    "no CA bundle found in {DEFAULT_CA_FILE_LI:?}"
  )))
}

/// Loads trust anchors from a single PEM bundle file.
///
/// # Errors
///
/// Returns [`CertError::TrustStore`] when the file cannot be read or contains
/// no parseable certificate.
pub fn load_pem_root_store(path: &Path) -> Result<RootCertStore, CertError> {
  let file = fs::File::open(path)
    .map_err(|error| CertError::TrustStore(format!("{}: {error}", path.display())))?;
  let mut reader = io::BufReader::new(file);
  let cert_li = rustls_pemfile::certs(&mut reader)
    .collect::<Result<Vec<_>, _>>()
    .map_err(|error| CertError::TrustStore(format!("{}: {error}", path.display())))?;
  add_parsable(cert_li, || path.display().to_string())
}

/// Appends every certificate of one directory entry to `cert_li`.
///
/// Only regular files are read; unreadable entries and non-certificate files
/// are skipped so one stray file cannot invalidate a whole bundle.
fn collect_pem_dir(dir: &Path, cert_li: &mut Vec<CertificateDer<'static>>) {
  let Ok(entry_li) = fs::read_dir(dir) else {
    return;
  };
  for entry in entry_li.flatten() {
    let path = entry.path();
    if !path.is_file() {
      continue;
    }
    let Ok(file) = fs::File::open(&path) else {
      continue;
    };
    let mut reader = io::BufReader::new(file);
    let base = cert_li.len();
    for item in rustls_pemfile::certs(&mut reader) {
      match item {
        Ok(cert) => cert_li.push(cert),
        Err(_) => {
          cert_li.truncate(base);
          break;
        }
      }
    }
  }
}

/// Adds every parseable certificate and fails when none was usable.
fn add_parsable(
  cert_li: Vec<CertificateDer<'static>>,
  label: impl FnOnce() -> String,
) -> Result<RootCertStore, CertError> {
  let mut store = RootCertStore::empty();
  let (valid_cnt, _ignored) = store.add_parsable_certificates(cert_li);
  if valid_cnt == 0 {
    return Err(CertError::TrustStore(format!(
      "{} contains no usable certificate",
      label()
    )));
  }
  Ok(store)
}

/// Certificate verifier that accepts any server certificate while still checking
/// TLS handshake signatures.
pub struct NoVerify {
  /// Signature algorithms accepted by the crypto provider.
  alg: WebPkiSupportedAlgorithms,
}

impl NoVerify {
  /// Builds a non-verifying verifier backed by `alg`.
  #[must_use]
  pub const fn new(alg: WebPkiSupportedAlgorithms) -> Self {
    Self { alg }
  }
}

impl Debug for NoVerify {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("NoVerify").finish_non_exhaustive()
  }
}

impl ServerCertVerifier for NoVerify {
  fn verify_server_cert(
    &self,
    _end_entity: &CertificateDer<'_>,
    _intermediate_li: &[CertificateDer<'_>],
    _server_name: &ServerName<'_>,
    _ocsp_response: &[u8],
    _now: UnixTime,
  ) -> Result<ServerCertVerified, RustlsError> {
    Ok(ServerCertVerified::assertion())
  }

  fn verify_tls12_signature(
    &self,
    message: &[u8],
    cert: &CertificateDer<'_>,
    dss: &DigitallySignedStruct,
  ) -> Result<HandshakeSignatureValid, RustlsError> {
    verify_tls12_signature(message, cert, dss, &self.alg)
  }

  fn verify_tls13_signature(
    &self,
    message: &[u8],
    cert: &CertificateDer<'_>,
    dss: &DigitallySignedStruct,
  ) -> Result<HandshakeSignatureValid, RustlsError> {
    verify_tls13_signature(message, cert, dss, &self.alg)
  }

  fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
    self.alg.supported_schemes()
  }
}

/// Chain-only verifier used by [`ClientVerifyMode::VerifyCa`].
pub struct VerifyChain {
  /// Trust anchors loaded from the configured bundle.
  root: RootCertStore,
  /// Signature algorithms accepted by the crypto provider.
  alg: WebPkiSupportedAlgorithms,
}

impl VerifyChain {
  /// Builds a chain-only verifier trusting `root` with signature suite `alg`.
  #[must_use]
  pub const fn new(root: RootCertStore, alg: WebPkiSupportedAlgorithms) -> Self {
    Self { root, alg }
  }
}

impl Debug for VerifyChain {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("VerifyChain").finish_non_exhaustive()
  }
}

impl ServerCertVerifier for VerifyChain {
  fn verify_server_cert(
    &self,
    end_entity: &CertificateDer<'_>,
    intermediate_li: &[CertificateDer<'_>],
    _server_name: &ServerName<'_>,
    _ocsp_response: &[u8],
    now: UnixTime,
  ) -> Result<ServerCertVerified, RustlsError> {
    let cert = ParsedCertificate::try_from(end_entity)?;
    verify_server_cert_signed_by_trust_anchor(
      &cert,
      &self.root,
      intermediate_li,
      now,
      self.alg.all,
    )?;
    Ok(ServerCertVerified::assertion())
  }

  fn verify_tls12_signature(
    &self,
    message: &[u8],
    cert: &CertificateDer<'_>,
    dss: &DigitallySignedStruct,
  ) -> Result<HandshakeSignatureValid, RustlsError> {
    verify_tls12_signature(message, cert, dss, &self.alg)
  }

  fn verify_tls13_signature(
    &self,
    message: &[u8],
    cert: &CertificateDer<'_>,
    dss: &DigitallySignedStruct,
  ) -> Result<HandshakeSignatureValid, RustlsError> {
    verify_tls13_signature(message, cert, dss, &self.alg)
  }

  fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
    self.alg.supported_schemes()
  }
}

/// Builds a rustls client configuration for `mode`.
///
/// # Errors
///
/// Returns [`CertError::TrustStore`] when a verifying mode finds no usable trust
/// anchor, or [`CertError::Rustls`] when rustls rejects the configuration.
pub fn client_config(mode: ClientVerifyMode) -> Result<ClientConfig, CertError> {
  let provider = default_provider();
  let alg = provider.signature_verification_algorithms;
  let builder = client_config_builder_with(provider)?;
  let config = match mode {
    ClientVerifyMode::VerifyFull => builder
      .with_root_certificates(load_system_root_store()?)
      .with_no_client_auth(),
    ClientVerifyMode::VerifyCa => {
      let verifier = VerifyChain::new(load_system_root_store()?, alg);
      builder
        .dangerous()
        .with_custom_certificate_verifier(share_verifier(verifier))
        .with_no_client_auth()
    }
    ClientVerifyMode::NoVerify => builder
      .dangerous()
      .with_custom_certificate_verifier(share_verifier(NoVerify::new(alg)))
      .with_no_client_auth(),
  };
  Ok(config)
}

/// Builds a [`TlsConnector`] for `mode` backed by `pool`.
///
/// # Errors
///
/// Returns [`CertError::TrustStore`] when a verifying mode finds no usable trust
/// anchor, or [`CertError::Rustls`] when rustls rejects the configuration.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
pub fn tls_connector(mode: ClientVerifyMode, pool: Rc<BufPool>) -> Result<TlsConnector, CertError> {
  Ok(TlsConnector::new(Arc::new(client_config(mode)?), pool))
}
