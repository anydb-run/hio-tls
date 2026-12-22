[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ಇಂಗ್ಲಿಷ್](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ಚೀನೀ ಸರಳೀಕೃತ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ಡೈನಾಮಿಕ್ ಪ್ರಮಾಣಪತ್ರ ಕ್ಯಾಶ್ ಮತ್ತು ಅಡಿಪಾಯದ ಸಂಗ್ರಹಣೆಯ ನಡುವಿನ ಪ್ರಮಾಣಪತ್ರ ಲೋಡಿಂಗ್ ಒಪ್ಪಂದ.

ಈ crate ಕ್ಯಾಶ್ ಸಂಗ್ರಹಣೆಯಿಂದ ಏನನ್ನು ಕೇಳುತ್ತದೆ ಮತ್ತು ಪ್ರಮಾಣಪತ್ರ ದಾಖಲೆಗಳು ಅವಧಿ ಮೀರಿದ ನಂತರ ಏನನ್ನು ವಾಪಸ್ ನೀಡುತ್ತದೆ ಎಂಬುದನ್ನು ನಿರ್ಧರಿಸುತ್ತದೆ. ಇದು ಮಾನಕ ಪುಸ್ತಕಾಲಯವನ್ನು ಮಾತ್ರ ಅವಲಂಬಿಸುತ್ತದೆ; ಡೇಟಾಬೇಸ್, Redis, S3 ಅಥವಾ ACME ಅಡಾಪ್ಟರ್‌ಗಳು TLS ಸ್ಟ್ಯಾಕ್ ಅಥವಾ hio ರನ್‌ಟೈಮ್ ಅನ್ನು ಪರಿಚಯಿಸದೆಯೇ ಈ ಒಪ್ಪಂದವನ್ನು ಅನುಷ್ಠಾನಗೊಳಿಸಬಹುದು.

## ಪ್ರಕಾರಗಳು

- `CertBundle` ಎನ್ಕೋಡ್ ಮಾಡಿದ ಪ್ರಮಾಣಪತ್ರ ಸರಪಳಿ ಮತ್ತು ಖಾಸಗಿ ಕೀಲಿಯನ್ನು ಹೊಂದಿರುತ್ತದೆ; ಇದನ್ನು PEM ಪಠ್ಯದಲ್ಲಿ ಅಥವಾ ಪ್ರತಿಯೊಂದು DER ಪ್ರಮಾಣಪತ್ರವನ್ನು ಪ್ರತ್ಯೇಕವಾಗಿ ಇಟ್ಟು ರಚಿಸಬಹುದು; `with_scope` ಪ್ರಮಾಣಪತ್ರವು ಒಳಗೊಂಡಿರುವ ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರನ್ನು ಘೋಷಿಸುತ್ತದೆ.
- `CertScope` ನ `Exact` ಅನುರೋಧಿಸಿದ ನಿಖರ ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರನ್ನು ಸೂಚಿಸುತ್ತದೆ; `Wildcard` ಅನುರೋಧದಿಂದ ವ್ಯುತ್ಪಾದಿಸಲಾದ ವೈಲ್ಡ್‌ಕಾರ್ಡ್ ಡೊಮೇನ್‌ನ ಎಲ್ಲ ಏಕ-ಹಂತದ ಉಪಡೊಮೇನ್‌ಗಳನ್ನು ಸೂಚಿಸುತ್ತದೆ; `Default` ಯಾವುದೇ ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರನ್ನು ಸೂಚಿಸುತ್ತದೆ, SNI ಕಳುಹಿಸದ ಕ್ಲೈಂಟ್‌ಗಳನ್ನೂ ಒಳಗೊಂಡಂತೆ.
- `ExpiredCert` ಅವಧಿ ಮೀರಿದ ಪ್ರಮಾಣಪತ್ರದ ಲೋಡಿಂಗ್ ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರು, `not_after` ಸಮಯ ಮತ್ತು ಎಲೆ ಪ್ರಮಾಣಪತ್ರ DER ನ SHA-256 ಸಾರಾಂಶವನ್ನು ವಾಪಸ್ ನೀಡುತ್ತದೆ; ಸಂಗ್ರಹಣೆ ಇದರ ಆಧಾರದ ಮೇಲೆ ಅದನ್ನು ಅಳಿಸಬಹುದು, ಇನ್ನೊಂದು ಕೋರ್ ಇತ್ತೀಚೆಗೆ ನವೀಕರಿಸಿದ ಹೊಸ ಪ್ರಮಾಣಪತ್ರವನ್ನು ತಪ್ಪಾಗಿ ಅಳಿಸುವುದಿಲ್ಲ.
- `CertLoader` ಆಯ್ಕೆಯ ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರಿನ ಆಧಾರದ ಮೇಲೆ ಪ್ರಮಾಣಪತ್ರಗಳನ್ನು ಲೋಡ್ ಮಾಡುತ್ತದೆ ಮತ್ತು ಅವಧಿ ಮೀರಿದ ಪ್ರಮಾಣಪತ್ರಗಳನ್ನು ಅಳಿಸುತ್ತದೆ; ಎರಡೂ ವಿಧಾನಗಳು `Send` ನಿರ್ಬಂಧವಿಲ್ಲದ ನೇಟಿವ್ ಫ್ಯೂಚರ್‌ಗಳನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತವೆ, ಇದು ಪ್ರತಿ ಕೋರ್‌ನ ರನ್‌ಟೈಮ್‌ಗೆ ಹೊಂದಿಕೆಯಾಗುತ್ತದೆ.

ಖಾಲಿ ಫಲಿತಾಂಶವು ಸ್ಪಷ್ಟವಾದ ನಕಾರಾತ್ಮಕ ಉತ್ತರವಾಗಿದ್ದು, ಅದನ್ನು ಸ್ವಲ್ಪ ಸಮಯದವರೆಗೆ ಕ್ಯಾಶ್ ಮಾಡಲಾಗುತ್ತದೆ; ದೋಷವು ತಾತ್ಕಾಲಿಕ ವೈಫಲ್ಯವಾಗಿದ್ದು, ಅದನ್ನು ಮೊದಲೇ ಮರುಪ್ರಯತ್ನಿಸಲಾಗುತ್ತದೆ.

## ಬಳಕೆ

ಕೆಳಗಿನ ಉದಾಹರಣೆಯು `examples/file_loader.rs` ಗೆ ಅನುಗುಣವಾಗಿದೆ.

```rust
//! ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರಿನಿಂದ ನಾಮಕರಣ ಮಾಡಲಾದ ಡೈರೆಕ್ಟರಿಯಿಂದ ಒಂದು ಪ್ರಮಾಣಪತ್ರ ಮತ್ತು ಖಾಸಗಿ ಕೀಲಿಯನ್ನು ಲೋಡ್ ಮಾಡಿ.
//!
//! ಅಡಾಪ್ಟರ್ ಸಂಗ್ರಹಣೆ ಅನುಷ್ಠಾನಗೊಳಿಸಬೇಕಾದ ಎರಡು ಕರೆಗಳನ್ನು ತೋರಿಸುತ್ತದೆ: ಕ್ಯಾಶ್ ಮಿಸ್ ಆದಾಗ `<host>.crt` ಮತ್ತು
//! `<host>.key` ಅನ್ನು ಓದುವುದು; ಕ್ಯಾಶ್ ಮಾಡಿದ ಪ್ರಮಾಣಪತ್ರದ ಅವಧಿ ಮೀರಿದಾಗ ಈ ಎರಡು ಫೈಲ್‌ಗಳನ್ನು ಅಳಿಸುವುದು. ಇಲ್ಲಿನ ಫ್ಯೂಚರ್‌ಗಳು ರನ್‌ಟೈಮ್ ಇಲ್ಲದೆಯೇ
//! ಪೂರ್ಣಗೊಳ್ಳಬಹುದು; ಉದಾಹರಣೆಯು ಅವುಗಳನ್ನು ಚಾಲನೆ ಮಾಡಲು ಕನಿಷ್ಠ ಪೋಲಿಂಗ್ ಲೂಪ್ ಅನ್ನು ಬಳಸುತ್ತದೆ.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರನ್ನು ಕೀಲಿಯಾಗಿ ಬಳಸುವ ಡೈರೆಕ್ಟರಿ ಪ್ರಮಾಣಪತ್ರ ಸಂಗ್ರಹಣೆ.
struct FileLoader {
  /// PEM ಫೈಲ್‌ಗಳನ್ನು ಸಂಗ್ರಹಿಸುವ ಮೂಲ ಡೈರೆಕ್ಟರಿ.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` ಅನ್ನು ಪ್ರಮಾಣಪತ್ರಗಳ ಮೂಲ ಡೈರೆಕ್ಟರಿಯಾಗಿ ಬಳಸಿ.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರು `host` ಮತ್ತು ವಿಸ್ತರಣೆಗೆ ಅನುಗುಣವಾದ ಫೈಲ್ ಪಥ.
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
    // ಫೈಲ್ ಈಗಾಗಲೇ ಅಸ್ತಿತ್ವದಲ್ಲಿಲ್ಲದಿದ್ದರೆ ಅದನ್ನು ಅಳಿಸುವಿಕೆ ಪೂರ್ಣಗೊಂಡಿದೆ ಎಂದು ಪರಿಗಣಿಸಿ; ಇತರ ದೋಷಗಳನ್ನು ಕ್ಯಾಶ್‌ಗೆ ವಹಿಸಿ.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ಫೈಲ್ ಈಗಾಗಲೇ ಅಸ್ತಿತ್ವದಲ್ಲಿಲ್ಲದಿದ್ದರೆ ಅದನ್ನು ಅಳಿಸುವಿಕೆ ಪೂರ್ಣಗೊಂಡಿದೆ ಎಂದು ಪರಿಗಣಿಸಿ.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// ತಕ್ಷಣವೇ ಸಿದ್ಧವಾಗಿರುವ ಫ್ಯೂಚರ್ ಅನ್ನು ಅದು ಪೂರ್ಣಗೊಳ್ಳುವವರೆಗೆ ಚಾಲನೆ ಮಾಡಿ.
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
  // ಡೈರೆಕ್ಟರಿಯಲ್ಲಿ ಆ ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರು ಇಲ್ಲದಿದ್ದರೆ, ಲೋಡಿಂಗ್ `Ok(None)` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ಅವಧಿ ಮೀರಿದ ವಾಪಸ್‌ನ್ನು ನೀಡಿದಾಗ, ಆ ಮುಖ್ಯಯಂತ್ರದ ಹೆಸರಿಗಾಗಿ ಕ್ಯಾಶ್ ಮಾಡಿದ ಪ್ರಮಾಣಪತ್ರ ಮತ್ತು ಖಾಸಗಿ ಕೀಲಿಯನ್ನು ಅಳಿಸಲಾಗುತ್ತದೆ.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
