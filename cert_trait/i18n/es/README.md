[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Chino simplificado](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Contrato de carga de certificados entre la caché dinámica de certificados y el almacenamiento subyacente.

Este crate define qué solicita la caché al almacenamiento y qué devuelve cuando un registro de certificado expira. Solo depende de la biblioteca estándar; los adaptadores para bases de datos, Redis, S3 o ACME pueden implementar este contrato sin necesidad de introducir una pila TLS ni el tiempo de ejecución de hio.

## Tipos

- `CertBundle` contiene una cadena de certificados codificada y una clave privada, y puede construirse con texto PEM o con un certificado DER por elemento; `with_scope` declara el nombre de host al que se aplica el certificado.
- En `CertScope`, `Exact` indica el host exacto solicitado, `Wildcard` indica todos los subdominios de un solo nivel bajo el dominio genérico deducido de la solicitud, y `Default` indica cualquier host, incluidos los clientes que no envían SNI.
- `ExpiredCert` devuelve el host que cargó el certificado expirado, el instante `not_after` y el resumen SHA-256 del certificado hoja en DER; el almacenamiento puede eliminarlo basándose en estas condiciones sin borrar por error un certificado nuevo que otro núcleo acabe de renovar.
- `CertLoader` carga certificados según un host opcional y elimina los certificados expirados; ambos métodos devuelven futures nativos sin la restricción `Send`, compatibles con un tiempo de ejecución de un hilo por núcleo.

Un resultado vacío constituye una respuesta negativa explícita y se almacena brevemente en caché; los errores son fallos momentáneos y se reintentan antes.

## Uso

El siguiente ejemplo corresponde a `examples/file_loader.rs`.

```rust
//! Carga un certificado y una clave privada desde un directorio cuyo nombre es el host.
//!
//! El adaptador muestra las dos llamadas que debe implementar el almacenamiento: al producirse un fallo de caché, se lee `<host>.crt` y
//! `<host>.key`; cuando el certificado en caché expira, se eliminan ambos archivos. Los futures aquí no necesitan un tiempo de ejecución para
//! completarse; el ejemplo los ejecuta mediante un bucle de sondeo mínimo.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Almacenamiento de certificados en un directorio indexado por nombre de host.
struct FileLoader {
  /// Directorio raíz donde se almacenan los archivos PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Usa `dir` como directorio raíz de los certificados.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Ruta del archivo correspondiente al host `host` y a la extensión.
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
    // Si el archivo ya no existe, se considera que la eliminación se ha completado; cualquier otro error se deja a cargo de la caché.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Si el archivo ya no existe, se considera que la eliminación se ha completado.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Ejecuta un future listo de inmediato hasta que finalice.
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
  // Si el directorio no contiene dicho host, la carga devuelve `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // La notificación de expiración elimina de la caché el certificado y la clave privada cargados para ese host.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
