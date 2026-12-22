[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![سادہ چینی](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

متحرک سرٹیفکیٹ کیش اور بنیادی اسٹوریج کے درمیان سرٹیفکیٹ لوڈنگ کا معاہدہ۔

یہ crate متعین کرتا ہے کہ کیش اسٹوریج سے کیا طلب کرتا ہے، اور سرٹیفکیٹ ریکارڈ کی میعاد ختم ہونے کے بعد کیا واپس ملتا ہے۔ یہ صرف اسٹینڈرڈ لائبریری پر منحصر ہے؛ ڈیٹابیس، Redis، S3 یا ACME ایڈاپٹرز اس معاہدے کو نافذ کرنے کے لیے TLS اسٹیک یا hio رن ٹائم درآمد کیے بغیر کام کر سکتے ہیں۔

## اقسام

- `CertBundle` میں انکوڈ شدہ سرٹیفکیٹ چین اور پرائیویٹ کی ہوتی ہے، جسے PEM متن یا ہر سرٹیفکیٹ کے لیے ایک الگ DER فائل سے بنایا جا سکتا ہے؛ `with_scope` اس سرٹیفکیٹ کے زیرِ احاطہ ہوسٹ نامز کو ظاہر کرتا ہے۔
- `CertScope` میں `Exact` درخواست کے عین مطابق ہوسٹ کو ظاہر کرتا ہے، `Wildcard` درخواست سے اخذ کردہ وائلڈ کارڈ ڈومین کے تمام یک سطحی سب ڈومینز کو ظاہر کرتا ہے، اور `Default` کسی بھی ہوسٹ کو ظاہر کرتا ہے، حتیٰ کہ ان کلائنٹس کو بھی جنہوں نے SNI ارسال نہیں کیا۔
- `ExpiredCert` میعاد ختم شدہ سرٹیفکیٹ کے لوڈنگ ہوسٹ، `not_after` وقت اور ایف سرٹیفکیٹ DER کے SHA-256 ڈائجسٹ کی اطلاع دیتا ہے؛ اس بنیاد پر اسٹوریج اسے حذف کر سکتا ہے، بغیر کسی دوسرے کور کے حال ہی میں تجدید کردہ نئے سرٹیفکیٹ کو غلطی سے حذف کیے۔
- `CertLoader` اختیاری ہوسٹ کے مطابق سرٹیفکیٹ لوڈ کرتا ہے اور میعاد ختم شدہ سرٹیفکیٹس حذف کرتا ہے؛ دونوں طریقے `Send` قید کے بغیر مقامی future واپس کرتے ہیں، جو تھریڈ فی کور رن ٹائم کے مطابق ہیں۔

خالی نتیجہ واضح نفی ہے اور اسے مختصر مدت کے لیے کیش کیا جاتا ہے؛ غلطی فوری ناکامی سمجھی جاتی ہے اور اسے زیادہ جلد دوبارہ آزمایا جاتا ہے۔

## استعمال

درج ذیل مثال `examples/file_loader.rs` سے مطابقت رکھتی ہے۔

```rust
//! ہوس
//!
//! ایڈاپٹر اس بات کا مظاہرہ کرتا ہے کہ اسٹوریج کو دو کالز نافذ کرنی ہیں: کیش میس پر `<host>.crt` پڑھنا اور
//! `<host>.key`، اور کیش کردہ سرٹیفکیٹ کی میعاد ختم ہونے پر ان دونوں فائلوں کو حذف کرنا۔ یہاں future کو رن ٹائم کی ضرورت نہیں
//! مکمل ہونے کے لیے، مثال انہیں چلانے کے لیے ایک کم از کم پولنگ لوپ استعمال کرتی ہے۔

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ہوسٹ نام پر کلید بنانے والی ڈائریکٹری بیسڈ سرٹیفکیٹ اسٹوریج۔
struct FileLoader {
  /// PEM فائلوں کے ذخیرے کا روٹ ڈائریکٹری۔
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` کو سرٹیفکیٹ روٹ ڈائریکٹری کے طور پر استعمال کریں۔
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ہوسٹ `host` اور ایکسٹینشن سے مطابقت رکھنے والا فائل پاتھ۔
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
    // اگر فائل پہلے سے موجود نہ ہو تو اسے حذف ہو چکا سمجھا جائے؛ دیگر خرابیاں کیش سنبھالے گی۔
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// اگر فائل پہلے سے موجود نہ ہو تو اسے حذف ہو چکا سمجھا جائے۔
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// فوری طور پر تیار future کو مکمل ہونے تک چلائیں۔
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
  // اگر ڈائریکٹری میں یہ ہوسٹ نہ ملے تو لوڈنگ `Ok(None)` واپس کرتی ہے۔
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // میعاد ختم ہونے کی واپسی اس ہوسٹ کے لیے کیش کردہ سرٹیفکیٹ اور پرائیویٹ کی کو حذف کر دے گی۔
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
