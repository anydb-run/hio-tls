[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelsk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![forenkla kinesisk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Kontrakten for lasting av sertifikat mellom den dynamiske sertifikatsbyggen og den underliggjande lagringa.

Denne crate-en definerer kva byggen ber om hos lagringa, og kva som rapporterast når ei sertifikatregistrering går ut. Han er berre avhengig av standardbiblioteket; database-, Redis-, S3- og ACME-adapterar kan implementere denne kontrakten utan å trengje TLS-stakken eller hio-køyrerunden.

## Typar

- `CertBundle` bær ei kodert sertifikatkjede og ein privat nøkkel, og kan byggjast frå PEM-tekst eller éin DER-sertifikat per element; `with_scope` oppgjev vertsnamnet som sertifikatet dekkjer.
- I `CertScope` viser `Exact` til det eksakte vertsnamnet i førespurnaden, `Wildcard` viser til alle éinnivå-underdomene under det generiske domenet som er utleidd frå førespurnaden, og `Default` viser til kva som helst vertsnamn, inkludert klientar som ikkje sender SNI.
- `ExpiredCert` rapporterar vertsnamnet for det utgåtte sertifikatet, `not_after`-tidspunktet og SHA-256-samanfattinga av bladsertifikatet i DER. Lagringa kan slette på dette grunnlaget utan av villen å slette eit nytt sertifikat som ein annan kjerne nettopp har fornya.
- `CertLoader` lastar inn sertifikat etter eit valfritt vertsnamn og slettar utgåtte sertifikat. Begge metodane returnerer native futures utan `Send`-avgrensing, i samsvar med køyrerunden per tråd og kjerne.

Eit tomt resultat er eit eintydig nei-svar og blir bygd kortvarig; ein feil er ein midlertidig mislukking og blir prøvd på nytt snarare.

## Bruk

Dømet nedanfor svarer til `examples/file_loader.rs`.

```rust
//! Last inn eit sertifikat og ein privat nøkkel frå ei katalog namngjeven etter vertsnamnet.
//!
//! Adapteren viser dei to kalla lagringa må implementere: ved byggetreff les ein `<host>.crt` og
//! `<host>.key`, og når det bygdde sertifikatet går ut, slett ein desse to filene. Futuren her treng
//! ingen køyrerunde for å fullførast; dømet driv dei med ein minimal polling-syklus.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Eit sertifikatlager i katalogar der nøkkelen er vertsnamnet.
struct FileLoader {
  /// Rotkatalogen der PEM-filene blir lagrade.
  dir: PathBuf,
}

impl FileLoader {
  /// Bruk `dir` som rotkatalog for sertifikata.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Filstien for vertsnamnet `host` og utvidinga.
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
    // Dersom fila ikkje lenger finst, rekna slettinga som fullført; andre feil blir overlatne til byggen.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Dersom fila ikkje lenger finst, rekna slettinga som fullført.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Driv ein future som er klar med eitt slag, til han er ferdig.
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
  // Dersom vertsnamnet ikkje finst i katalogen, returnerer lastinga `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Ei utløpt rapport sletter sertifikatet og den private nøkkelen som byggen har lasta inn for dette vertsnamnet.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
