[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ਅੰਗਰੇਜ਼ੀ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ਸਰਲ ਚੀਨੀ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ਡਾਇਨਾਮਿਕ ਸਰਟੀਫਿਕੇਟ ਕੈਸ਼ ਅਤੇ ਮੁੱਲਧਰੀ ਸਟੋਰੇਜ਼ ਵਿਚਕਾਰ ਸਰਟੀਫਿਕੇਟ ਲੋਡ ਕਰਨ ਦਾ ਕਰਾਰ।

ਇਹ crate ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ ਕਿ ਕੈਸ਼ ਸਟੋਰੇਜ਼ ਤੋਂ ਕੀ ਮੰਗਦਾ ਹੈ ਅਤੇ ਸਰਟੀਫਿਕੇਟ ਰਿਕਾਰਡ ਦੀ ਮਿਆਦ ਖ਼ਤਮ ਹੋਣ ਤੋਂ ਬਾਅਦ ਕੀ ਵਾਪਸ ਮਿਲਦਾ ਹੈ। ਇਹ ਕੇਵਲ ਸਟੈਂਡਰਡ ਲਾਇਬ੍ਰੇਰੀ ਉੱਤੇ ਨਿਰਭਰ ਕਰਦਾ ਹੈ; ਡੇਟਾਬੇਸ, Redis, S3 ਜਾਂ ACME ਐਡਾਪਟਰਾਂ ਨੂੰ ਇਸ ਕਰਾਰ ਨੂੰ ਲਾਗੂ ਕਰਨ ਲਈ TLS ਸਟੈਕ ਜਾਂ hio ਰਨਟਾਈਮ ਸ਼ਾਮਲ ਕਰਨ ਦੀ ਲੋੜ ਨਹੀਂ ਹੁੰਦੀ।

## ਕਿਸਮਾਂ

- `CertBundle` ਕੋਡ ਕੀਤੀ ਸਰਟੀਫਿਕੇਟ ਚੇਨ ਅਤੇ ਨਿੱਜੀ ਕੁੰਜੀ ਲੈਂਦੀ ਹੈ; ਇਸਨੂੰ PEM ਟੈਕਸਟ ਜਾਂ ਹਰ ਆਈਟਮ ਲਈ ਇੱਕ DER ਸਰਟੀਫਿਕੇਟ ਰੂਪ ਵਿੱਚ ਬਣਾਇਆ ਜਾ ਸਕਦਾ ਹੈ; `with_scope` ਉਹ ਮੇਜ਼ਬਾਨ ਨਾਮ ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ ਜਿਸਨੂੰ ਸਰਟੀਫਿਕੇਟ ਕਵਰ ਕਰਦਾ ਹੈ।
- `CertScope` ਦਾ `Exact` ਅਨੁਰੋਧ ਦੇ ਸਟੀਕ ਮੇਜ਼ਬਾਨ ਨੂੰ ਦਰਸਾਉਂਦਾ ਹੈ, `Wildcard` ਅਨੁਰੋਧ ਤੋਂ ਨਿਕਾਲੇ ਗਏ ਵਾਈਲਡਕਾਰਡ ਡੋਮੇਨ ਅਧੀਨ ਸਾਰੇ ਇੱਕ-ਪੱਧਰੀ ਉਪ-ਡੋਮੇਨਾਂ ਨੂੰ ਦਰਸਾਉਂਦਾ ਹੈ, ਅਤੇ `Default` ਕਿਸੇ ਵੀ ਮੇਜ਼ਬਾਨ ਨੂੰ ਦਰਸਾਉਂਦਾ ਹੈ, ਜਿਸ ਵਿੱਚ SNI ਨਾ ਭੇਜਣ ਵਾਲੇ ਕਲਾਇੰਟ ਵੀ ਸ਼ਾਮਲ ਹਨ।
- `ExpiredCert` ਮਿਆਦ ਖ਼ਤਮ ਹੋਏ ਸਰਟੀਫਿਕੇਟ ਦੇ ਲੋਡ ਕੀਤੇ ਮੇਜ਼ਬਾਨ, `not_after` ਸਮੇਂ ਅਤੇ ਪੱਤ-ਸਰਟੀਫਿਕੇਟ DER ਦੇ SHA-256 ਹੈਸ਼ ਦੀ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ; ਸਟੋਰੇਜ਼ ਇਨ੍ਹਾਂ ਸ਼ਰਤਾਂ ਦੇ ਆਧਾਰ ਉੱਤੇ ਫ਼ਾਈਲ ਹਟਾ ਸਕਦੀ ਹੈ, ਬਿਨਾਂ ਕਿਸੇ ਹੋਰ ਕੋਰ ਵੱਲੋਂ ਹੁਣੇ ਹੀ ਨਵੀਨੀਕਰਨ ਕੀਤੇ ਨਵੇਂ ਸਰਟੀਫਿਕੇਟ ਨੂੰ ਗ਼ਲਤੀ ਨਾਲ ਹਟਾਏ।
- `CertLoader` ਵਿਕਲਪਿਕ ਮੇਜ਼ਬਾਨ ਅਨੁਸਾਰ ਸਰਟੀਫਿਕੇਟ ਲੋਡ ਕਰਦਾ ਹੈ ਅਤੇ ਮਿਆਦ ਖ਼ਤਮ ਹੋਏ ਸਰਟੀਫਿਕੇਟ ਹਟਾਉਂਦਾ ਹੈ; ਦੋਵੇਂ ਮੈਥਡ `Send` ਪਾਬੰਦੀ ਤੋਂ ਰਹਿਤ ਮੂਲ future ਵਾਪਸ ਕਰਦੇ ਹਨ, ਜੋ ਥ੍ਰੈੱਡ-ਪ੍ਰਤੀ-ਕੋਰ ਰਨਟਾਈਮ ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ।

ਖਾਲੀ ਨਤੀਜਾ ਇੱਕ ਸਪਸ਼ਟ ਨਕਾਰਾਤਮਕ ਜਵਾਬ ਹੁੰਦਾ ਹੈ ਅਤੇ ਕੁਝ ਸਮੇਂ ਲਈ ਕੈਸ਼ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਤਰੁੱਟੀ ਨੂੰ ਅਸਥਾਈ ਅਸਫਲਤਾ ਮੰਨਿਆ ਜਾਂਦਾ ਹੈ ਅਤੇ ਇਸਨੂੰ ਹੋਰ ਜਲਦੀ ਮੁੜ-ਕੋਸ਼ਿਸ਼ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।

## ਵਰਤੋਂ

ਹੇਠਲਾ ਉਦਾਹਰਨ `examples/file_loader.rs` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ।

```rust
//! ਮੇਜ਼ਬਾਨ ਨਾਮ ਨਾਲ ਨਾਮਿਤ ਡਾਇਰੈਕਟਰੀ ਤੋਂ ਇੱਕ ਸਰਟੀਫਿਕੇਟ ਅਤੇ ਨਿੱਜੀ ਕੁੰਜੀ ਲੋਡ ਕਰੋ।
//!
//! ਐਡਾਪਟਰ ਉਹ ਦੋ ਕਾਲ ਦਰਸਾਉਂਦਾ ਹੈ ਜਿਨ੍ਹਾਂ ਨੂੰ ਸਟੋਰੇਜ਼ ਨੂੰ ਲਾਗੂ ਕਰਨ ਦੀ ਲੋੜ ਹੈ: ਕੈਸ਼ ਮਿਸ ਹੋਣ ਤੇ `<host>.crt` ਅਤੇ
//! `<host>.key` ਪੜ੍ਹੋ; ਕੈਸ਼ ਕੀਤੇ ਸਰਟੀਫਿਕੇਟ ਦੀ ਮਿਆਦ ਖ਼ਤਮ ਹੋਣ ਤੇ ਇਨ੍ਹਾਂ ਦੋਵਾਂ ਫ਼ਾਈਲਾਂ ਨੂੰ ਹਟਾਓ। ਇੱਥੇ future ਨੂੰ ਪੂਰਾ ਹੋਣ ਲਈ ਰਨਟਾਈਮ ਦੀ ਲੋੜ ਨਹੀਂ
//! ਹੁੰਦੀ, ਇਸ ਲਈ ਉਦਾਹਰਨ ਇਨ੍ਹਾਂ ਨੂੰ ਚਲਾਉਣ ਲਈ ਇੱਕ ਨਿਊਨਤਮ ਪੋਲਿੰਗ ਲੂਪ ਦੀ ਵਰਤੋਂ ਕਰਦੀ ਹੈ।

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ਮੇਜ਼ਬਾਨ ਨਾਮ ਨੂੰ ਕੁੰਜੀ ਵਜੋਂ ਵਰਤਣ ਵਾਲੀ ਡਾਇਰੈਕਟਰੀ-ਆਧਾਰਿਤ ਸਰਟੀਫਿਕੇਟ ਸਟੋਰੇਜ਼।
struct FileLoader {
  /// PEM ਫ਼ਾਈਲਾਂ ਨੂੰ ਸੰਭਾਲਣ ਵਾਲੀ ਰੂਟ ਡਾਇਰੈਕਟਰੀ।
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` ਨੂੰ ਸਰਟੀਫਿਕੇਟਾਂ ਦੀ ਰੂਟ ਡਾਇਰੈਕਟਰੀ ਵਜੋਂ ਵਰਤੋ।
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ਮੇਜ਼ਬਾਨ `host` ਅਤੇ ਐਕਸਟੈਂਸ਼ਨ ਨਾਲ ਸੰਬੰਧਿਤ ਫ਼ਾਈਲ ਪਾਥ।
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
    // ਫ਼ਾਈਲ ਦਾ ਮੌਜੂਦ ਨਾ ਹੋਣਾ ਹਟਾਈ ਜਾਣ ਦੇ ਪੂਰਾ ਹੋਣ ਵਜੋਂ ਮੰਨਿਆ ਜਾਂਦਾ ਹੈ; ਹੋਰ ਤਰੁੱਟੀਆਂ ਕੈਸ਼ ਨੂੰ ਸੰਭਾਲਣ ਲਈ ਛੱਡ ਦਿੱਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ।
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ਫ਼ਾਈਲ ਦਾ ਮੌਜੂਦ ਨਾ ਹੋਣਾ ਹਟਾਈ ਜਾਣ ਦੇ ਪੂਰਾ ਹੋਣ ਵਜੋਂ ਮੰਨਿਆ ਜਾਂਦਾ ਹੈ।
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// ਇੱਕ ਤੁਰੰਤ ਤਿਆਰ future ਨੂੰ ਪੂਰਾ ਹੋਣ ਤੱਕ ਚਲਾਓ।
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
  // ਡਾਇਰੈਕਟਰੀ ਵਿੱਚ ਉਹ ਮੇਜ਼ਬਾਨ ਨਾ ਹੋਣ ਤੇ ਲੋਡ `Ok(None)` ਵਾਪਸ ਕਰਦਾ ਹੈ।
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ਮਿਆਦ ਖ਼ਤਮ ਹੋਣ ਦੀ ਰਿਪੋਰਟ ਉਸ ਮੇਜ਼ਬਾਨ ਲਈ ਕੈਸ਼ ਕੀਤੇ ਸਰਟੀਫਿਕੇਟ ਅਤੇ ਨਿੱਜੀ ਕੁੰਜੀ ਨੂੰ ਹਟਾ ਦੇਵੇਗੀ।
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
