//! Loads one certificate and key pair from a directory named after the host.
//!
//! The adapter shows the two calls a store implements: read `<host>.crt` and
//! `<host>.key` on a cache miss, and delete both files when a cached
//! certificate expires. The futures complete without a runtime here, so the
//! example drives them with a minimal poll loop.

use core::future::{Future, ready};
use std::{fs, io, path::PathBuf, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};
use hio_test_support::block_on;

/// Directory-backed certificate store keyed by host name.
struct FileLoader {
  /// Root directory holding the PEM files.
  dir: PathBuf,
}

impl FileLoader {
  /// Opens `dir` as the certificate root.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Path of `host` with the given extension.
  fn path_of(&self, host: &str, ext: &str) -> PathBuf {
    self.dir.join(format!("{host}.{ext}"))
  }
}

impl CertLoader for FileLoader {
  type Err = io::Error;

  fn load(
    &self,
    host: Option<&str>,
  ) -> impl Future<Output = Result<Option<CertBundle>, io::Error>> {
    let Some(host) = host else {
      return ready(Ok(None));
    };
    let chain = fs::read_to_string(self.path_of(host, "crt"));
    let key = fs::read_to_string(self.path_of(host, "key"));
    ready(match (chain, key) {
      (Ok(chain), Ok(key)) => Ok(Some(CertBundle::pem(chain, key))),
      (Err(err), _) | (_, Err(err)) if err.kind() == io::ErrorKind::NotFound => Ok(None),
      (Err(err), _) | (_, Err(err)) => Err(err),
    })
  }

  fn remove(&self, cert: &ExpiredCert<'_>) -> impl Future<Output = Result<(), io::Error>> {
    let Some(host) = cert.host else {
      return ready(Ok(()));
    };
    // A missing file is already removed; any other failure reaches the cache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Treats a missing file as already removed.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

fn main() -> io::Result<()> {
  let loader = FileLoader::new("certs");
  // A cache miss reports `Ok(None)` for a host the directory does not hold.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // An expiry report deletes the pair the cache loaded for that host.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
