[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Инглиз](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Гадилеткән кытайча](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Динамик сертификат кэшы белән астындагы саклау арасындагы сертификат йөкләү килешүе.

Бу crate кэш саклаудан нәрсә сорарга икәнен һәм сертификат язмасының вакыты үткәч нәрсә кайтаруын билгели. Ул стандарт китапханәгә генә таяна; мәгълүматлар базасы, Redis, S3 яки ACME адаптерлары бу килешүне TLS стекасы яки hio эш вакытын кертеп тормыйча гамәлгә ашыра ала.

## Төрләр

- `CertBundle` кодланган сертификатлар чылбырын һәм шәхси ачкычны үз эченә ала; аны PEM тексты яки һәрберсе аерым DER сертификаты булган элементлардан төзеп була; `with_scope` сертификат каплый торган хост исемен белдерә.
- `CertScope` төрендәге `Exact` соралган төгәл хостны, `Wildcard` соравтан чыгарылган дөйем домен астындагы барлык бер дәрәҗәле субдоменнарны, ә `Default` теләсә нинди хостны, шул исәптән SNI җибәрмәгән клиентларны белдерә.
- `ExpiredCert` вакыты үткән сертификатны йөкләгән хостны, `not_after` мәлен һәм төп сертификат DERының SHA-256 хэшен кайтара; саклау шушы шартлар нигезендә шартлы рәвештә бетерә ала, шул ук вакытта башка ядрода яңа гына яңартылган сертификатны ялгыш бетерми.
- `CertLoader` теләсә нинди хост буенча сертификатларны йөкли һәм вакыты үткәннәрен бетерә; ике ысул да `Send` чикләве булмаган натив future кайтара, бу һәр ядродагы потоклы эш вакытына туры килә.

Буш нәтиҗә — ачык кире җавап, ул кыска вакытка кэшлана; хата исә вакытлы уңышсызлык булып санала һәм иртәрәк кабатлана.

## Куллану

Түбәндәге мисал `examples/file_loader.rs` файлына туры килә.

```rust
//! Хост исеме белән аталган каталогтан бер сертификат белән шәхси ачкычны йөкләү.
//!
//! Адаптер саклау гамәлгә ашырырга тиешле ике чакыруны күрсәтә: кэш эзләве уңышсыз булганда `<host>.crt` һәм
//! `<host>.key` файлларын уку, кэшләнгән сертификатның вакыты үткәч бу ике файлны бетерү. Мондагы future эш вакытын таләп итми,
//! мисалда аларны эшләтү өчен минималь тартып алу циклы кулланыла.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Хост исемнәрен ачкыч итеп кулланучы каталогтагы сертификатлар саклагычы.
struct FileLoader {
  /// PEM файллары урнашкан төп каталог.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` каталогын сертификатларның төп каталогы итеп куллану.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` хосты һәм киңәйтелеше белән бәйле файл юлы.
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
    // Файлның юклыгы аның бетерелгән дип санала; башка хаталар кэшкә тапшырыла.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Файлның юклыгы аның бетерелгән дип санала.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Шунда ук әзер булган futureны тәмамланганчы эшләтү.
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
  // Каталогта бу хост булмаса, йөкләү `Ok(None)` кайтара.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Вакыты үткән сертификат турындагы хәбәр кэшләнгән бу хост өчен йөкләнгән сертификат белән шәхси ачкычны бетерә
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
