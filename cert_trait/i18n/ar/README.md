[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![الإنجليزية](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![الصينية المبسطة](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

عقد تحميل الشهادات بين ذاكرة التخزين المؤقت الديناميكية للشهادات والتخزين الأساسي.

تحدّد هذه الحزمة ما تطلبه ذاكرة التخزين المؤقت من التخزين، وما يُعاد بعد انتهاء صلاحية سجلات الشهادات. إنها تعتمد فقط على المكتبة القياسية، فلا تحتاج محوِّلات قواعد البيانات أو Redis أو S3 أو ACME إلى تضمين مكدس TLS أو وقت تشغيل hio لتنفيذ هذا العقد.

## الأنواع

- يحمل `CertBundle` سلسلة شهادات مشفَّرة ومفتاحًا خاصًا، ويمكن إنشاؤه بنص PEM أو بشهادة DER لكل عنصر؛ ويحدّد `with_scope` أسماء المضيفات التي تغطيها الشهادة.
- في `CertScope` يمثّل `Exact` المضيف المحدَّد المطلوب، ويمثّل `Wildcard` جميع النطاقات الفرعية ذات المستوى الواحد ضمن النطاق البردي المستنتج من الطلب، ويمثّل `Default` أيّ مضيف، بما في ذلك العملاء الذين لم يرسلوا SNI.
- يُعيد `ExpiredCert` المضيف الذي حُمِّلت منه الشهادة المنتهية، ولحظة `not_after`، وملخَّص SHA-256 لشهادة الورقية بصيغة DER؛ ويمكن للتخزين حذفها مشروطًا بذلك دون أن يحذف بالخطأ شهادةً جديدةً جَدَّدتها نواةٌ أخرى للتو.
- يحمِّل `CertLoader` الشهادات وفق مضيفٍ اختياري ويحذف الشهادات المنتهية؛ وتعيد الطريقتان مستقبلًا أصليًا من دون قيد `Send`، بما يتوافق مع وقت تشغيل خيط لكل نواة.

النتيجة الفارغة إجابةٌ سلبية صريحة تُخزَّن مؤقتًا لوقتٍ قصير؛ أمّا الخطأ فهو فشلٌ لحظي يُعاد في وقتٍ أبكر.

## الاستخدام

يتوافق المثال التالي مع `examples/file_loader.rs`.

```rust
//! يحمِّل شهادةً ومفتاحًا خاصًا من دليلٍ مسمّى باسم المضيف.
//!
//! يُظهر المحوِّل الاستدعاءين اللذين يجب أن ينفذهما التخزين: عند عدم وجود ما في ذاكرة التخزين المؤقت، يقرأ `<host>.crt` و
//! `<host>.key`؛ وعند انتهاء صلاحية الشهادة المخزَّنة مؤقتًا، يحذف هذين الملفَّين. ولا يحتاج المستقبل هنا إلى وقت تشغيل
//! لإكماله، ويستخدم المثال حلقةَ استطلاعٍ دنيا لتشغيلهما.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// تخزين شهادات قائم على دليلٍ يُستخدم فيه اسم المضيف كمفتاح.
struct FileLoader {
  /// الدليل الجذر الذي تُخزَّن فيه ملفات PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// استخدام `dir` كدليلٍ جذر للشهادات.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// مسار الملف المقابل للمضيف `host` والامتداد.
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
    // يُعتبر عدم وجود الملف إنجازًا للحذف؛ وتُترك الأخطاء الأخرى لذاكرة التخزين المؤقت.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// يُعتبر عدم وجود الملف إنجازًا للحذف.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// تشغيل مستقبلٍ جاهزٍ فورًا حتى يكتمل.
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
  // عندما لا يوجد هذا المضيف في الدليل، تُرجع عملية التحميل `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // يؤدي الإبلاغ عن انتهاء الصلاحية إلى حذف الشهادة والمفتاح الخاص المحمَّلين لهذا المضيف من ذاكرة التخزين المؤقت.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
