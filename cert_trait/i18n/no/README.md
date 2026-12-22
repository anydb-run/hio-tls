[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelsk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![forenklet kinesisk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Kontrakten for lasting av sertifikater mellom den dynamiske sertifikatbufferen og den underliggende lagringen.

Denne crate-en definerer hva bufferen skal be lagringen om, og hva som rapporteres tilbake når en sertifikatpost har gått ut. Den er bare avhengig av standardbiblioteket; database-, Redis-, S3- og ACME-adaptere kan implementere denne kontrakten uten å ta med TLS-stakken eller hio-kjøremiljøet.

## Typer

- `CertBundle` inneholder den kodede sertifikatkjeden og den private nøkkelen, og kan konstrueres med PEM-tekst eller én DER-sertifikat per post; `with_scope` angiver vertsnavnet sertifikatet dekker.
- For `CertScope` betyr `Exact` at forespørselen gjelder nøyaktig vertsnavnet, `Wildcard` at den gjelder alle enkeltleddede underdomener under et wildcard-domene utledet fra forespørselen, og `Default` at den gjelder ethvert vertsnavn, inkludert klienter som ikke sender SNI.
- `ExpiredCert` rapporterer vertsnavnet det utløpte sertifikatet ble lastet for, tidspunktet `not_after` og SHA-256-hashen av bladsertifikatets DER-data. Lagringen kan slette på dette grunnlaget uten å ved et uhell slette et nytt sertifikat som en annen kjerne nettopp har fornyet.
- `CertLoader` laster sertifikater for et valgfritt vertsnavn og sletter utløpte sertifikater. Begge metodene returnerer native futures uten `Send`-begrensning, i samsvar med en tråd-per-kjerne-kjøreomgivelse.

Et tomt resultat er et uttrykkelig negativt svar og buffres i kort tid; feil regnes som øyeblikkelige og prøves på nytt tidligere.

## Bruk

Følgende eksempel svarer til `examples/file_loader.rs`.

```rust
//! Last et sertifikat og en privat nøkkel fra en katalog navngitt etter vertsnavnet.
//!
//! Adapteren viser de to anropene lagringen må implementere: ved bufferfeil leses `<host>.crt` og
//! `<host>.key`, og når et buffret sertifikat har gått ut, slettes disse to filene. Futuresen her trenger
//! ikke noe kjøreomgivelse for å fullføres; eksemplet driver dem med en minimal polling-syklus.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Sertifikatlagring i en katalog der nøkkelen er vertsnavnet.
struct FileLoader {
  /// Rotkatalogen for PEM-filene.
  dir: PathBuf,
}

impl FileLoader {
  /// Bruk `dir` som rotkatalog for sertifikater.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Filsti for vertsnavnet `host` med den angitte filtypen.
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
    // Hvis filen ikke lenger finnes, regnes sletting som fullført; andre feil overlates til bufferen.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Hvis filen ikke lenger finnes, regnes sletting som fullført.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Driver en umiddelbart klar future til den er fullført.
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
  // Hvis vertsnavnet ikke finnes i katalogen, returnerer lastingen `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // En rapport om utløp sletter det sertifikatet og den private nøkkelen som er buffret for vertsnavnet.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
