[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglisht](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Kinezisht e thjeshtuar](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Kontrata e ngarkimit të certifikatave ndërmjet kështjellës dinamike të certifikatave dhe ruajtjes bazë.

Ky crate përcakton se çfarë kërkon kështjella nga ruajtja dhe çfarë raportohet pasi rekordet e certifikatave skadojnë. Ai mbështetet vetëm në bibliotekën standarde; adapterët për baza të dhënash, Redis, S3 ose ACME mund ta zbatojnë këtë kontratë pa sjellë shtresën TLS ose rrethin e ekzekutimit hio.

## Llojet

- `CertBundle` mbart zinxhirin e koduar të certifikatave dhe çelësin privat; mund të ndërtohet me tekst PEM ose me nga një certifikatë DER për secilin element. `with_scope` përcakton emrat e pritësve që mbulon certifikata.
- `CertScope` përdor `Exact` për të shprehur pritësin e kërkuar saktësisht, `Wildcard` për të gjitha nëndomene njënivëshe nën domenin e përgjithshëm të nxjerrë nga kërkesa, ndërsa `Default` për çdo pritës, përfshirë klientët që nuk kanë dërguar SNI.
- `ExpiredCert` raporton pritësin nga i cili u ngarkua certifikata e skaduar, momentin `not_after` dhe përmbledhjen SHA-256 të certifikatës gjethe në format DER. Ruajtja mund t'i fshijë ato bazuar në këto kushte, pa fshirë rastësisht një certifikatë të re që një bërthamë tjetër sapo e ka rinovuar.
- `CertLoader` ngarkon certifikata sipas një pritesi opsional dhe fshin certifikatat e skaduara. Të dyja metodat kthejnë future native pa kufizimin `Send`, në përputhje me rrethin e ekzekutimit të çdo bërthameje të telit.

Një rezultat bosh është një përgjigje e qartë negative dhe ruhet përkohësisht në kështjellë; gabimet janë dështime të përkohshme dhe ripërpjekja bëhet më herët.

## Përdorimi

Shembulli i mëposhtëm i përgjigjet `examples/file_loader.rs`.

```rust
//! Ngarkon një certifikatë dhe një çelës privat nga një direktori i emërtuar sipas emrit të pritësit.
//!
//! Adapteri tregon dy thirrjet që duhet të zbatojë ruajtja: kur kështjella nuk e gjen të dhënën, lexon `<host>.crt` dhe
//! `<host>.key`; kur certifikata e kështjellës skadon, i fshin të dyja skedarët. Future-ja këtu mund të
//! përfundojë pa nevojë për një rreth ekzekutimi; shembulli i vë në lëvizje me një cikël minimal pyetjesh.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Ruajtje certifikatash në një direktori, me emrin e pritësit si çelës.
struct FileLoader {
  /// Direktoria rrënjë ku ruhen skedarët PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Përdor `dir` si direktorinë rrënjë të certifikatave.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Shtegu i skedarit për pritësin `host` dhe zgjatimin përkatës.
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
    // Nëse skedari nuk ekziston më, konsiderohet se fshirja është përfunduar; gabimet e tjera i lihen kështjellës.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Nëse skedari nuk ekziston më, konsiderohet se fshirja është përfunduar.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Vë në lëvizje një future që është gati menjëherë derisa të përfundojë.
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
  // Kur pritesi nuk gjendet në direktori, ngarkimi kthen `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Raporti i skadimit fshin certifikatën dhe çelësin privat që ishin ngarkuar në kështjellë për këtë pritës.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
