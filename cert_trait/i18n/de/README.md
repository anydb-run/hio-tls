[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Englisch](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Vereinfachtes Chinesisch](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Der Ladevertrag für Zertifikate zwischen dem dynamischen Zertifikats-Cache und dem zugrunde liegenden Speicher.

Dieses Crate definiert, was der Cache vom Speicher anfordert und was nach dem Ablauf eines Zertifikatseintrags gemeldet wird. Es ist ausschließlich von der Standardbibliothek abhängig; Datenbank-, Redis-, S3- oder ACME-Adapter können diesen Vertrag implementieren, ohne einen TLS-Stack oder die hio-Laufzeitumgebung einzubinden.

## Typen

- `CertBundle` enthält die kodierte Zertifikatskette und den privaten Schlüssel und kann aus PEM-Text oder jeweils einem DER-Zertifikat pro Element aufgebaut werden; `with_scope` legt den vom Zertifikat abgedeckten Hostnamen fest.
- `CertScope`: `Exact` steht für den exakt angeforderten Host, `Wildcard` für alle einstufigen Subdomains unter dem aus der Anfrage abgeleiteten Wildcard-Domain, `Default` für beliebige Hosts, einschließlich Clients, die kein SNI senden.
- `ExpiredCert` meldet den Host, unter dem das abgelaufene Zertifikat geladen wurde, den Zeitpunkt `not_after` sowie den SHA-256-Hash des Endzertifikats in DER-Form. Der Speicher kann auf dieser Grundlage bedingt löschen, ohne versehentlich ein gerade von einem anderen Kern erneuertes Zertifikat zu entfernen.
- `CertLoader` lädt Zertifikate für einen optionalen Host und löscht abgelaufene Zertifikate. Beide Methoden geben native Futures ohne `Send`-Beschränkung zurück, was mit der Laufzeitumgebung pro Thread und Kern übereinstimmt.

Ein leeres Ergebnis ist eine eindeutige negative Antwort und wird kurzzeitig im Cache gehalten; Fehler gelten als vorübergehend und führen zu einem früheren erneuten Versuch.

## Verwendung

Das folgende Beispiel entspricht `examples/file_loader.rs`.

```rust
//! Lädt ein Zertifikat und einen privaten Schlüssel aus einem nach Hostnamen benannten Verzeichnis.
//!
//! Der Adapter zeigt die beiden vom Speicher zu implementierenden Aufrufe: Beim Cache-Miss werden `<host>.crt` und
//! `<host>.key` gelesen; wenn das gecachte Zertifikat abläuft, werden diese beiden Dateien gelöscht. Die hier verwendeten Futures benötigen keine Laufzeitumgebung,
//! um abgeschlossen zu werden; das Beispiel steuert sie mit einem minimalen Polling-Loop.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Zertifikatsspeicher in einem Verzeichnis, das den Hostnamen als Schlüssel verwendet.
struct FileLoader {
  /// Stammverzeichnis für die PEM-Dateien.
  dir: PathBuf,
}

impl FileLoader {
  /// Verwendet `dir` als Stammverzeichnis für die Zertifikate.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Dateipfad für den Host `host` und die angegebene Erweiterung.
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
    // Wenn die Datei bereits nicht mehr existiert, gilt die Löschung als abgeschlossen; andere Fehler werden dem Cache überlassen.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Wenn die Datei bereits nicht mehr existiert, gilt die Löschung als abgeschlossen.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Steuert ein sofort verfügbares Future, bis es abgeschlossen ist.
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
  // Wenn der Host nicht im Verzeichnis vorhanden ist, gibt der Ladevorgang `Ok(None)` zurück.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Die Meldung zum Ablauf löscht das für diesen Host geladene Zertifikat und den privaten Schlüssel aus dem Cache.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
