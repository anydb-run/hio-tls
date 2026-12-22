[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engleză](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Chineză simplificată](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Contractul de încărcare a certificatelor între memoria cache dinamică a certificatelor și stocarea de bază.

Acest crate definește ce solicită memoria cache stocării și ce raportează după expirarea înregistrărilor de certificate. Se bazează doar pe biblioteca standard; adaptoarele pentru baze de date, Redis, S3 sau ACME pot implementa acest contract fără a introduce stiva TLS sau runtime-ul hio.

## Tipuri

- `CertBundle` conține lanțul de certificate codificat și cheia privată și poate fi construit din text PEM sau dintr-un certificat DER pentru fiecare element; `with_scope` declară numele de gazdă acoperit de certificat.
- `Exact` din `CertScope` indică gazda exactă solicitată, `Wildcard` indică toate subdomeniile de nivel unic sub domeniul general dedus din solicitare, iar `Default` indică orice gazdă, inclusiv clienții care nu au trimis SNI.
- `ExpiredCert` raportează gazda de încărcare a certificatului expirat, momentul `not_after` și rezumatul SHA-256 al certificatului frunză în DER; stocarea poate șterge pe baza acestor condiții, fără a șterge din greșeală un certificat nou, reînnoit recent de un alt nucleu.
- `CertLoader` încarcă certificatele în funcție de gazda opțională și șterge certificatele expirate; ambele metode returnează un future nativ fără constrângerea `Send`, în concordanță cu runtime-ul per nucleu al firelor de execuție.

Rezultatul gol reprezintă un răspuns negativ explicit și va fi stocat temporar în cache; erorile sunt considerate eșecuri instantanee și vor fi reîncercate mai devreme.

## Utilizare

Exemplul de mai jos corespunde cu `examples/file_loader.rs`.

```rust
//! Încarcă un certificat și o cheie privată dintr-un director denumit după numele de gazdă.
//!
//! Adaptorul prezintă cele două apeluri pe care stocarea trebuie să le implementeze: la un eșec de cache, citește `<host>.crt` și
//! `<host>.key`; când certificatul din cache expiră, șterge aceste două fișiere. Aici, future-ul nu necesită un runtime pentru a
//! se finaliza; exemplul le execută printr-un ciclu minim de interogare.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Stocare de certificate pe directoare, cu numele de gazdă drept cheie.
struct FileLoader {
  /// Directorul rădăcină unde sunt stocate fișierele PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Folosește `dir` ca director rădăcină pentru certificate.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Calea fișierului corespunzătoare gazdei `host` și extensiei.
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
    // Dacă fișierul nu mai există, se consideră că ștergerea a fost finalizată; alte erori sunt preluate de memoria cache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Dacă fișierul nu mai există, se consideră că ștergerea a fost finalizată.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Execută un future gata imediat până la finalizare.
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
  // Dacă gazda nu există în director, încărcarea returnează `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Raportul de expirare va șterge certificatul și cheia privată încărcate pentru acea gazdă din memoria cache.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
