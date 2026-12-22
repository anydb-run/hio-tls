[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Îngilîzî](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Çînîya sade](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Peymava barkirina sertîfîkayan di navbera depoya demkî ya sertîfîkayan a dînamîk û depoya bingehîn de.

Ev crate diyar dike ku depoya demkî ji depoyê çi dixwaze û piştî ku tomarên sertîfîkayan derbasî demê bibin, çi vedigere. Ew tenê bi pirtûkxaneya standard ve girêdayî ye; adapterên bingehdaneyan, Redis, S3 an ACME dikarin vê peymavê pêk bînin bêyî ku staka TLS an jî dema xebitandina hio bixin nav projeyê.

## Cure

- `CertBundle` zincîra sertîfîkayên kodkirî û mifteya taybet bi xwe re tîne; ew dikare bi nivîsa PEM an jî bi her sertîfîkayeke DER yek-bi-yek were avakirin; `with_scope` navê hosteyê ku sertîfîka pêk tê diyar dike.
- Di `CertScope` de, `Exact` hosteyê rastîn ê daxwazê nîşan dide, `Wildcard` hemû navgiranê yek-qatî yên di bin domaina giştî ya ji daxwazê derketî de nîşan dide, û `Default` her hosteyekî nîşan dide, tevî xerîdarên ku SNI naneşandine.
- `ExpiredCert` hosteyê ku sertîfîkayeke derbasbûyî lê hatiye barkirin, dema `not_after` û kurtasiya SHA-256 ya DER-a sertîfîka dawiyan vedigere; depokar dikare bi vê şertî wan jê bibe, bêyî ku bi xeletî sertîfîkayeke nû ya ku navendek din nû nûve kiriye jê bibe.
- `CertLoader` li gorî hosteyê hilbijartî sertîfîkan bar dike û sertîfîkayên derbasbûyî jê dibe; her du rêbaz jî futureyên xwemalî yên bê sînorkirina `Send` vedigerînin, ku bi dema xebitandina her-tekstok-per-navendê re lihevhatî ne.

Encama vala wekî bersiva eşkere ya neyînî tê hesibandin û demeke kurt tê depokirin; xeletî têkçûneke demkî ne û zûtir tên dubarekirin.

## Bikaranîn

Mînaka li jêr bi `examples/file_loader.rs` re têkildar e.

```rust
//! Ji peldanekê ku bi navê hosteyê hatiye binavkirin, sertîfîkayeke yek û mifteya wê ya taybet bar bike.
//!
//! Adapter nîşan dide ku depoyê divê du gazîkirinan pêk bîne: dema depoya demkî vala be, `<host>.crt` û
//! `<host>.key` bixwîne; dema sertîfîkayên di depoya demkî de derbasî demê bibin, van her du pelan jê bibe. Futureyên li vir bêyî dema xebitandinê
//! dikarin biqedin; mînakek bi çerxeke biçûk a vekolînê wan dixebitîne.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Depoya sertîfîkayan a peldanê ku bi navê hosteyê tê kilîdkirin.
struct FileLoader {
  /// Peldana bingehîn ku pelên PEM tê de tên hilanîn.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` wekî peldana bingehîn a sertîfîkayan bi kar bîne.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Rêya pelê ya hosteyê `host` û pêveka têkildar.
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
    // Heke pel êdî tune be, ew wekî jêbirina temam tê hesibandin; xeletiyên din tên spartin depoya demkî.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Heke pel êdî tune be, ew wekî jêbirina temam tê hesibandin.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Futureyeke ku ji niha ve amade ye heta qediya bixebitîne.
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
  // Dema ku peldanê hosteyê têkildar tune be, barkirin `Ok(None)` vedigere.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Raporkirina derbasbûna demê sertîfîka û mifteya taybet a ku ji bo wê hosteyê di depoya demkî de hatiye barkirin jê dibe.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
