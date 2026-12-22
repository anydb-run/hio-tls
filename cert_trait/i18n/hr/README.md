[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engleski](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Pojednostavljeni kineski](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Ugovor o učitavanju certifikata između dinamičkog predmemoravanja certifikata i temeljne pohrane.

Ovaj crate definira što predmemoravanje zahtijeva od pohrane i što se vraća nakon isteka valjanosti certifikata. Oslanja se samo na standardnu biblioteku, pa adapteri za baze podataka, Redis, S3 ili ACME mogu implementirati ovaj ugovor bez uvođenja TLS hrpe ili hio runtimea.

## Tipovi

- `CertBundle` nosi kodirani lanac certifikata i privatni ključ, a može se konstruirati iz PEM teksta ili po jednog DER certifikata za svaki element; `with_scope` navodi nazive hosta na koje se certifikat odnosi.
- U `CertScope`, `Exact` označava točno navedeni host iz zahtjeva, `Wildcard` sve jednorazinske poddomene unutar općeg domena izvedenog iz zahtjeva, a `Default` proizvoljan host, uključujući klijente koji nisu poslali SNI.
- `ExpiredCert` vraća host na kojem je certifikat bio učitavan, trenutak `not_after` te SHA-256 sažetak DER-a krajnjeg certifikata. Pohrana na temelju tih podataka može certifikat izbrisati bez rizika da slučajno izbriše novi certifikat koji je drugo jezgro upravo obnovilo.
- `CertLoader` učitava certifikate prema opcionalnom hostu i briše istekle certifikate. Obje metode vraćaju izvorne future bez ograničenja `Send`, u skladu s runtimeom po jezgru i niti.

Prazan rezultat predstavlja jasan negativan odgovor i kratkotrajno se predmemorava; pogreške su trenutačni neuspjesi pa se ponovno pokušava ranije.

## Upotreba

Sljedeći primjer odgovara datoteci `examples/file_loader.rs`.

```rust
//! Učitaj certifikat i privatni ključ iz direktorija čije je ime naziv hosta.
//!
//! Adapter prikazuje dva poziva koje pohrana mora implementirati: pri promašaju predmemoravanja čita `<host>.crt` i
//! `<host>.key`, a kada certifikat u predmemoravanju istekne, briše te dvije datoteke. Ovdje se futurei mogu
//! dovršiti bez runtimea, pa ih primjer pokreće pomoću minimalnog ciklusa upitivanja.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Pohrana certifikata u direktoriju, s nazivima hostova kao ključevima.
struct FileLoader {
  /// Korijenski direktorij u kojem se pohranjuju PEM datoteke.
  dir: PathBuf,
}

impl FileLoader {
  /// Postavi `dir` kao korijenski direktorij certifikata.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Putanja do datoteke za host `host` i ekstenziju.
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
    // Ako datoteka više ne postoji, smatra se da je brisanje dovršeno; ostale pogreške prepuštaju se predmemoravanju.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ako datoteka više ne postoji, smatra se da je brisanje dovršeno.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Pokreće future koji je odmah spreman dok se ne dovrši.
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
  // Ako host ne postoji u direktoriju, učitavanje vraća `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Podaci o isteku valjanosti dovode do brisanja certifikata i privatnog ključa učitanih za taj host iz predmemoravanja.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
