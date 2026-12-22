[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Английский](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Китайский](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Договорённость о загрузке сертификатов между динамическим кэшем и базовым хранилищем.

Этот crate определяет, что кэш запрашивает у хранилища и что возвращается после истечения срока действия записи о сертификате. Он зависит только от стандартной библиотеки; адаптеры для баз данных, Redis, S3 или ACME могут реализовать эту договорённость без подключения стека TLS или среды выполнения hio.

## Типы

- `CertBundle` содержит закодированную цепочку сертификатов и приватный ключ; его можно создать из текста в формате PEM или из отдельных сертификатов в формате DER для каждого элемента. Метод `with_scope` указывает хосты, на которые распространяется сертификат.
- В `CertScope` вариант `Exact` означает точный хост из запроса, `Wildcard` — все одноуровневые поддомены в рамках выведенного из запроса домена с подстановочным знаком, а `Default` — любой хост, включая клиентов, не отправивших SNI.
- `ExpiredCert` возвращает хост, для которого был загружен просроченный сертификат, момент `not_after` и SHA-256-хэш листового сертификата в формате DER. На основе этих данных хранилище может удалить сертификат по условию, не удалив по ошибке новый сертификат, только что продлённый другим ядром.
- `CertLoader` загружает сертификаты для указанных хостов и удаляет просроченные сертификаты. Оба метода возвращают нативные future без ограничения `Send`, что соответствует среде выполнения на одно ядро и один поток.

Пустой результат означает однозначный отрицательный ответ и временно сохраняется в кэше; ошибки считаются мгновенными сбоями и приводят к более ранней повторной попытке.

## Использование

Следующий пример соответствует файлу `examples/file_loader.rs`.

```rust
//! Загружает сертификат и приватный ключ из каталога, имя которого соответствует имени хоста.
//!
//! Адаптер демонстрирует два вызова, которые должно реализовать хранилище: при промахе кэша считываются файлы `<host>.crt` и
//! `<host>.key`, а при истечении срока действия сертификата в кэше эти два файла удаляются. Здесь future может
//! завершиться без среды выполнения; в примере для их запуска используется минимальный цикл опроса.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Хранилище сертификатов в каталоге, где ключом служит имя хоста.
struct FileLoader {
  /// Корневой каталог для хранения файлов PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Использует `dir` в качестве корневого каталога сертификатов.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Путь к файлу для хоста `host` и заданного расширения.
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
    // Если файл уже отсутствует, это считается завершённым удалением; остальные ошибки передаются кэшу.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Если файл уже отсутствует, это считается завершённым удалением.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Запускает готовый к выполнению future до его завершения.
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
  // Если в каталоге нет такого хоста, загрузка возвращает `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // При истечении срока действия кэш удаляет загруженные для этого хоста сертификат и приватный ключ.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
