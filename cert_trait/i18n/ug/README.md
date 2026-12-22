[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ئىنگلىزچە](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ئاددىيلاشتۇرۇلغان خەنزۇچە](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

دېنامىكىلىق گۇۋاھنامە كېشىسى بىلەن تۆۋەن قاتلاملىق ساقلاش ئامبىرى ئارىسىدىكى گۇۋاھنامە يۈكلەش توختامى.

بۇ crate كېشىنىڭ ساقلاشتىن نېمىنى تەلەپ قىلىدىغانلىقىنى ۋە گۇۋاھنامە خاتىرىسى مۇددىتى ئۆتكەندىن كېيىن نېمىنى قايتۇرىدىغانلىقىنى بەلگىلەيدۇ. ئۇ پەقەت ستاندارت كىتابخانىغا تايىنىدۇ؛ سانلىق مەلۇمات ئامبىرى، Redis، S3 ياكى ACME ماسلاشتۇرغۇچلىرى TLS ستېكى ياكى hio يۈرۈش مۇھىتىنى كىرگۈزمەستىنلا بۇ توختامنى ئەمەلگە ئاشۇرالايدۇ.

## تىپلار

- `CertBundle` كودلاشتۇرۇلغان گۇۋاھنامە زەنجىرى ۋە شەخسىي ئاچقۇچنى ئۆز ئىچىگە ئالىدۇ؛ ئۇنى PEM ماتېنى ياكى ھەر بىر تۈرگە بىر DER گۇۋاھنامىسى شەكلىدە قۇرۇشقا بولىدۇ؛ `with_scope` گۇۋاھنامە قاپلايدىغان ئاساسىي نامنى بەلگىلەيدۇ.
- `CertScope` نىڭ `Exact` قىممىتى سورالغان دەل ئاساسىي نامنى، `Wildcard` قىممىتى سوراشتىن كەلگەن ئومۇمىي ساھە ئاستىدىكى بارلىق بىر قاتلاملىق تارماق ساھەلەرنى، `Default` قىممىتى بولسا SNI ئەۋەتمىگەن خېرىدارلارنىمۇ ئۆز ئىچىگە ئالغان ھەر قانداق ئاساسىي نامنى كۆرسىتىدۇ.
- `ExpiredCert` ۋاقىتى ئۆتكەن گۇۋاھنامە يۈكلەنگەن ئاساسىي نام، `not_after` ۋاقتى ۋە يوپۇرماق گۇۋاھنامىنىڭ DER شەكلىدىكى SHA-256 خۇلاسىسىنى قايتۇرىدۇ؛ ساقلىغۇچ بۇ شەرتلەرگە ئاساسەن ئۆچۈرۈشكە بولىدۇ، يەنە بىر يادرودا يېڭىلانغان يېڭى گۇۋاھنامىنى خاتا ئۆچۈرۈۋەتمەيدۇ.
- `CertLoader` تاللانما ئاساسىي نام بويىچە گۇۋاھنامىلەرنى يۈكلەيدۇ ۋە ۋاقىتى ئۆتكەن گۇۋاھنامىلەرنى ئۆچۈرىدۇ؛ ئىككى ئۇسۇلنىڭ ھەر ئىككىسى `Send` چەكلىمىسى يوق تۇغما future نى قايتۇرىدۇ، بۇ يەككە يادرودا يۈرگۈزۈلگەن ۋاقىتقا ماس كېلىدۇ.

بوش نەتىجە ئېنىق رەت قىلىش جاۋابى بولۇپ، قىسقا ۋاقىت ساقلىنىدۇ؛ خاتالىق بولسا دەسلەپكى مەغلۇبىيەت ھېسابلىنىپ، تېخىمۇ بالدۇر قايتا سىنىلىدۇ.

## ئىشلىتىش

تۆۋەندىكى مىسال `examples/file_loader.rs` غا ماس كېلىدۇ.

```rust
//! ئاساسىي نام بويىچە ئاتالغان قۇتۇچتىن بىر گۇۋاھنامە ۋە شەخسىي ئاچقۇچ يۈكلەيدۇ.
//!
//! ماسلاشتۇرغۇچ ساقلىغۇچنىڭ ئەمەلگە ئاشۇرۇشى كېرەك بولغان ئىككى چاقىرىقنى كۆرسىتىدۇ: ساقلىغۇچتا تېپىلمىغاندا `<host>.crt` نى ئوقۇش ۋە
//! `<host>.key` نى ئوقۇش؛ گۇۋاھنامە ۋاقىتى ئۆتكەندە بۇ ئىككى ھۆججەتنى ئۆچۈرۈش. بۇ يەردىكى future نىڭ يۈرۈتۈش مۇھىتىغا ئېھتىياجى يوق،
//! تاماملايدۇ؛ مىسالدا ئەڭ ئاددىي دەۋرىي سۈرۈشتۈرۈش ئايلانمىسى ئارقىلىق ئۇلارنى يۈرۈتىدۇ.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ئاساسىي نامنى ئاچقۇچ قىلغان قۇتۇچتىكى گۇۋاھنامە ساقلىغۇچى.
struct FileLoader {
  /// PEM ھۆججەتلىرى ساقلىنىدىغان ئاساسىي قۇتۇچ.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` نى گۇۋاھنامە ئاساسىي قۇتۇچى قىلىپ ئىشلىتىدۇ.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` ئاساسىي نامى ۋە كېڭەيتىلمىسىگە ماس ھۆججەت يولى.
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
    // ھۆججەت مەۋجۇت بولمىسا، ئۆچۈرۈش پۈتكەن دەپ قارىلىدۇ؛ باشقا خاتالىقلار ساقلىغۇچقا تاپشۇرۇلىدۇ.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ھۆججەت مەۋجۇت بولمىسا، ئۆچۈرۈش پۈتكەن دەپ قارىلىدۇ.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// دەرھال تەييار بولغان future نى پۈتكۈچە يۈرۈتىدۇ.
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
  // قۇتۇچتا بۇ ئاساسىي نام يوق بولسا، يۈكلەش `Ok(None)` قايتۇرىدۇ.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ۋاقىتى ئۆتكەنلىك ھەققىدىكى خەۋەر بۇ ئاساسىي نام ئۈچۈن يۈكلەنگەن گۇۋاھنامە ۋە شەخسىي ئاچقۇچنى ساقلىغۇچتىن ئۆچۈرىدۇ.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
