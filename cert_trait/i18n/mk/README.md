[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Англиски](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Поедноставен кинески](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Контракт за вчитување сертификати меѓу динамичката кеш-меморија за сертификати и основното складиште.

Овој crate дефинира што кеш-меморијата бара од складиштето и што пријавува откако записот за сертификатот ќе истече. Се потпира само на стандардната библиотека; адаптерите за бази на податоци, Redis, S3 или ACME можат да го реализираат овој договор без да воведуваат TLS-стека или hio-рантајм.

## Типови

- `CertBundle` носи кодиран синџир на сертификати и приватен клуч, а може да се конструира со PEM-текст или со по еден DER-сертификат за секој запис; `with_scope` го наведува главното име што го опфаќа сертификатот.
- `Exact` во `CertScope` означува точно побарано главно име, `Wildcard` означува сите еднонивови поддомени под генеричкото доменско име изведено од побарувањето, а `Default` означува произволно главно име, вклучувајќи и клиенти што не испратиле SNI.
- `ExpiredCert` пријавува главно име на кое бил вчитан истечениот сертификат, моментот `not_after` и SHA-256-хеширањето на DER-записот на листниот сертификат. Складиштето може врз основа на тоа да го избрише сертификатот без погрешно да избрише нов сертификат што друго јадро штотуку го обновило.
- `CertLoader` вчитува сертификати според опционално главно име и ги брише истечените сертификати. Двете методи враќаат нативни future-објекти без ограничување `Send`, во согласност со работата на едно јадро по нишка.

Празниот резултат претставува јасен одричен одговор и се кешира за кратко време; грешките се мигновени неуспеси и се обидуваат повторно порано.

## Употреба

Следниов пример соодветствува на `examples/file_loader.rs`.

```rust
//! Вчитува сертификат и приватен клуч од директориум именуван според главното име.
//!
//! Адаптерот ги прикажува двите повикувања што складиштето треба да ги реализира: при промашување на кеш-меморијата ги чита `<host>.crt` и
//! `<host>.key`, а кога сертификатот во кеш-меморијата ќе истече, ги брише двете датотеки. Овие future-објекти можат да се
//! завршат без рантајм, а примерот ги покрева со минимален циклус на испитување.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Складиште на сертификати во директориуми чии имиња се главни имиња.
struct FileLoader {
  /// Коренски директориум во кој се чуваат PEM-датотеките.
  dir: PathBuf,
}

impl FileLoader {
  /// Користи `dir` како коренски директориум за сертификати.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Патека до датотеката што соодветствува на главното име `host` и екстензијата.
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
    // Ако датотеката веќе не постои, се смета дека бришењето е завршено; другите грешки им се препуштаат на кеш-меморијата.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ако датотеката веќе не постои, се смета дека бришењето е завршено.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Покрева future-објект што е веднаш подготвен до негово завршување.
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
  // Ако главното име не постои во директориумот, вчитувањето враќа `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Пријавата за истек ги брише сертификатот и приватниот клуч што кеш-меморијата ги вчитала за тоа главно име.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
