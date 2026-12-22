[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Simplified Chinese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

The contract for certificate loading between the dynamic certificate cache and the underlying storage.

This crate defines what the cache requests from storage and what is reported back after a certificate record expires. It depends only on the standard library; database, Redis, S3, or ACME adapters can implement this contract without pulling in a TLS stack or the hio runtime.

## Types

- `CertBundle` carries the encoded certificate chain and private key; it can be constructed from PEM text or one DER certificate per item. `with_scope` declares the hostnames covered by the certificate.
- For `CertScope`, `Exact` denotes the exact hostname in the request, `Wildcard` denotes all single-level subdomains under the wildcard domain derived from the request, and `Default` denotes any hostname, including clients that do not send SNI.
- `ExpiredCert` reports the hostname that loaded the expired certificate, its `not_after` timestamp, and the SHA-256 digest of the leaf certificate DER, so that storage can delete conditionally without clobbering a newly renewed certificate on another core.
- `CertLoader` loads a certificate for an optional hostname and removes expired certificates. Both methods return native futures without a `Send` bound, consistent with a thread-per-core runtime.

An empty result is an explicit negative answer and will be cached briefly; an error is a transient failure and will be retried sooner.

## Usage

The example below corresponds to `examples/file_loader.rs`.

```rust
//! Load a certificate and key from a directory named after the hostname.
//!
//! The adapter shows the two calls storage must implement: read `<host>.crt` and
//! `<host>.key` on a cache miss, and delete these two files when the cached certificate expires. The futures here can complete
//! without a runtime; the example drives them with a minimal polling loop.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// A directory-based certificate store keyed by hostname.
struct FileLoader {
  /// Root directory holding the PEM files.
  dir: PathBuf,
}

impl FileLoader {
  /// Use `dir` as the certificate root directory.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// The file path for hostname `host` with the given extension.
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
    // If the file no longer exists, treat the deletion as complete; other errors are left to the cache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// If the file no longer exists, treat the deletion as complete.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Drive a future that is immediately ready to completion.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

fn main() -> io::Result<()> {
  let loader = FileLoader::new("certs");
  // If the directory has no entry for this hostname, loading returns `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // An expiry report removes the certificate and key the cache loaded for this hostname.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
