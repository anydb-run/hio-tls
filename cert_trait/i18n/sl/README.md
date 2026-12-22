[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angleščina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Poenostavljena kitajščina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Pogodba za nalaganje certifikatov med dinamičnim predpomnilnikom certifikatov in spodnjo shranjevalno ravnjo.

Ta crate določa, kaj predpomnilnik zahteva od shranjevanja in kaj shranjevanje vrne, ko certifikatni zapisi potekajo. Odvisen je samo od standardne knjižnice; adapterji za podatkovne zbirke, Redis, S3 ali ACME lahko to pogodbo izvedejo, ne da bi morali uvajati TLS-stek ali runtime knjižnice hio.

## Tipi

- `CertBundle` vsebuje kodirano verigo certifikatov in zasebni ključ; zgradi se lahko iz besedila PEM ali iz posameznih certifikatov v obliki DER; `with_scope` določi gostiteljska imena, ki jih certifikat zajema.
- `Exact` v `CertScope` pomeni natančno zahtevani gostitelj, `Wildcard` vse enorazredne poddomene v divji domeni, izpeljani iz zahteve, `Default` pa poljubnega gostitelja, vključno s klienti, ki niso poslali SNI-ja.
- `ExpiredCert` vrne gostitelja, s katerega je bil naložen potekli certifikat, trenutek `not_after` in SHA-256 povzetek listnega certifikata v DER; shranjevanje lahko na tej podlagi pogojno izbriše certifikat, ne da bi po pomoti izbrisalo nov certifikat, ki ga je drugo jedro pravkar obnovilo.
- `CertLoader` naloži certifikate glede na izbrani gostitelj in izbriše potekle certifikate; obe metodi vračata izvorna future brez omejitve `Send`, kar ustreza runtimeu z enim vlaknom na jedro.

Prazen rezultat pomeni jasen negativen odgovor in se za kratek čas shrani v predpomnilnik; napake so trenutne neuspehe, ki se znova poskusijo prej.

## Uporaba

Naslednji primer ustreza datoteki `examples/file_loader.rs`.

```rust
//! Naloži certifikat in zasebni ključ iz imenika, imenovanega po gostitelju.
//!
//! Adapter prikazuje dva klica, ki jih mora shranjevanje izvesti: ob nezadetu v predpomnilniku prebere `<host>.crt` in
//! `<host>.key`, ko pa certifikat v predpomnilniku potekne, pa ti datoteki izbriše. Tukajšnji future se lahko konča brez runtimea
//! in primer ju poganja z najmanjšim ciklom izpraševanja.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Shranjevanje certifikatov v imeniku, kjer so gostitelji ključi.
struct FileLoader {
  /// Koren imenika, v katerem so datoteke PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Uporabi `dir` kot korenski imenik certifikatov.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Pot do datoteke za gostitelja `host` in razširitev.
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
    // Če datoteke ni več, se izbris šteje za končan; ostale napake se prepustijo predpomnilniku.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Če datoteke ni več, se izbris šteje za končan.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Poganja future, ki je takoj pripravljen, dokler se ne konča.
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
  // Če gostitelja ni v imeniku, nalaganje vrne `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Obvestilo o poteku izbriše certifikat in zasebni ključ, ki jih je predpomnilnik naložil za tega gostitelja.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
