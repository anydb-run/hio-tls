[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engels](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Simplified Chinees](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Het contract voor het laden van certificaten tussen de dynamische certificaatcache en de onderliggende opslag.

Deze crate definieert wat de cache bij de opslag opvraagt en wat er wordt gerapporteerd nadat een certificaatrecord is verlopen. Deze is uitsluitend afhankelijk van de standaardbibliotheek; database-, Redis-, S3- of ACME-adapters kunnen dit contract implementeren zonder een TLS-stack of de hio-runtime te hoeven introduceren.

## Typen

- `CertBundle` bevat een gecodeerde certificaatketen en een privésleutel en kan worden geconstrueerd uit PEM-tekst of uit afzonderlijke DER-certificaten per item; `with_scope` specificeert de hostnamen waarvoor het certificaat geldt.
- De `Exact`-variant van `CertScope` staat voor de exact opgevraagde host, `Wildcard` voor alle subdomeinen op het eerste niveau onder het uit de aanvraag afgeleide wildcarddomein, en `Default` voor elke host, inclusief clients die geen SNI hebben verzonden.
- `ExpiredCert` rapporteert de host waarop het verlopen certificaat is geladen, het `not_after`-tijdstip en de SHA-256-hash van het bladcertificaat in DER. Op basis hiervan kan de opslag het conditioneel verwijderen zonder per ongeluk een nieuw certificaat te wissen dat door een andere kern net is vernieuwd.
- `CertLoader` laadt certificaten voor een optionele host en verwijdert verlopen certificaten. Beide methoden retourneren een native future zonder `Send`-beperking, in overeenstemming met de runtime per thread en kern.

Een leeg resultaat is een expliciet ontkennend antwoord en wordt kort in de cache bewaard; een fout wordt beschouwd als een tijdelijke mislukking en wordt eerder opnieuw geprobeerd.

## Gebruik

Het volgende voorbeeld komt overeen met `examples/file_loader.rs`.

```rust
//! Laad een certificaat en een privésleutel vanuit een map die is vernoemd naar de hostnaam.
//!
//! De adapter toont de twee aanroepen die de opslag moet implementeren: bij een cachemiss worden `<host>.crt` en
//! `<host>.key` gelezen; wanneer een gecached certificaat verloopt, worden deze twee bestanden verwijderd. De future hier kan zonder runtime
//! worden voltooid; het voorbeeld stuurt ze aan met een minimale pollinglus.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Een certificaatopslag in een mapstructuur met hostnamen als sleutels.
struct FileLoader {
  /// De rootmap waarin de PEM-bestanden worden opgeslagen.
  dir: PathBuf,
}

impl FileLoader {
  /// Gebruik `dir` als rootmap voor certificaten.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Het bestandspad voor een host en een extensie.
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
    // Als het bestand niet meer bestaat, wordt dit beschouwd als een voltooide verwijdering; andere fouten worden overgelaten aan de cache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Als het bestand niet meer bestaat, wordt dit beschouwd als een voltooide verwijdering.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Stuur een future aan die onmiddellijk klaar is totdat deze is voltooid.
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
  // Als de host niet in de map voorkomt, retourneert het laden `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Een rapportage over verloop verwijdert het certificaat en de privésleutel die voor die host in de cache zijn geladen.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
