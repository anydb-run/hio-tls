[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglès](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![xinès simplificat](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Contracte de càrrega de certificats entre la memòria cau dinàmica de certificats i l'emmagatzematge subacent.

Aquest crate defineix què sol·licita la memòria cau a l'emmagatzematge i què es retorna quan caduquen els registres de certificats. Només depèn de la biblioteca estàndard; els adaptadors per a bases de dades, Redis, S3 o ACME poden implementar aquest contracte sense necessitat d'incorporar cap pila TLS ni l'entorn d'execució hio.

## Tipus

- `CertBundle` conté una cadena de certificats codificada i una clau privada, i es pot construir amb text PEM o amb un certificat DER per cada element; `with_scope` declara els noms d'hoste abastats pel certificat.
- En `CertScope`, `Exact` indica l'hoste exacte sol·licitat, `Wildcard` indica tots els subdominis d'un únic nivell sota el domini genèric deduït de la sol·licitud, i `Default` indica qualsevol hoste, inclosos els clients que no han enviat SNI.
- `ExpiredCert` retorna l'hoste des del qual es va carregar el certificat caducat, el moment `not_after` i el resum SHA-256 del certificat fulla en format DER; l'emmagatzematge pot esborrar-lo basant-se en aquestes condicions sense esborrar per error un certificat nou que un altre nucli acabi de renovar.
- `CertLoader` carrega certificats segons l'hoste opcional i esborra els certificats caducats; tots dos mètodes retornen futures natius sense la restricció `Send`, compatibles amb un entorn d'execució per nucli i fil.

Un resultat buit constitueix una resposta negativa explícita i es manté breument a la memòria cau; els errors són fallades transitòries i es tornaran a provar abans.

## Ús

L'exemple següent correspon a `examples/file_loader.rs`.

```rust
//! Carrega un certificat i una clau privada des d'un directori anomenat amb el nom d'hoste.
//!
//! L'adaptador mostra les dues crides que l'emmagatzematge ha d'implementar: quan la memòria cau no té la dada, llegeix `<host>.crt` i
//! `<host>.key`; quan el certificat emmagatzemat caduca, esborra aquests dos fitxers. Els futures d'aquí no necessiten cap entorn d'execució per
//! completar-se; l'exemple els executa mitjançant un bucle de sondeig mínim.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Emmagatzematge de certificats per directori, amb el nom d'hoste com a clau.
struct FileLoader {
  /// Directori arrel on s'emmagatzemen els fitxers PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Utilitza `dir` com a directori arrel dels certificats.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Ruta del fitxer corresponent a l'hoste `host` i a l'extensió.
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
    // Si el fitxer ja no existeix, es considera que l'esborrament s'ha completat; els altres errors es deixen a càrrec de la memòria cau.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Si el fitxer ja no existeix, es considera que l'esborrament s'ha completat.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Executa un future que queda disponible immediatament fins que es completa.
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
  // Si l'hoste no existeix al directori, la càrrega retorna `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // La notificació de caducitat esborra els certificats i les claus privades que la memòria cau havia carregat per a aquest hoste.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
