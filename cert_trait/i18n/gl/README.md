[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inglés](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Chinés simplificado](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Contrato de carga de certificados entre a caché dinámica de certificados e o almacenamento subxacente.

Este crate define o que a caché solicita ao almacenamento e o que este devolve cando expira un rexistro de certificado. Depende unicamente da biblioteca estándar; os adaptadores para bases de datos, Redis, S3 ou ACME poden implementar este contrato sen introducir unha pila TLS nin o tempo de execución de hio.

## Tipos

- `CertBundle` contén unha cadea de certificados codificada e unha clave privada, e pode construírse con texto PEM ou cun certificado DER por cada elemento; `with_scope` declara o nome de host que abarca o certificado.
- En `CertScope`, `Exact` indica o host exacto solicitado, `Wildcard` indica todos os subdominios dun só nivel baixo o dominio xeral deducido da solicitude, e `Default` indica calquera host, incluídos os clientes que non envían SNI.
- `ExpiredCert` devolve o host desde o que se cargou o certificado caducado, o instante `not_after` e o resumo SHA-256 do DER do certificado folla; o almacenamento pode eliminar baixo esta condición sen risco de borrar por erro un certificado novo que outro núcleo acabou de renovar.
- `CertLoader` carga certificados segundo un host opcional e elimina os caducados; ambos os métodos devolven futures nativos sen a restrición `Send`, coherente co tempo de execución de fío por núcleo.

Un resultado baleiro é unha negativa explícita que se garda brevemente na caché; os erros son fallos temporais e reintentarase antes.

## Uso

O seguinte exemplo corresponde a `examples/file_loader.rs`.

```rust
//! Carga un certificado e unha clave privada desde un directorio nomeado segundo o host.
//!
//! O adaptador mostra as dúas chamadas que debe implementar o almacenamento: ao producirse un fallo de caché, leria `<host>.crt` e
//! `<host>.key`; cando o certificado en caché caduca, elimina ambos os ficheiros. Os futures aquí non requiren un tempo de execución para
//! completarse; o exemplo execútaos mediante un bucle de sondeo mínimo.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Almacenamento de certificados por directorio, usando o host como clave.
struct FileLoader {
  /// Directorio raíz onde se gardan os ficheiros PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Usa `dir` como directorio raíz dos certificados.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Ruta do ficheiro correspondente ao host `host` e á extensión.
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
    // Se o ficheiro xa non existe, considérase a eliminación completada; os demais erros déixanse ao tratamento da caché.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Se o ficheiro xa non existe, considérase a eliminación completada.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Executa un future listo de inmediato ata que finalice.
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
  // Se o directorio non contén ese host, a carga devolve `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // A notificación de caducidade elimina da caché o certificado e a clave privada cargados para ese host.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
