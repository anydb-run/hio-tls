[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![סינית פשטתית](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

מטמון דינמי חד־ליבה לתעודות של hio.

מאזין TLS או נקודת קצה QUIC פונה למטמון לפי שם המארח ומבקשת תצורת שרת. שם מארח "קר" מעורר טעינה יחידה בלבד; הטעינה מתבצעת באמצעות `CertLoader` של [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); בקשות מקבילות לאותו שם מארח משתפות את אותה טעינה, ותעודת דומיין כללי מכסה את כל תת־הדומיינים ברמה אחת באותו עותק.

המטמון אינו מחזיק פרימיטיבים חוצי־ליבות: המצב מאוחסן ב־`Rc`, `RefCell` ו־`Cell`. רק התצורה המשותפת שנדרשת על ידי בונת rustls משתמשת ב־`Arc`.

## מאפיינים מרכזיים

- טעינת SNI לפי דרישה: נטענת באמצעות חוזה ה־`CertLoader` האסינכרוני של `hio_cert_trait`. התעודה
- הגנה מפני נקרת תעבורה במקביל: כישלון מטעמון במקביל לאותו שם מארח מגרם לבצוע טעינה אחת בלבד. לכל מארח יש `Notify` אחד המעורר את כל הממתינים; יש הגבלה על גודל טבלת הטעינות הפעילות, ושחרור מקום מעיר את כל הבקשות המתורבות; לכל טעינה יש מוגבלות זמן.
- מטמון שלילי נפרד: חוסר אישור ו־"פג תוקף כבר ברגע ההטעמה" מאוחסנים במטמון למשך דקה; שגיאות רגעיות של המטעין משתמשות בזמן המתנה (backoff) קצר יותר, ו־`remove` אינו נקרא לעולם.
- הסרה ברירת מחדל לפי S3-FIFO: פריטים חדשים נכנסים לתור הקטן, פריטים שמוחזרים לשימוש מקודמים לתור הראשי, וסריקה בלבד אינה מזהמת את התור הראשי; ניתן גם לבחור ב־LRU, כאשר `max_cert_cnt` מגביל את מספר הפריטים למארח.
- לקרוב פג תוקף יש שני מסלולים: התאמה לפריט שעבר את `not_after` מסירה אותו, מודיעה למטעין ומוטענת מחדש פעם אחת; אם גם ההטענה המחודשת מוחזרת אישור פג – מודיעה שוב ונכתבת למטמון השלילי. לכל ליבה קורוטין סריקה אחד המסיר פריטים שפג תוקפם בתוך יום, מדווח על אישורים שכבר פגו, ומנקה פריטים רדומים ומטמון שלילי.
- אישור דומיין כללי מכסה את כל התת־דומיינים ברמה בודדת; הדומיין העליון נפתר בנפרד. אישור תחום ברירת המחדל מגיב לכל מארח, כולל לקוחות שלא שידרו SNI.
- `resolve_tcp` ו-`resolve_quic` משתפים את אותה רשימת רשומות, אך מחזירים תצורות עם רשימות ALPN נפרדות; לפני שהליבות האחרות מפרסמות תעודות מחודשות, ניתן להשתמש ב-`invalidate` כדי לפסול את המארח הזה, את התשובה השלילית שלו ואת רשומת ברירת המחדל המשותפת. רשומת ברירת המחדל משרתת את כל המארחים, ולכן מארחים אחרים המסתמכים עליה יטענו אותה מחדש בפעם הבאה שיבצעו פתרון.
- תוקף אישור עלה נקרא על־ידי קורא DER ב־Rust טהור, התומך ב־`UTCTime` ו־`GeneralizedTime` לפי RFC 5280; טביעת אצבע לאישור עלה משתמשת ב־SHA-256 של graviola.
- באמצעות `ExecClock` קוראים ישירות את שעון הקיר הגס-הדרגה שממיר כרגע המבצע `hio` (אין זמן רצות — חזרה לשעון המערכת), כדי להימנע מקריאות מערכת תכופות במסלולי הידור והסריקה.
- התת-מודולים הציבוריים `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) ו-`client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), המיועדים לשימוש חוזר על-ידי רכיבים מורדים: ניתוח תעודות, תצורת שרת kTLS וכן אימות אמון לקוח באמצעות `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## תצורה

מדיניות התחלה של `CertStoreCfg::new`:

- ברירת המחדל היא `EvictPolicy::S3Fifo`.
- לפריטים מדויקים ולפריטי דומיין כללי יש גבול מספר; ברירת המחדל אינה מפעילה משך חיים לרדומים.
- מספר ההטמעות החיוויות מוגבל, ולכל הטעמה יש תום זמן.
- לתשובות שליליות יש משך חיים; כשלים רגעיים משתמשים במשך חיים קצר יותר, ולשניהם גבול מספר נפרד.
- כמה זמן לפני פג תוקף הסריקה מסירה את הפריט, והמרווח בין סריקות רקע.
- רשימות ALPN עבור TCP ו־QUIC ריקות ברירת מחדל, ויש להגדירן במפורש.

## שימוש

הדוגמה הבאה תואמת את `examples/static_cert.rs`.

```rust
//! מספק באמצעות מטמון את אותו אישור fixture עבור TCP ו־QUIC.
//!
//! תחום ברירת המחדל מגיב הן למארחים בשם והן ללקוחות שלא שידרו SNI,
//! המטמון בונה תצורות שרת TCP ו-QUIC, כשרשימת ALPN נפרדת לכל אחת, במטען בודד.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]

use std::error::Error;

use hio::rt::Runtime;
use hio_cert::{CertStore, CertStoreCfg, StaticCert, SystemClock};
use hio_cert_trait::{CertBundle, CertScope};

fn main() -> Result<(), Box<dyn Error>> {
  let bundle = CertBundle::der(
    vec![hio_fixture::LOCALHOST_CERT_DER.to_vec().into_boxed_slice()],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  )
  .with_scope(CertScope::Default);
  let store = CertStore::new(
    StaticCert::new(bundle),
    SystemClock,
    CertStoreCfg::new()
      .with_alpn_tcp(vec![b"h2".to_vec(), b"http/1.1".to_vec()])
      .with_alpn_quic(vec![b"h3".to_vec()]),
  );

  Runtime::new()?.block_on(async {
    let tcp = store
      .resolve_tcp(Some("localhost"))
      .await
      .expect("tcp configuration");
    let quic = store.resolve_quic(None).await.expect("quic configuration");
    println!(
      "tcp ALPN {:?}, quic ALPN {:?}",
      tcp.alpn_protocols, quic.alpn_protocols
    );
  });
  Ok(())
}
```
