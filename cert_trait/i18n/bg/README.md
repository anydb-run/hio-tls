[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Английски](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Китайски (упростен)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Договор за зареждане на сертификати между динамичния кеш на сертификати и базовото хранилище.

Този crate определя какво кешът изисква от хранилището и какво се връща, когато записът на сертификата изтече. Той разчита единствено на стандартната библиотека; адаптерите за бази данни, Redis, S3 или ACME могат да реализират този договор без да включват TLS стек или изпълнителната среда на hio.

## Типове

- `CertBundle` съдържа кодираната верига от сертификати и частния ключ и може да бъде създадена от PEM текст или по един DER сертификат за всеки елемент; `with_scope` заявява хост името, което сертификатът покрива.
- `Exact` в `CertScope` означава точно заявеният хост, `Wildcard` означава всички еднонивови поддомейни под дивия домейн, изведен от заявката, а `Default` означава произволен хост, включително клиенти, които не са изпратили SNI.
- `ExpiredCert` връща хост името, за което е бил зареден изтеклия сертификат, момента `not_after` и SHA-256 хеша на листния сертификат в DER. Хранилището може да използва тези данни за условно изтриване, без да изтрие нов сертификат, който друго ядро току-що е подновило.
- `CertLoader` зарежда сертификати според опционално зададен хост и изтрива изтеклите сертификати. И двата метода връщат нативни future без ограничението `Send`, съвместими с изпълнителна среда с по едно ядро и по един поток.

Празният резултат е ясен отрицателен отговор и се кешира за кратко; грешките са мимолетни неуспехи и се опитват отново по-рано.

## Използване

Следващият пример съответства на `examples/file_loader.rs`.

```rust
//! Зарежда сертификат и частен ключ от директория, наречена на хост името.
//!
//! Адаптерът показва двата извиквания, които хранилището трябва да реализира: при пропуск в кеша се четат `<host>.crt` и
//! `<host>.key`, а когато кешеният сертификат изтече, тези два файла се изтриват. Тук future-то може да завърши
//! без изпълнителна среда; примерът ги задвижва чрез минимален цикъл на сондиране.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Хранилище на сертификати в директории, чиито имена са хост имена.
struct FileLoader {
  /// Кореновата директория, в която се съхраняват PEM файловете.
  dir: PathBuf,
}

impl FileLoader {
  /// Използва `dir` като коренова директория за сертификатите.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Пътят към файла за хост `host` и съответното разширение.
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
    // Ако файлът вече не съществува, това се приема за завършено изтриване; останалите грешки се оставят на кеша.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ако файлът вече не съществува, това се приема за завършено изтриване.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Задвижва future, готов веднага, до неговото завършване.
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
  // Ако хостът не присъства в директорията, зареждането връща `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // При изтичане се изтриват от кеша сертификатът и частният ключ, заредени за този хост.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
