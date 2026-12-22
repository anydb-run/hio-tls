[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angol](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Egyszerűsített kínai](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

A dinamikus tanúsítványgyorsítótár és az alapszintű tároló közötti tanúsítványbetöltési szerződés.

Ez a crate meghatározza, hogy a gyorsítótár mit kér a tárolótól, és mit jelez vissza a lejárt tanúsítványbejegyzések után. Kizárólag a standard könyvtárra támaszkodik; az adatbázis-, Redis-, S3- vagy ACME-illesztőprogramok TLS-réteg vagy hio-futtatókörnyezet bevezetése nélkül is megvalósíthatják ezt a szerződést.

## Típusok

- A `CertBundle` a kódolt tanúsítványláncot és a magánkulcsot tartalmazza; PEM-szövegből vagy minden tételt egy-egy DER-tanúsítványba csomagolva is létrehozható. A `with_scope` a tanúsítvány által lefedett gazdanév(ek)et állítja be.
- A `CertScope` `Exact` értéke a kérésben megadott pontos gazdagépet jelöli, a `Wildcard` a kérésből levezetett tükördomain összes egyszintű aldomainjét, a `Default` pedig bármely gazdagépet, beleértve az SNI-t nem küldő klienteket.
- A `ExpiredCert` a lejárt tanúsítvány betöltési gazdagépét, a `not_after` időpontját és a levéltanúsítvány DER-kódolású SHA-256-összegzését adja vissza. A tároló ennek alapján feltételes törlést végezhet anélkül, hogy véletlenül elpusztítana egy másik mag által nemrég megújított új tanúsítványt.
- A `CertLoader` opcionális gazdanév alapján tölt be tanúsítványokat és törli a lejártakat. Mindkét metódus `Send` korlátozás nélküli natív future-t ad vissza, összhangban a magonkénti szál-futtatókörnyezettel.

Az üres eredmény egyértelmű tagadó válasz, amelyet rövid időre gyorsítótáraznak; a hiba átmeneti sikertelenségként kezelendő, ezért hamarabb megismétlik a próbálkozást.

## Használat

Az alábbi példa az `examples/file_loader.rs` fájlnak felel meg.

```rust
//! Gazdanévvel elnevezett könyvtárból tölt be egy tanúsítványt és egy magánkulcsot.
//!
//! Az illesztőprogram bemutatja a tároló által megvalósítandó két hívást: gyorsítótárra nem találatkor a `<host>.crt` és
//! a `<host>.key` fájlok beolvasása; a gyorsított tanúsítvány lejáratakor ennek a két fájl törlése. Az itt szereplő futurek futtatókörnyezet nélkül is
//! befejezhetők; a példa egy minimális lekérdező ciklussal hajtja őket végre.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Gazdanév kulcsú könyvtári tanúsítványtároló.
struct FileLoader {
  /// A PEM-fájlok gyökérkönyvtára.
  dir: PathBuf,
}

impl FileLoader {
  /// A `dir` használata tanúsítvány-gyökérkönyvtárként.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// A `host` gazdanévhez és a kiterjesztéshez tartozó fájlútvonal.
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
    // Ha a fájl már nem létezik, a törlés befejeződöttnek számít; a többi hibát a gyorsítótár kezeli.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ha a fájl már nem létezik, a törlés befejeződöttnek számít.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Egy azonnal kész future vezérlése befejezéséig.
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
  // Ha a könyvtárban nincs ilyen gazdagép, a betöltés `Ok(None)` értéket ad vissza.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // A lejárat visszajelzése törli a gyorsítótárban az adott gazdagéphez betöltött tanúsítványt és magánkulcsot.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
