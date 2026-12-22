[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelska](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Förenklad kinesiska](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Kontrakt för certifikatladdning mellan den dynamiska certifikatcachen och det underliggande lagret.

Denna crate definierar vad cachen begär från lagret och vad som rapporteras tillbaka när en certifikatpost har löpt ut. Den är endast beroende av standardbiblioteket; databas-, Redis-, S3- eller ACME-adapter behöver inte inkludera en TLS-stack eller hio-runtime för att implementera detta kontrakt.

## Typer

- `CertBundle` innehåller en kodad certifikatkedja och en privat nyckel, och kan konstrueras med PEM-text eller med ett DER-certifikat per post; `with_scope` anger det värdnamn som certifikatet täcker.
- Inom `CertScope` representerar `Exact` den exakta värd som begärts, `Wildcard` representerar alla enstaka underdomäner under den wildcard-domin som härleds från begäran, och `Default` representerar alla värdar, inklusive klienter som inte skickat SNI.
- `ExpiredCert` rapporterar den värd för vilket det utgångna certifikatet laddades, tidpunkten `not_after` samt SHA-256-hashen av bladcertifikatets DER-data. Lagret kan använda dessa villkor för att radera certifikatet utan att av misstag radera ett nytt certifikat som en annan kärna nyligen har förnyat.
- `CertLoader` laddar certifikat för en valfri värd och raderar utgångna certifikat. Båda metoderna returnerar nativa futures utan `Send`-begränsning, vilket är förenligt med en körning per tråd och kärna.

Ett tomt resultat är ett uttryckligt negativt svar och cachas under en kort tid; fel betraktas som tillfälliga misslyckanden och försöks om tidigare.

## Användning

Följande exempel motsvarar `examples/file_loader.rs`.

```rust
//! Ladda ett certifikat och en privat nyckel från en katalog som namngivits efter värdnamnet.
//!
//! Adaptern visar de två anrop som lagret behöver implementera: vid en cache-miss läses `<host>.crt` och
//! `<host>.key`; när det cachade certifikatet löper ut raderas dessa två filer. Futurerna här kan slutföras
//! utan en runtime, och exemplet driver dem med en minimal polling-loop.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// En certifikatlagring i en katalog där nyckeln är värdnamnet.
struct FileLoader {
  /// Rotkatalogen där PEM-filerna lagras.
  dir: PathBuf,
}

impl FileLoader {
  /// Använd `dir` som rotkatalog för certifikat.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Sökvägen till filen för värden `host` och den angivna filändelsen.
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
    // Om filen inte längre finns anses raderingen vara slutförd; andra fel överlåts till cachen.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Om filen inte längre finns anses raderingen vara slutförd.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Driver en future som är redo omedelbart tills den är slutförd.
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
  // Om värden inte finns i katalogen returnerar laddningen `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Vid en utgångsrapport raderas det certifikat och den privata nyckel som cachen laddat för värden.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
