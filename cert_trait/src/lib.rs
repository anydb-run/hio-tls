//! Certificate loader contract for hio.
//!
//! The crate owns the data a dynamic certificate cache exchanges with a
//! backing store and nothing else: a [`CertBundle`] describes an encoded chain
//! and key, a [`CertScope`] says which host names the bundle answers, and a
//! [`CertLoader`] turns a host name into a bundle or removes an expired copy.
//!
//! It has no dependency beyond the standard library, so a database, Redis, S3
//! or ACME adapter implements [`CertLoader`] without pulling the TLS stack or
//! the hio runtime. The cache that consumes these values lives in
//! `hio_cert`.

use core::{
  fmt::Display,
  future::{Future, ready},
};
use std::{rc::Rc, time::SystemTime};

/// Host names one bundle answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertScope {
  /// The exact host name that was requested.
  Exact,
  /// Every single-label child of the wildcard domain derived from the request.
  Wildcard,
  /// Every host name, including a client that presents no SNI.
  Default,
}

/// Encoded certificate chain, leaf first.
#[derive(Clone, Debug)]
pub enum CertChain {
  /// PEM text holding the leaf and every intermediate certificate.
  Pem(Box<str>),
  /// One DER certificate per entry, leaf first.
  Der(Vec<Box<[u8]>>),
  /// Shared single-core DER certificates, leaf first.
  SharedDer(Vec<Rc<[u8]>>),
}

/// Encoded private key of the leaf certificate.
#[derive(Clone, Debug)]
pub enum PrivateKey {
  /// PEM text holding one PKCS#1, PKCS#8 or SEC1 private key.
  Pem(Box<str>),
  /// DER bytes of one PKCS#1, PKCS#8 or SEC1 private key.
  Der(Box<[u8]>),
  /// Shared single-core DER bytes of one PKCS#1, PKCS#8 or SEC1 private key.
  SharedDer(Rc<[u8]>),
}

/// One certificate chain and its private key, as a loader returns them.
#[derive(Clone, Debug)]
pub struct CertBundle {
  /// Certificate chain, leaf first.
  pub chain: CertChain,
  /// Private key matching the leaf certificate.
  pub key: PrivateKey,
  /// Host names the bundle answers; `None` keeps the requested host exact.
  pub scope: Option<CertScope>,
}

impl CertBundle {
  /// Builds a bundle from PEM text.
  pub fn pem(chain: impl Into<Box<str>>, key: impl Into<Box<str>>) -> Self {
    Self {
      chain: CertChain::Pem(chain.into()),
      key: PrivateKey::Pem(key.into()),
      scope: None,
    }
  }

  /// Builds a bundle from one DER certificate per chain entry, leaf first.
  pub fn der(chain: Vec<Box<[u8]>>, key: impl Into<Box<[u8]>>) -> Self {
    Self {
      chain: CertChain::Der(chain),
      key: PrivateKey::Der(key.into()),
      scope: None,
    }
  }

  /// Builds a bundle backed by shared single-core DER byte slices.
  #[must_use]
  pub fn shared_der(chain: Vec<Rc<[u8]>>, key: Rc<[u8]>) -> Self {
    Self {
      chain: CertChain::SharedDer(chain),
      key: PrivateKey::SharedDer(key),
      scope: None,
    }
  }

  /// Declares which host names the bundle answers.
  #[must_use]
  pub fn with_scope(mut self, scope: CertScope) -> Self {
    self.scope = Some(scope);
    self
  }
}

/// Fingerprint of an expired certificate, handed back to the loader.
///
/// The SHA-256 digest of the leaf DER lets a store delete conditionally, for
/// example `WHERE domain = ? AND cert_sha256 = ?`, so a certificate renewed by
/// another core is never removed by a stale expiry report.
#[derive(Clone, Copy, Debug)]
pub struct ExpiredCert<'a> {
  /// Host the bundle was loaded for, or `None` for a host-less bundle.
  pub host: Option<&'a str>,
  /// Expiry instant the certificate carried.
  pub not_after: SystemTime,
  /// SHA-256 digest of the leaf certificate DER.
  pub sha256: [u8; 32],
}

/// Loads and removes certificates for a single-core cache.
///
/// The methods return `impl Future` without a `Send` bound: hio runs one core
/// per thread and never moves a load between cores. An implementation may hold
/// an `Rc`-based connection pool or a database handle behind `&self`.
pub trait CertLoader {
  /// Failure a store reports when the backing service is unreachable or rejects
  /// the request.
  type Err: Display;

  /// Loads the bundle for `host`, or reports that the store holds none.
  ///
  /// `Ok(None)` is a negative answer and is cached briefly; an `Err` is a
  /// transient failure and is retried sooner. `host` is `None` when the client
  /// presented no SNI, so a store that serves a default certificate answers
  /// that request with [`CertScope::Default`].
  fn load(&self, host: Option<&str>)
  -> impl Future<Output = Result<Option<CertBundle>, Self::Err>>;

  /// Removes an expired certificate from the store.
  ///
  /// The default implementation does nothing, which suits a read-only store.
  fn remove(&self, _cert: &ExpiredCert<'_>) -> impl Future<Output = Result<(), Self::Err>> {
    ready(Ok(()))
  }
}
