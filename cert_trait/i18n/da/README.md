[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelsk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Simpliceret kinesisk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

En kontrakt for indlæsning af certifikater mellem den dynamiske certifikatcache og det underliggende lager.

Denne crate definerer, hvad cachen anmoder lageret om, og hvad der returneres, når en certifikatpost udløber. Den afhænger kun af standards biblioteket; database-, Redis-, S3- og ACME-adaptere kan implementere denne kontrakt uden at skulle importere en TLS-stack eller hio-køretid.

## Typer

- `CertBundle` indeholder en kodet certifikatkæde og en privat nøgle og kan oprettes med PEM-tekst eller ét DER-certifikat pr. post; `with_scope` angiver det værtsnavn, certifikatet dækker.
- For `CertScope` angiver `Exact` det nøjagtigt anmodede værtsnavn, `Wildcard` alle enkeltleddede subdomæner under det domæne, der udledes af anmodningen, og `Default` ethvert værtsnavn, herunder klienter, der ikke har sendt SNI.
- `ExpiredCert` returnerer værtsnavnet for det udløbne certifikat, tidspunktet `not_after` samt SHA-256-hasjen af bladcertifikatets DER-data. Lageret kan derefter slette certifikatet på dette grundlag uden ved en fejl at slette et nyt certifikat, som en anden kerne netop har fornyet.
- `CertLoader` indlæser certifikater efter et valgfrit værtsnavn og sletter udløbne certifikater. Begge metoder returnerer native futures uden `Send`-begrænsning, hvilket stemmer overens med køretiden pr. tråd og kerne.

Et tomt resultat er et entydigt negativt svar og caches kortvarigt; fejl betragtes som øjeblikkelige og forsøges igen tidligere.

## Brug

Følgende eksempel svarer til `examples/file_loader.rs`.

```rust
//! Indlæs et certifikat og en privat nøgle fra en mappe, der er navngivet efter værtsnavnet.
//!
//! Adapteren viser de to kald, som lageret skal implementere: Når cachen ikke har noget, læses `<host>.crt` og
//! `<host>.key`; når det cachede certifikat udløber, slettes de to filer. Futuresne her kan
//! afsluttes uden en køretid, og eksemplet kører dem med en minimal polling-løkke.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Et certifikatlager i en mappe, hvor nøglen er værtsnavnet.
struct FileLoader {
  /// Rodmappen, hvor PEM-filerne gemmes.
  dir: PathBuf,
}

impl FileLoader {
  /// Brug `dir` som rodmappe for certifikater.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Filstien for et givet værtsnavn `host` og filtypenavn.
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
    // Hvis filen ikke længere findes, betragtes sletningen som gennemført; andre fejl overlades til cachen.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Hvis filen ikke længere findes, betragtes sletningen som gennemført.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Kør en future, der er klar med det samme, indtil den er afsluttet.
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
  // Hvis værtsnavnet ikke findes i mappen, returnerer indlæsningen `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // En udløbet rapportering sletter det certifikat og den private nøgle, der blev indlæst til dette værtsnavn, fra cachen.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
