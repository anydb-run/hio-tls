[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![енглески](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![поједностављени кинески](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Уговор о учитавању сертификата између динамичког кеширања сертификата и основног система за складиштење.

Овај crate дефинише шта кеширање захтева од складишта и шта се враћа након истека записа сертификата. Ослања се искључиво на стандардну библиотеку, па адаптери за базе података, Redis, S3 или ACME могу да испуне овај уговор без увођења TLS стека или hio runtime-а.

## Типови

- `CertBundle` носи кодиран ланац сертификата и приватни кључ, а може се конструисати из PEM текста или од једне DER сертификате по елементу; `with_scope` задаје доменске називе које сертификат покрива.
- У `CertScope`, `Exact` означава тачно захтевани домен, `Wildcard` све једнонивојне поддомене под изведеним генеричким доменом из захтева, а `Default` било који домен, укључујући клијенте који нису послали SNI.
- `ExpiredCert` враћа домен на којем је сертификат учитан, тренутак `not_after` и SHA-256 хеш листе DER-а листовног сертификата, па складиште на основу тога може условно да обрише, а да случајно не обрише нови сертификат који је друго језгро управо обновило.
- `CertLoader` учитава сертификате за изабрани домен и брише истеке сертификате, а обе методе враћају изворне future без ограничења `Send`, у складу са runtime-ом у ком свако језгро има сопствену нит.

Празан резултат представља јасан одричан одговор и накратко се кешира; грешке су тренутни неуспеси и поново се покушавају раније.

## Употреба

Следећи пример одговара датотеци `examples/file_loader.rs`.

```rust
//! Учитава сертификат и приватни кључ из директоријума чије је име назив домена.
//!
//! Адаптер приказује два позива која складиште мора да реализује: када кеширање не погоди, чита `<host>.crt` и
//! `<host>.key`, а када сертификат у кеширу истекне, брише ове две датотеке. Овде је future могуће
//! завршити без runtime-а, па их пример покреће помоћу минималног циклуса упитивања.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Складиште сертификата у директоријуму, са називом домена као кључем.
struct FileLoader {
  /// Коренски директоријум у којем се чувају PEM датотеке.
  dir: PathBuf,
}

impl FileLoader {
  /// Користи `dir` као коренски директоријум за сертификате.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Путања до датотеке за домен `host` и одговарајуће екстензије.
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
    // Ако датотека више не постоји, сматра се да је брисање завршено; остале грешке препушта се кеширању.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ако датотека више не постоји, сматра се да је брисање завршено.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Покреће future који је одмах спреман све док се не заврши.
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
  // Ако домен не постоји у директоријуму, учитавање враћа `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Извештај о истеку брише сертификат и приватни кључ које је кеширање учитало за тај домен.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
