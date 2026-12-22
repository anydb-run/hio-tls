[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Англійська](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Китайська (спрощена)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Договір завантаження сертифікатів між динамічним кешем сертифікатів і базовим сховищем.

Цей crate визначає, що кеш запитує у сховища, і що повертається після завершення терміну дії запису про сертифікат. Він залежить лише від стандартної бібліотеки; адаптери для баз даних, Redis, S3 чи ACME можуть реалізувати цей договір без підключення стека TLS або середовища виконання hio.

## Типи

- `CertBundle` містить закодований ланцюжок сертифікатів і закритий ключ; його можна створити з тексту PEM або з окремих сертифікатів DER для кожного елемента; `with_scope` визначає доменні імена хостів, на які поширюється сертифікат.
- `Exact` у `CertScope` означає точний хост із запиту, `Wildcard` — усі однорівневі піддомени в узагальненому домені, виведеному із запиту, а `Default` — будь-який хост, зокрема клієнти, які не надсилають SNI.
- `ExpiredCert` повертає хост, для якого було завантажено прострочений сертифікат, момент `not_after` і дайджест SHA-256 листкового сертифіката у форматі DER; на цій підставі сховище може умовно його видалити, не видаливши випадково новий сертифікат, щойно поновлений іншим ядром.
- `CertLoader` завантажує сертифікати для необов'язкового хоста та видаляє прострочені сертифікати; обидва методи повертають нативні future без обмеження `Send`, узгоджені з моделлю виконання «поток на кожне ядро».

Порожній результат є чіткою відмовою й тимчасово кешується; помилки вважаються тимчасовими невдачами, тому повторні спроби відбуваються раніше.

## Використання

Нижче наведено приклад, що відповідає `examples/file_loader.rs`.

```rust
//! Завантажити сертифікат і закритий ключ із каталогу, названого за іменем хоста.
//!
//! Адаптер демонструє два виклики, які має реалізувати сховище: за промаху кешу воно читає `<host>.crt` та
//! `<host>.key`, а за закінчення терміну дії сертифіката в кеші — видаляє ці два файли. Тутешні future не потребують середовища виконання для
//! завершення, тому в прикладі їх запускає мінімальний цикл опитування.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Сховище сертифікатів у каталозі, ключем якого є ім'я хоста.
struct FileLoader {
  /// Кореневий каталог для зберігання файлів PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Використовувати `dir` як кореневий каталог сертифікатів.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Шлях до файлу для хоста `host` і вказаного розширення.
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
    // Якщо файл уже відсутній, це вважається завершенням видалення
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Якщо файл уже не існує, видалення вважається завершеним.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Полінгує негайно готовий future до завершення.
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
  // Якщо в каталозі немає цього хоста, завантаження повертає `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Прострочений зворотний виклик видаляє з кешу сертифікат та приватний ключ, завантажені для цього хоста.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
