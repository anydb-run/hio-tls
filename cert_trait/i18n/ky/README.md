[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Жөнөкөй кытайча](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Динамикалык сертификат кэштери менен негизги сактагычтын ортосундагы сертификаттарды жүктөө келишими.

Бул crate кэштин сактагычтан эмнени сураарын жана сертификат жазуусунун мөөнөтү өткөндөн кийин эмнени кайтарарын аныктайт. Ал стандарттык китепканага гана таянат; маалыматтар базасы, Redis, S3 же ACME адаптерлери бул келишимди TLS стекин же hio иштетүү чөйрөсүн киргизбестен ишке ашыра алат.

## Түрлөр

- `CertBundle` коддоштурулган сертификат чынжырын жана жеке ачкычты камтыйт; PEM текстинен же ар бир элементте бирден DER сертификаты болгон файлдардан түзүүгө болот; `with_scope` сертификаттын камтыган мейкин аттарын белгилейт.
- `CertScope` түрүнүн `Exact` варианты суранмадагы так мейкинди, `Wildcard` варианты суранмадан чыгарылган жалпы домендин бардык бир деңгээлдүү субдомендерин, ал эми `Default` варианты SNI жөнөтпөгөн кардарларды дагы кошкондо каалаган мейкинди билдирет.
- `ExpiredCert` мөөнөтү өткөн сертификаты жүктөгөн мейкинди, `not_after` учурун жана жалбырак сертификатынын DER формасынын SHA-256 хэшин кайтарат; сактагыч ушул шарттар боюнча шарттуу өчүрүү жасай алат жана башка өзөк жаңырткан жаңы сертификат кокусунан өчүрүлбөйт.
- `CertLoader` тандоо боюнча мейкин атка жараша сертификаттарды жүктөп, мөөнөтү өткөндөрүн өчүрөт; эки ыкманын тең `Send` чектөөсү жок нативдүү future кайтарат, бул ар бир өзөккө бир нити иштетүү чөйрөсүнө шайкеш келет.

Бош натыйжа — так терс жооп, ал кыска убакытка кэштелет; ката болсо — убактылуу ийгиликсиздик, эртерээк кайра аракет кылынат.

## Колдонуу

Төмөнкү мисал `examples/file_loader.rs` файлына туура келет.

```rust
//! Мейкин атка ылайык аталган каталогдон бир сертификат менен жеке ачкычты жүктөө.
//!
//! Адаптер сактагыч ишке ашырышы керек болгон эки чакырууну көрсөтөт: кэште жок болгондо `<host>.crt` жана
//! `<host>.key` файлдарын окуу; кэштеги сертификаттын мөөнөтү өткөндө бул эки файлды өчүрүү. Бул жердеги future иштетүү чөйрөсүз да
//! аткарылат, мисалда аларды иштетүү үчүн минималдуу опрос цикли колдонулат.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Мейкин аттарды ачкыч катары колдонгон каталогдук сертификат сактагычы.
struct FileLoader {
  /// PEM файлдары сакталуучу түпкү каталог.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` сертификаттардын түпкү каталогу катары колдонулат.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` мейкини жана кеңейтүүсү боюнча файлдын жолу.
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
    // Файлдын жок болушу өчүрүү аяктады деп эсептелет; башка каталар кэшке өткөрүлөт.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Файлдын жок болушу өчүрүү аяктады деп эсептелет.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Дароо даяр болгон future'ту аяктаганга чейин иштетүү.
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
  // Каталогдо бул мейкин жок болсо, жүктөө `Ok(None)` кайтарат.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Мөөнөтү өткөн сертификат тууралуу маалымат кэштеги ошол мейкин үчүн жүктөлгөн сертификат менен жеке ачкычты өчүрөт.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
