[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![انگلیسی](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![چینی ساده‌شده](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

قرارداد بارگذاری گواهی‌نامه میان کش پویای گواهی‌نامه و ذخیره‌سازی زیربنایی.

این crate تعریف می‌کند که کش چه چیزی را از ذخیره‌سازی می‌خواهد و پس از منقضی شدن رکورد گواهی‌نامه چه اطلاعاتی را بازمی‌گرداند. تنها به کتابخانهٔ استاندارد وابسته است و سازنده‌های پایگاه داده، Redis، S3 یا ACME می‌توانند بدون وارد کردن پشتهٔ TLS یا زمان‌اجرای hio این قرارداد را پیاده‌سازی کنند.

## انواع

- `CertBundle` زنجیرهٔ رمزگذاری‌شدهٔ گواهی‌نامه و کلید خصوصی را دربر می‌گیرد و می‌توان آن را با متن PEM یا هر مورد یک گواهی‌نامهٔ DER ساخت؛ `with_scope` میزبان‌های پوشش‌داده‌شده توسط گواهی‌نامه را مشخص می‌کند.
- `Exact` در `CertScope` میزبان دقیقِ درخواستی را نشان می‌دهد، `Wildcard` تمام زیردامنه‌های یک‌سطحی زیر دامنهٔ عمومیِ استنتاج‌شده از درخواست را نشان می‌دهد، و `Default` هر میزبانی را شامل می‌شود، از جمله کلاینت‌هایی که SNI ارسال نکرده‌اند.
- `ExpiredCert` میزبانِ بارگذاری‌شدهٔ گواهی‌نامهٔ منقضی‌شده، لحظهٔ `not_after` و خلاصهٔ SHA-256ِ DER گواهی‌نامهٔ برگ را بازمی‌گرداند؛ ذخیره‌سازی می‌تواند بر این اساس به‌صورت مشروط حذف کند، بدون آنکه گواهی‌نامهٔ تازه‌تمدیدشدهٔ هستهٔ دیگر را به‌اشتباه حذف نماید.
- `CertLoader` گواهی‌نامه‌ها را بر اساس میزبان اختیاری بارگذاری و گواهی‌نامه‌های منقضی‌شده را حذف می‌کند؛ هر دو روش یک future بومی بدون قید `Send` بازمی‌گردانند که با زمان‌اجرای هر-هسته‌بر-رشته سازگار است.

نتیجهٔ خالی پاسخی صریحاً منفی است و برای مدت کوتاهی کش می‌شود؛ خطاها شکست‌های لحظه‌ای هستند و زودتر مجدداً تلاش می‌شوند.

## استفاده

نمونهٔ زیر متناظر با `examples/file_loader.rs` است.

```rust
//! بارگذاری یک گواهی‌نامه و کلید خصوصی از دایرکتوری‌ای که نام میزبان دارد.
//!
//! سازنده، دو فراخوانی موردنیاز برای ذخیره‌سازی را نشان می‌دهد: در صورت ناکامی کش، خواندن `<host>.crt` و
//! `<host>.key`، و در صورت منقضی شدن گواهی‌نامهٔ کش‌شده، حذف این دو فایل. futureهای این‌جا بدون نیاز به زمان‌اجرا
//! قابل تکمیل‌اند و نمونه با یک حلقهٔ نظارتیِ کمینه آن‌ها را اجرا می‌کند.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ذخیره‌سازی گواهی‌نامه در دایرکتوری‌ای که کلید آن نام میزبان است.
struct FileLoader {
  /// دایرکتوری ریشه که فایل‌های PEM را نگه می‌دارد.
  dir: PathBuf,
}

impl FileLoader {
  /// استفاده از `dir` به‌عنوان دایرکتوری ریشهٔ گواهی‌نامه.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// مسیر فایلِ متناظر با میزبان `host` و پسوند.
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
    // اگر فایل دیگر وجود نداشته باشد، حذف کامل تلقی می‌شود؛ سایر خطاها به کش واگذار می‌شوند.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// اگر فایل دیگر وجود نداشته باشد، حذف کامل تلقی می‌شود.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// اجرای یک futureٔ آماده‌به‌کار تا تکمیل.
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
  // اگر میزبان در دایرکتوری موجود نباشد، بارگذاری `Ok(None)` بازمی‌گرداند.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // گزارش منقضی‌شدن باعث حذف گواهی‌نامه و کلید خصوصی بارگذاری‌شده برای آن میزبان در کش می‌شود.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
