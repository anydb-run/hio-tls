[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Англисӣ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Чинии оддӣ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Шартномаи боркунии сертификатҳо байни кэши динамикии сертификатҳо ва захираи поёнӣ.

Ин crate муайян мекунад, ки кэш аз захира чӣ талаб мекунад ва пас аз муҳлатгузаштани сабти сертификат чӣ бармегардонад. Он танҳо ба китобхонаи стандартӣ такя мекунад; адаптерҳои пойгоҳи додаҳо, Redis, S3 ё ACME метавонанд ин шартномаро бе ворид кардани тӯдаи TLS ё муҳити иҷрои hio амалӣ созанд.

## Навъҳо

- `CertBundle` занҷираи рамзгузоришудаи сертификатҳо ва калиди махфиро дар бар мегирад; метавонад бо матни PEM ё ҳар як сертификат дар шакли DER ташкил дода шавад; `with_scope` доменҳои мизбони фарогири сертификатро муайян мекунад.
- `Exact` дар `CertScope` мизбони дақиқи дархостшударо ифода мекунад, `Wildcard` ҳамаи зердоменҳои яксатҳаро дар домени умумие, ки аз дархост бароварда мешавад, ифода мекунад ва `Default` ҳар гуна мизбонро, аз ҷумла муштариёне, ки SNI фиристода накардаанд, дар бар мегирад.
- `ExpiredCert` мизбони боркунишудаи сертификати муҳлатгузашта, лаҳзаи `not_after` ва хулосаи SHA-256-и сертификати варақии DER-ро бармегардонад; захира метавонад бо такя ба ин шартҳо онро ҳазф кунад, бе он ки тасодуфан сертификати нави нав давомнокшудаи ядрои дигарро нест созад.
- `CertLoader` сертификатҳоро мувофиқи мизбони ихтиёрӣ бор мекунад ва сертификатҳои муҳлатгузаштаро ҳазф мекунад; ҳар ду метод future-и аслеро бе маҳдудияти `Send` бармегардонанд, ки бо муҳити иҷрои ҳар як ядрои ришта мувофиқ аст.

Натиҷаи холӣ ҷавоби возеҳи манфӣ буда, муддати кӯтоҳ дар кэш нигоҳ дошта мешавад; хатоҳо нокомии муваққатӣ ба ҳисоб рафта, зудтар такрор мешаванд.

## Истифода

Намунаи зер ба `examples/file_loader.rs` мувофиқат мекунад.

```rust
//! Аз паҳлуе, ки бо номи мизбон номгузорӣ шудааст, як сертификат ва калиди махфиро бор кунед.
//!
//! Адаптер ду талаботи иҷрои захираро нишон медиҳад: ҳангоми нохоҷии кэш файлҳои `<host>.crt` ва
//! `<host>.key`-ро хондан ва ҳангоми муҳлатгузаштани сертификати кэшшуда ин ду файларо ҳазф кардан. future-и ин ҷо бе муҳити иҷро
//! анҷом дода мешавад; дар намуна онҳо бо даври минималии санҷиш идора карда мешаванд.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Захираи сертификатҳо дар паҳлуе, ки калиди он номи мизбон аст.
struct FileLoader {
  /// Паҳлуи реша барои нигоҳ доштани файлҳои PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`-ро ҳамчун паҳлуи решаи сертификатҳо истифода баред.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Роҳи файл барои мизбони `host` ва васеъкунии мувофиқ.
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
    // Агар файл дигар вуҷуд надошта бошад, ҳазф шуданаш тасдиқшуда ҳисоб мешавад; хатоҳои дигар ба кэш супурда мешаванд.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Агар файл дигар вуҷуд надошта бошад, ҳазф шуданаш тасдиқшуда ҳисоб мешавад.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// future-и фавран омодашударо то анҷом идора кунед.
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
  // Агар дар паҳлу ин мизбон вуҷуд надошта бошад, боркунӣ `Ok(None)`-ро бармегардонад.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Баргардондани маълумоти муҳлатгузашта сертификат ва калиди махфии боркунишудаи ин мизбонро аз кэш ҳазф мекунад.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
