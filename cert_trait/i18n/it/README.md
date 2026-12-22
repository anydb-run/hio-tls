[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inglese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Cinese semplificato](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Contratto di caricamento dei certificati tra la cache dinamica dei certificati e lo storage sottostante.

Questo crate definisce cosa la cache richiede allo storage e cosa si restituisce quando un record di certificato scade. Dipende esclusivamente dalla libreria standard: gli adattatori per database, Redis, S3 o ACME possono implementare questo contratto senza dover introdurre una pila TLS o il runtime di hio.

## Tipi

- `CertBundle` contiene la catena di certificati codificata e la chiave privata; può essere costruito con testo PEM o con un certificato DER per elemento. `with_scope` dichiara i nomi host coperti dal certificato.
- `Exact` in `CertScope` indica l'host esatto richiesto, `Wildcard` indica tutti i sottodomini di primo livello derivati dal dominio con jolly nella richiesta, `Default` indica qualsiasi host, inclusi i client che non inviano SNI.
- `ExpiredCert` restituisce l'host per cui era stato caricato il certificato scaduto, l'istante `not_after` e il digest SHA-256 del certificato foglia in DER; lo storage può procedere con l'eliminazione condizionata in base a questi dati, evitando di cancellare per errore un certificato appena rinnovato da un altro core.
- `CertLoader` carica i certificati in base a un host opzionale ed elimina i certificati scaduti; entrambi i metodi restituiscono future nativi privi del vincolo `Send`, coerenti con un runtime thread-per-core.

Un risultato vuoto è una risposta negativa esplicita e viene messo in cache per un breve periodo; gli errori sono fallimenti transitori e vengono riprovati prima.

## Utilizzo

L'esempio seguente corrisponde a `examples/file_loader.rs`.

```rust
//! Carica un certificato e una chiave privata da una directory nominata dall'host.
//!
//! L'adattatore mostra le due chiamate che lo storage deve implementare: in caso di cache miss, legge `<host>.crt` e
//! `<host>.key`; quando il certificato in cache scade, elimina entrambi i file. I future qui non richiedono un runtime per
//! completarsi; l'esempio li gestisce con un ciclo di polling minimo.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Storage di certificati in directory, con il nome host come chiave.
struct FileLoader {
  /// Directory radice in cui sono archiviati i file PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Usa `dir` come directory radice dei certificati.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Percorso del file corrispondente all'host `host` e all'estensione.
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
    // Se il file non esiste più, l'eliminazione è considerata completata; gli altri errori vengono gestiti dalla cache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Se il file non esiste più, l'eliminazione è considerata completata.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Esegue un future già pronto fino al completamento.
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
  // Se l'host non è presente nella directory, il caricamento restituisce `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // La notifica di scadenza elimina dalla cache il certificato e la chiave privata caricati per quell'host.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
