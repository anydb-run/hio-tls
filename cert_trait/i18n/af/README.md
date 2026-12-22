[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engels](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Simplifiseerde Chinees](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Die kontrak vir sertifikaatlaai tussen die dinamiese sertifikaatkas en die onderliggende berging.

Hierdie crate definieer wat die kas by die berging aanvra en wat teruggerapporteer word nadat 'n sertifikaatrekord verval het. Dit maak slegs staat op die standaardbiblioteek; databasis-, Redis-, S3- of ACME-aanpassers kan hierdie kontrak implementeer sonder om 'n TLS-stapel of die hio-uitvoeringstydperk in te sluit.

## Tipes

- `CertBundle` dra 'n gekodeerde sertifikaatketting en 'n private sleutel; dit kan met PEM-teks of een DER-sertifikaat per item geskep word. `with_scope` verklaar die hooffnaam wat deur die sertifikaat gedek word.
- `Exact` in `CertScope` dui die presiese aangevraagde hooffnaam aan, `Wildcard` dui alle enkelvlak-subdomeine onder die wildkarddomein aan wat uit die aanvraag afgelei word, en `Default` dui enige hooffnaam aan, insluitend kliënte wat geen SNI gestuur het nie.
- `ExpiredCert` gee die hooffnaam waarmee die vervalde sertifikaat gelaai is, die `not_after`-tydstip en die SHA-256-hashing van die blaar-sertifikaat se DER terug. Die berging kan hiermee die sertifikaat voorwaardelik verwyder, sonder om per ongeluk 'n nuwe sertifikaat te verwyder wat 'n ander kern pas hernu het.
- `CertLoader` laai sertifikaat volgens 'n opsionele hooffnaam en verwyder vervalde sertifikaat. Albei metodes gee 'n oorspronklike future sonder `Send`-beperking terug, wat ooreenstem met die per-kern, per-draad-uitvoeringstydperk.

'n Leë resultaat is 'n duidelike ontkennende antwoord en word vir 'n kort tyd gekas; foute is oombliklike mislukkings en word vroeër probeer.

## Gebruik

Die volgende voorbeeld stem ooreen met `examples/file_loader.rs`.

```rust
//! Laai 'n sertifikaat en 'n private sleutel uit 'n gids wat met die hooffnaam benoem is.
//!
//! Die aanpasser toon die twee oproepe wat die berging moet implementeer: wanneer die kas 'n tref mis, lees dit `<host>.crt` en
//! `<host>.key`; wanneer die gekasde sertifikaat verval, word hierdie twee lêers verwyder. Die future hier kan sonder 'n uitvoeringstydperk
//! voltooi word; die voorbeeld dryf dit met 'n minimale opsporingslus.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// 'n Sertifikaatberging in 'n gids, met die hooffnaam as sleutel.
struct FileLoader {
  /// Die rooigids waar PEM-lêers gestoor word.
  dir: PathBuf,
}

impl FileLoader {
  /// Gebruik `dir` as die rooigids vir sertifikaat.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Die lêerpad wat ooreenstem met hooffnaam `host` en die uitbreiding.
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
    // As die lêer reeds nie bestaan nie, word dit as verwydering voltooi beskou; ander foute word aan die kas oorgelaat.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// As die lêer reeds nie bestaan nie, word dit as verwydering voltooi beskou.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Dryf 'n future wat onmiddellik gereed is totdat dit voltooi is.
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
  // Wanneer die gids nie daardie hooffnaam bevat nie, gee laai `Ok(None)` terug.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Die vervalde terugvoer verwyder die sertifikaat en private sleutel wat vir daardie hooffnaam in die kas gelaai is.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
