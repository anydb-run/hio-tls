[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Certificate loader contract shared by a dynamic certificate cache and the store behind it.

The crate defines what a cache asks a store for and what it reports back when a certificate expires. It depends on the standard library only, so a database, Redis, S3 or ACME adapter implements one trait without pulling the TLS stack or the hio runtime.

- [Types](#types)
- [Usage](#usage)

## Types

- `CertBundle` carries an encoded chain and private key, built from PEM text or one DER certificate per chain entry. `with_scope` declares which host names the bundle answers.
- `CertScope` is `Exact` for the requested host, `Wildcard` for every single-label child of the derived wildcard domain, and `Default` for every host, including a client that sends no SNI.
- `ExpiredCert` reports an expired certificate with the load host, its `not_after` instant and the SHA-256 digest of the leaf DER, so a store can delete conditionally without racing a renewal on another core.
- `CertLoader` loads a bundle for an optional host and removes an expired one. Both methods return native futures without a `Send` bound, matching the thread-per-core runtime.

An empty result is a negative answer and is cached briefly; an error is a transient failure and is retried sooner.

## Usage

The following example matches `examples/file_loader.rs`.

```rust
//! Loads one certificate and key pair from a directory named after the host.
//!
//! The adapter shows the two calls a store implements: read `<host>.crt` and
//! `<host>.key` on a cache miss, and delete both files when a cached
//! certificate expires. The futures complete without a runtime here, so the
//! example drives them with a minimal poll loop.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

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

/// Drives one immediately ready future to completion.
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
```
