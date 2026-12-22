[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![אנגלית](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![סינית פשוטה](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

הסכם טעינת תעודות בין מטמון התעודות הדינמי לאחסון הבסיסי.

ה־crate הזה מגדיר מה המטמון מבקש מהאחסון ומה הוא מדווח לאחר שהרשומה של התעודה פגה. הוא מסתמך אך ורק על הספרייה הסטנדרטית; מתאמים למסד נתונים, Redis, S3 או ACME יכולים לממש את הסכם זה ללא הצורך להכניס ערימת TLS או את סביבת ההרצה של hio.

## סוגים

- `CertBundle` נושא שרשרת תעודות מקודדת ומפתח פרטי, וניתן לבנותו מטקסט PEM או מתעודה DER לכל רכיב; `with_scope` מגדיר את שם המארח שמכסה התעודה.
- ב־`CertScope`, `Exact` מצין את המארח המדויק שבו בוצעה הבקשה, `Wildcard` מצין את כל תת־הדומיינים ברמה אחת תחת הדומיין הכללי שנגזר מהבקשה, ו`Default` מצין כל מארח, כולל לקוחות שלא שלחו SNI.
- `ExpiredCert` מדווח על המארח שבו נטענה התעודה הפגה, על הרגע `not_after` ועל תקציר ה־SHA-256 של ה־DER של תעודת העלה; האחסון יכול למחוק אותה באופן מותנה, מבלי למחוק בטעות תעודה חדשה שגרעין אחר זה עתה חידש.
- `CertLoader` טוען תעודות לפי מארח אופציונלי וממחק תעודות פגות; שתי השיטות מחזירות פיוצ'רים מקוריים ללא אילוץ `Send`, בהתאם לסביבת ההרצה של thread לכל ליבה.

תוצאה ריקה היא תשובה שלילית מפורשת, והיא נשמרת במטמון לזמן קצר; שגיאה מיוחסת לכישלון רגעי, ולכן תיבדק מחדש בשלב מוקדם יותר.

## שימוש

הדוגמה הבאה תואמת את `examples/file_loader.rs`.

```rust
//! ! טעינת תעודה ומפתח פרטי מספרייה ששמה מבוסס על שם המארח.
//!
//! ! המתאם מציג את שתי הקריאות שהאחסון נדרש לממש: כאשר אין התאמה במטמון, נקרא את `<host>.crt` ואת
//! ! `<host>.key`, וכאשר התעודה במטמון פגה, נמחק את שני הקבצים האלה. הפיוצ'רים כאן אינם דורשים סביבת הרצה
//! ! כדי להשלים את עצמם, והדוגמה מפעילה אותם באמצעות לולאת סקירה מינימלית.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// אחסון תעודות בספריה, שבה המפתח הוא שם המארח.
struct FileLoader {
  /// הספרייה השורשית שבה מאוחסנים קבצי PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// שימוש ב־`dir` כספריית השורש של התעודות.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// נתיב הקובץ המתאים למארח `host` ולסיומת.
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
    // אם הקובץ כבר אינו קיים, נחשיב זאת כהשלמת המחיקה; שגיאות אחרות יועברו למטמון לטיפול.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// אם הקובץ כבר אינו קיים, נחשיב זאת כהשלמת המחיקה.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// הפעלת פיוצ'ר המוכן מיד עד השלמתו.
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
  // כאשר המארח אינו קיים בספריה, הטעינה מחזירה `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // דיווח על פקיעה ימחק את התעודה ואת המפתח הפרטי שהוטענו למארח הזה במטמון.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
