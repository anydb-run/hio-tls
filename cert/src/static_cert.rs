//! Loader adapter for one fixed certificate.

use core::{
  convert::Infallible,
  future::{Future, ready},
};

use hio_cert_trait::{CertBundle, CertLoader};

/// Serves the same bundle for every host.
///
/// The simplest way to put one certificate behind [`CertStore`](crate::CertStore)
/// without a backing service. A bundle declared with
/// [`CertScope::Default`](hio_cert_trait::CertScope::Default) is cached
/// once and answers every request, including a client without SNI.
pub struct StaticCert {
  /// Bundle served for every load.
  bundle: CertBundle,
}

impl StaticCert {
  /// Wraps `bundle` as the only certificate of the store.
  #[inline]
  pub fn new(bundle: CertBundle) -> Self {
    Self { bundle }
  }
}

impl CertLoader for StaticCert {
  type Err = Infallible;

  fn load(
    &self,
    _host: Option<&str>,
  ) -> impl Future<Output = Result<Option<CertBundle>, Infallible>> {
    ready(Ok(Some(self.bundle.clone())))
  }
}
