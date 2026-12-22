[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angličtina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Jednoduchá čínština](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Zmluva o načítavaní certifikátov medzi dynamickou vyrovnávacou pamäťou certifikátov a podkladovým úložiskom.

Tento crate definuje, čo vyrovnávacia pamäť požaduje od úložiska a čo mu oznámi po uplynutí platnosti záznamu certifikátu. Spolieha sa iba na štandardnú knižnicu; adaptéry pre databázy, Redis, S3 alebo ACME môžu túto zmluvu implementovať bez zavádzania TLS stacku či runtimeu hio.

## Typy

- `CertBundle` obsahuje zakódovaný reťazec certifikátov a súkromný kľúč; možno ho vytvoriť z textu PEM alebo z jednotlivých certifikátov v formáte DER; `with_scope` určuje názov hostiteľa, ktorého sa certifikát týka.
- `Exact` v type `CertScope` označuje presne požadovaný hostiteľ, `Wildcard` všetky jednovrstvové subdomény pod doménou odvodenou z požiadavky a `Default` ľubovoľného hostiteľa vrátane klientov, ktorí neposlali SNI.
- `ExpiredCert` oznamuje hostiteľa, pre ktorý bol certifikát načítaný, čas `not_after` a SHA-256 haš listového certifikátu v DER. Úložisko na tomto základe môže certifikát podmieneným spôsobom odstrániť, pričom nedôjde k omylnému odstráneniu nového certifikátu, ktorý práve obnovilo iné jadro.
- `CertLoader` načítava certifikáty podľa voliteľného hostiteľa a odstraňuje ich po uplynutí platnosti. Obe metódy vracajú natívne future bez obmedzenia `Send`, čo zodpovedá runtimeu jedného vlákna na jadro.

Prázdny výsledok je jednoznačné zamietnutie a uloží sa do vyrovnávacej pamäte na krátky čas; chyby sú prechodné a spôsobia skoršie opakovanie pokusu.

## Použitie

Nasledujúci príklad zodpovedá súboru `examples/file_loader.rs`.

```rust
//! Načíta certifikát a súkromný kľúč z adresára pomenovaného podľa názvu hostiteľa.
//!
//! Adaptér ukazuje dva hovory, ktoré musí úložisko implementovať: pri nezásahu vyrovnávacej pamäte prečíta súbory `<host>.crt` a
//! `<host>.key` a pri uplynutí platnosti certifikátu v vyrovnávacej pamäti oba súbory odstráni. Future tu nevyžadujú runtime, aby sa
//! dokončili; príklad ich spúšťa pomocou minimálneho cyklu dotazovania.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Úložisko certifikátov v adresári, kde je kľúčom názov hostiteľa.
struct FileLoader {
  /// Koreňový adresár pre súbory PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Používa `dir` ako koreňový adresár certifikátov.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Cesta k súboru pre hostiteľa `host` a príslušnú príponu.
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
    // Ak súbor už neexistuje, považuje sa odstránenie za dokončené; ostatné chyby prenechá vyrovnávacej pamäti.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ak súbor už neexistuje, považuje sa odstránenie za dokončené.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Spúšťa future, ktoré je pripravené okamžite, až do jeho dokončenia.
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
  // Ak hostiteľ v adresári neexistuje, načítanie vráti `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Oznámenie o uplynutí platnosti odstráni certifikát a súkromný kľúč načítané pre daného hostiteľa z vyrovnávacej pamäte.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
