[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angličtina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Zjednodušená čínština](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Smlouva o načítání certifikátů mezi dynamickou mezipamětí certifikátů a podkladovým úložištěm.

Tento crate definuje, co mezipaměť požaduje od úložiště a co mu oznámí po vypršení platnosti záznamu certifikátu. Spoléhá pouze na standardní knihovnu; adaptéry pro databázi, Redis, S3 nebo ACME mohou tuto smlouvu implementovat bez zavádění TLS zásobníku či běhového prostředí hio.

## Typy

- `CertBundle` nese zakódovaný řetězec certifikátů a soukromý klíč; lze jej vytvořit z textu PEM nebo z jednotlivých certifikátů v formátu DER; `with_scope` určuje názvy hostitelů, na něž se certifikát vztahuje.
- `Exact` v `CertScope` označuje přesně požadovaný hostitel, `Wildcard` všechny jednostupňové subdomény odvozené z požadované zástupné domény a `Default` libovolného hostitele včetně klientů, kteří neposlali SNI.
- `ExpiredCert` oznamuje hostitele, pro nějž byl certifikát načten, okamžik `not_after` a SHA-256 souhrn listového certifikátu v DER. Úložiště tak může certifikát podmíněně odstranit, aniž by omylem smazalo nový certifikát, který jiné jádro právě obnovilo.
- `CertLoader` načítá certifikáty podle volitelného hostitele a odstraňuje certifikáty s prošlou platností. Obě metody vracejí nativní future bez omezení `Send`, což odpovídá běhovému prostředí jednoho vlákna na jedno jádro.

Prázdný výsledek představuje jednoznačné zamítnutí a bude na krátkou dobu uložen v mezipaměti; chyby jsou okamžité selhání a budou zkoušeny znovu dříve.

## Použití

Následující příklad odpovídá souboru `examples/file_loader.rs`.

```rust
//! Načte certifikát a soukromý klíč ze složky pojmenované podle názvu hostitele.
//!
//! Adaptér ukazuje dvě volání, která musí úložiště implementovat: při prokluzu mezipaměti přečte soubory `<host>.crt` a
//! `<host>.key` a při vypršení platnosti certifikátu v mezipaměti oba soubory odstraní. Zdejší future lze dokončit
//! bez běhového prostředí; příklad je spouští pomocí minimálního cyklu dotazování.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Úložiště certifikátů ve složce, jejímž klíčem je název hostitele.
struct FileLoader {
  /// Kořenová složka obsahující soubory PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Použije `dir` jako kořenovou složku certifikátů.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Cesta k souboru pro hostitele `host` a zadanou příponu.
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
    // Neexistence souboru se považuje za dokončené odstranění; ostatní chyby se předávají mezipaměti.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Neexistence souboru se považuje za dokončené odstranění.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Spouští future, které je okamžitě připraveno, až do jeho dokončení.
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
  // Pokud daný hostitel ve složce není, načtení vrátí `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Oznámení o vypršení platnosti odstraní z mezipaměti certifikát a soukromý klíč načtené pro daného hostitele.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
