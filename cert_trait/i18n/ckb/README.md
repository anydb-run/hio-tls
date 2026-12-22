[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ئینگلیزی](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![چینی سادە](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

پەیمانی بارکردنی بڕوانامە لەنێوان کاشی دینامیکیی بڕوانامە و هەڵگرتنی بنەڕەتی.

ئەم crateـە دیاری دەکات کاش چی لە هەڵگرتن داوا بکات، و دوای کۆتاییهاتنی ماوەی تۆمارەکانی بڕوانامە چی بگەڕێنێتەوە. پشت بە کتێبخانەی ستاندارد دەبەستێت؛ ئادەپتەرەکانی داتابەیس، Redis، S3 یان ACME دەتوانن ئەم پەیمانە جێبەجێ بکەن بەبێ ئەوەی پێویستیان بە کۆمەڵەی TLS یان ڕان‌تایمی hio بێت.

## جۆرەکان

- `CertBundle` زنجیرەی بڕوانامەی کۆدکراو و کلیلە تایبەتەکە لەگەڵ خۆی هێنایە؛ دەتوانرێت بە دەقی PEM یان بە بڕوانامەیەکی DER بۆ هەر کەسێک دروست بکرێت؛ `with_scope` ناوی میوانی داپۆشراو لەلایەن بڕوانامەکە دیاری دەکات.
- `Exact`ـی `CertScope` ناوی میوانی وردی داواکراوە نوێنەرایەتی دەکات، `Wildcard` هەموو ژێرناوە یەک‌پلەییەکانی دامەینە گشتییەکەی بەرهەمهاتوو لە داواکارییەکە، و `Default` هەر ناوی میوانێک، لەوانە کڕیارێک کە SNIـی نەناردووە.
- `ExpiredCert` ناوی میوانی بارکراو بۆ بڕوانامەی کۆتاییهاتوو، کاتی `not_after` و هەڵپێچانی SHA-256ـی DERـی بڕوانامەی گەڵایی دەگەڕێنێتەوە؛ هەڵگرتن دەتوانێت بەپێی ئەم مەرجانە بڕوانامەکە بسڕێتەوە، بەبێ ئەوەی بە هەڵە بڕوانامەیەکی نوێی تازە نوێکراوەی ناوکییەکی دیکە بسڕێتەوە.
- `CertLoader` بڕوانامەکان بەپێی ناوی میوانی هەڵبژێردراو بار دەکات و بڕوانامە کۆتاییهاتووەکان دەسڕێتەوە؛ هەردوو ڕێبازەکە futureـی سروشتی بێ سنووری `Send` دەگەڕێنەوە، کە لەگەڵ ڕان‌تایمی هەرناوکییەکی تێلەدایک دەگونجێت.

ئەنجامی بەتاڵ وەڵامێکی ڕوونی ڕەتکردنەوەیە و بۆ ماوەیەکی کورت لە کاشدا هەڵدەگیرێت؛ هەڵەش شکستێکی کاتییە و زووتر دووبارە هەوڵ دەدرێت.

## بەکارهێنان

نموونەی خوارەوە هاوتای `examples/file_loader.rs`ـە.

```rust
//! لە دایرێکتۆرییەک بە ناوی میوانەوە بڕوانامە و کلیلێکی تایبەت بار بکە.
//!
//! ئادەپتەرەکە ئەو دوو بانگکردنە پیشان دەدات کە هەڵگرتن پێویستیان جێبەجێ بکات: کاتێک کاش ناکەوێت، `<host>.crt` و
//! `<host>.key` بخوێنەوە؛ کاتێک بڕوانامەی کاش کۆتاییهاتووە، ئەم دوو فایلە بسڕەوە. futureـەکانی لێرە بێ ڕان‌تایم
//! دەتوانن تەواو ببن؛ نموونەکە بە بازنەیەکی کەمترین پۆڵینگ ئەوان بەڕێوە دەبات.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// هەڵگرتنی بڕوانامە بە دایرێکتۆرییەک کە ناوی میوان وەک کلیل بەکاردەهێنێت.
struct FileLoader {
  /// دایرێکتۆریی ڕەگی هەڵگرتنی فایلەکانی PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` وەک دایرێکتۆریی ڕەگی بڕوانامە بەکاربهێنە.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ڕێڕەوی فایل بۆ ناوی میوان `host` و درێژەی دیاریکراو.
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
    // کاتێک فایلەکە چیتر بوونی نەبێت، پاککردنەوە تەواو دادەنرێت؛ هەڵەکانی دیکە بۆ کاش دەنێردرێن.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// کاتێک فایلەکە چیتر بوونی نەبێت، پاککردنەوە تەواو دادەنرێت.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// futureـێکی ئامادەبەدەست‌بەجێ تا تەواوبوون بەڕێوە ببە.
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
  // کاتێک میوانەکە لە دایرێکتۆرییەکەدا نییە، بارکردن `Ok(None)` دەگەڕێنێتەوە.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ڕاپۆرتی کۆتاییهاتن بڕوانامە و کلیلە تایبەتەکەی بارکراو بۆ ئەو میوانە لە کاش دەسڕێتەوە.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
