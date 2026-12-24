//! Turns one loaded bundle into reusable TCP and QUIC server configurations.

use std::{sync::Arc, time::SystemTime};

use graviola_quic::hashing::{Hash, Sha256};
use hio_cert_trait::{CertBundle, CertChain, PrivateKey};
use rustls::{
  ConfigBuilder, ServerConfig, WantsVerifier,
  crypto::CryptoProvider,
  pki_types::{CertificateDer, PrivateKeyDer},
  sign::{CertifiedKey, SingleCertAndKey},
};
use rustls_graviola_quic::default_provider;

use crate::{
  CertStoreCfg, SharedCfg, SharedQuicServerConfig, der::parse_not_after, error::CertError,
};

/// Certificate material shared by both cached server configurations.
pub struct Prepared {
  /// Configuration for a TCP TLS listener.
  pub tcp: SharedCfg<ServerConfig>,
  /// Configuration for a QUIC TLS endpoint.
  pub quic: SharedQuicServerConfig,
  /// Leaf certificate expiry.
  pub not_after: SystemTime,
  /// SHA-256 digest of the leaf certificate DER.
  pub sha256: [u8; 32],
}

/// Builds the shared configurations one bundle describes.
///
/// The private key is loaded and matched against the leaf certificate through
/// the graviola provider, the leaf expiry is parsed from DER without an X.509
/// dependency, and both configurations share the parsed
/// [`CertifiedKey`].
///
/// # Errors
///
/// Returns [`CertError`] when the chain or key cannot be decoded or paired, or
/// when rustls rejects the configuration.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
pub fn prepare(bundle: CertBundle, cfg: &CertStoreCfg) -> Result<Prepared, CertError> {
  let CertBundle { chain, key, .. } = bundle;
  let chain = chain_der(chain)?;
  let key = key_der(key)?;
  let certified = CertifiedKey::from_der(chain, key, &default_provider())?;
  let leaf = certified.cert.first().ok_or(CertError::EmptyChain)?;
  let not_after = parse_not_after(leaf.as_ref()).ok_or(CertError::InvalidValidity)?;
  let mut sha256 = [0_u8; 32];
  sha256.copy_from_slice(Sha256::hash(leaf.as_ref()).as_ref());
  let certified = Arc::new(certified);
  let provider = Arc::new(default_provider());
  let tcp = build_cfg_with(&certified, &provider, cfg.alpn_tcp.clone())?;
  let quic = build_cfg_with(&certified, &provider, cfg.alpn_quic.clone())?;
  Ok(Prepared {
    tcp,
    quic,
    not_after,
    sha256,
  })
}

/// Decodes the certificate chain into DER entries, leaf first.
///
/// # Errors
///
/// Returns [`CertError::Pem`] for invalid PEM data or [`CertError::EmptyChain`]
/// when no certificate is present.
pub fn chain_der(chain: CertChain) -> Result<Vec<CertificateDer<'static>>, CertError> {
  let der_li = match chain {
    CertChain::Pem(pem) => {
      let mut reader = pem.as_bytes();
      rustls_pemfile::certs(&mut reader)
        .collect::<Result<Vec<_>, _>>()
        .map_err(CertError::Pem)?
    }
    CertChain::Der(der_li) => der_li
      .into_iter()
      .map(|der| CertificateDer::from(der.into_vec()))
      .collect(),
    CertChain::SharedDer(der_li) => der_li
      .into_iter()
      .map(|der| CertificateDer::from(der.to_vec()))
      .collect(),
  };
  if der_li.is_empty() {
    return Err(CertError::EmptyChain);
  }
  Ok(der_li)
}

/// Decodes the private key into a rustls key handle.
///
/// # Errors
///
/// Returns [`CertError::Pem`], [`CertError::MissingKey`], or
/// [`CertError::InvalidKey`].
pub fn key_der(key: PrivateKey) -> Result<PrivateKeyDer<'static>, CertError> {
  match key {
    PrivateKey::Pem(pem) => {
      let mut reader = pem.as_bytes();
      rustls_pemfile::private_key(&mut reader)
        .map_err(CertError::Pem)?
        .ok_or(CertError::MissingKey)
    }
    PrivateKey::Der(der) => {
      PrivateKeyDer::try_from(der.into_vec()).map_err(|_| CertError::InvalidKey)
    }
    PrivateKey::SharedDer(der) => {
      PrivateKeyDer::try_from(der.to_vec()).map_err(|_| CertError::InvalidKey)
    }
  }
}

/// Starts a server configuration builder using an explicit shared provider.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn server_cfg_builder_with(
  provider: Arc<CryptoProvider>,
) -> Result<ConfigBuilder<ServerConfig, WantsVerifier>, CertError> {
  Ok(ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions()?)
}

/// Starts a server configuration builder on the workspace TLS provider.
///
/// # Errors
///
/// Returns [`CertError::Rustls`] when the provider cannot serve the safe
/// default protocol versions.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
pub fn server_config_builder() -> Result<ConfigBuilder<ServerConfig, WantsVerifier>, CertError> {
  server_cfg_builder_with(Arc::new(default_provider()))
}

/// Builds a server configuration from one certificate bundle and ALPN list.
///
/// # Errors
///
/// Returns [`CertError`] when the bundle material or configuration is invalid.
pub fn build_server_config(
  bundle: CertBundle,
  alpn: Vec<Vec<u8>>,
) -> Result<ServerConfig, CertError> {
  let chain = chain_der(bundle.chain)?;
  let key = key_der(bundle.key)?;
  let mut cfg = server_config_builder()?
    .with_no_client_auth()
    .with_single_cert(chain, key)?;
  cfg.alpn_protocols = alpn;
  Ok(cfg)
}

/// Builds a shared kTLS-ready server configuration with traffic-secret
/// extraction enabled and TLS 1.3 session tickets disabled.
///
/// # Errors
///
/// Returns [`CertError`] when the bundle material or configuration is invalid.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
pub fn build_ktls_server_cfg(
  bundle: CertBundle,
  alpn: Vec<Vec<u8>>,
) -> Result<SharedCfg<ServerConfig>, CertError> {
  let mut cfg = build_server_config(bundle, alpn)?;
  // kTLS needs the traffic secrets, and a TLS 1.3 ticket is a post-handshake
  // record the kernel cannot hand back to userspace once it owns the socket.
  cfg.enable_secret_extraction = true;
  cfg.send_tls13_tickets = 0;
  Ok(Arc::new(cfg))
}

/// Builds one server configuration around the shared certified key using an
/// explicit shared crypto provider.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn build_cfg_with(
  certified: &Arc<CertifiedKey>,
  provider: &Arc<CryptoProvider>,
  alpn: Vec<Vec<u8>>,
) -> Result<SharedCfg<ServerConfig>, CertError> {
  let mut cfg = server_cfg_builder_with(Arc::clone(provider))?
    .with_no_client_auth()
    .with_cert_resolver(Arc::new(SingleCertAndKey::from(Arc::clone(certified))));
  cfg.alpn_protocols = alpn;
  Ok(Arc::new(cfg))
}

/// Builds one server configuration around the shared certified key.
///
/// # Errors
///
/// Returns [`CertError::Rustls`] when rustls rejects the configuration.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
pub fn build_cfg(
  certified: &Arc<CertifiedKey>,
  alpn: Vec<Vec<u8>>,
) -> Result<SharedCfg<ServerConfig>, CertError> {
  build_cfg_with(certified, &Arc::new(default_provider()), alpn)
}
