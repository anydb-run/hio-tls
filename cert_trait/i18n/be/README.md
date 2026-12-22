[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Кітайская](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Кантракт загрузкі сертыфікатаў паміж дынамічным кэшам сертыфікатаў і базавым сховішчам.

Гэты crate вызначае, што кэш запатрабуе ад сховішча, і што паведаміць пасля пратэрміновання запісу сертыфіката. Ён залежыць толькі ад стандартнай бібліятэкі, таму адаптары для баз даных, Redis, S3 або ACME могуць рэалізаваць гэты кантракт без падключэння TLS-стэка або часу выканання hio.

## Тыпы

- `CertBundle` змяшчае закадаваны ланцужок сертыфікатаў і закрыты ключ; яго можна стварыць з тэксту PEM або з асобнага сертыфіката DER для кожнага элемента. `with_scope` задае імя хоста, на які распаўсюджваецца дзеянне сертыфіката.
- У `CertScope` значэнне `Exact` абазначае дакладна запатрабаваны хост, `Wildcard` — усе аднаўзроўневыя паддамены ў джокерным дамене, атрыманым з запатрабавання, а `Default` — любы хост, у тым ліку для кліентаў, якія не пераслалі SNI.
- `ExpiredCert` паведамляе хост, для якога загружаны пратэрмінаваны сертыфікат, момант `not_after` і SHA-256-хэш ліставага сертыфіката ў DER; сховішча можа на падставе гэтых звестак умовна выдаліць запіс, не зачыніўшы выпадкова новы сертыфікат, толькі што абноўлены іншым ядром.
- `CertLoader` загружае сертыфікат для апцыянальнага хоста і выдаляе пратэрмінаваныя сертыфікаты. Абодва метады вяртаюць звычайны future без абмежавання `Send`, што адпавядае патоку на кожнае ядро.

Пусты вынік — выразны адмоўны адказ, які ненадоўга закашыровецца; памылкі лічацца імгненнымі збоямі, якія паўторваюцца раней.

## Выкарыстанне

Наступны прыклад адпавядае `examples/file_loader.rs`.

```rust
//! Загружае сертыфікат і закрыты ключ з каталога, названага іменем хоста.
//!
//! Адаптар дэманструе два выклікі, якія павінна рэалізаваць сховішча: пры правале кэша — чытаць `<host>.crt` і
//! `<host>.key`, а пратэрмінаванасць закашаванага сертыфіката — выдаляць гэтыя два файлы. Туташнія future могуць
//! завяршыцца без часу выканання, таму ў прыкладзе іх запуску выкарыстоўваецца мінімальны цыкл апытання.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Сховішча сертыфікатаў у каталогах, ключамі для якіх з'яўляюцца імёны хостаў.
struct FileLoader {
  /// Караневы каталог для файлаў PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Выкарыстоўвае `dir` як караневы каталог сертыфікатаў.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Шлях да файла для хоста `host` і пашырэння.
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
    // Калі файла ўжо няма, лічыцца, што выдаленне завершана; астатнія памылкі перадаюцца кэшу.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Калі файла ўжо няма, лічыцца, што выдаленне завершана.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Запускае future, які гатовы да выканання імгненна, да яго завяршэння.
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
  // Калі ў каталозе няма такога хоста, загрузка вяртае `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Паведамленне пра пратэрмінаванне выдаляе з кэшу сертыфікат і закрыты ключ, загружаныя для гэтага хоста.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
