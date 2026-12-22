# hio_tls

שכבת ה-TLS של hio. היא מריצה ישירות את מכונת המצבים ללא זיכרון ביניים של [rustls](https://docs.rs/rustls), ופועלת על כל זרם המקיים `AsyncReadRentVec + AsyncWriteRentVec`, כך שלא נדרש שוב ממשק קלט/פלט קבוע של 16 KB לכל חיבור.

טקסט מוצפן נקרא לתוך בלוק ממאגר החוצצים ומועבר במקומו ל-rustls לעיבוד, והטקסט הגלוי שפוענח נכתב ישירות לחוצץ של הקורא; כל בלוק מוחזר למאגר מיד כשהוא מוצה. חיבורי keep-alive בטלים אינם תופסים אף בלוק חציצה, ומכונת המצבים במרחב המשתמש תופסת כ-1.2 KB.

התכונה אינה מופעלת בברירת מחדל. ב-Linux, לאחר הפעלת `ktls`, עם השלמת החפיפה מועברים מפתחות הקריאה והכתיבה לגרעין: הגנת הרשומות עוברת לסקטה, זיכרון ה-TLS במרחב המשתמש יורד ל-0, ומנגנוני שליחה ללא העתקה כגון `send_file` יכולים לפעול ישירות על החיבור המוצפן. `ktls_compiled()` מדווחת בזמן התרגום אם הבנייה הנוכחית כוללת יכולת זו, ללא בדיקת הגרעין.

## הערכת ביצועים

${ ./bench.md }

## תכונות עיקריות

- מכונת מצבים ללא חציצה: החיבור שומר רק את המצב ואת טבלת המפתחות של rustls, ללא חציצה כפולה של רשומות שיכולה לגדול.
- אפס תפיסה במצב בטלה: חלון הטקסט המוצפן (`rx_buf`) והטקסט הגלוי הזמני (`PlainBuf`) הם שני בלוקים עצמאיים המוקצים לפי דרישה. כל אחד מהם מוחזר מיד ל-`BufPool` כשהוא מתרוקן או בטל, ו-`live_block_cnt` חוזר ל-0; חלון הטקסט המוצפן מתחיל מ-4 KB וגדל לפי הצורך.
- קריאה וכתיבה זורמות ברמת רשומה: כל קריאה מעבדת רשומה אחת; כתיבה עם בופר גדול מתחלקת אוטומטית למספר רשומות ונשלחת במחזור אחד בתוך אותה קריאה, עד 64 KB. הטקסט המוצפן המאוחד נכתב כבלוק מאגד אחד באמצעות `write_all` אחת, ואילו שאריות הטקסט הפשוט מבופר קטן נשמרות זמנית לקריאה הבאה; גם כאשר חלון השמירה הזמנית מתמלא, הרשומות שכבר פוענחו בתוך rustls נותרות לקריאה הבאה ואינן ממתינות להעברה.
- סגירה חלקית נקייה: בנתיב מרחב המשתמש, `shutdown` שולח תחילה `close_notify` ולאחר מכן סוגר את כיוון הכתיבה של השכבה התחתונה; לאחר שהצד השני נסגר, הקריאה מחזירה 0, וקיטוע מדווח כ-`UnexpectedEof`.
- העמסת יתר לגרעין: בתכונת `ktls`, `AsKtlsFd` של התעבורה מדווח על `ktls_supported()` ועל המתאר הישיר; לאחר השלמת החפיפה וללא נתונים נותרים, המפתח מועבר ל-`install_ktls` של המנהל, שמותקן את kTLS. אם התעבורה או הגרעין אינם תומכים בכך, המערכת נשארת באופן שקוף במרחב המשתמש. ה-crate הזה אינו תלוי ישירות ב-`hio_linux_sys`.
- העברה שקופה ונישול גמור: `TlsStream` מעביר את `AsDriverSock`, ו-`hio_fs::send_file` יכול לכתוב ישירות על זרם ה-TLS; ה-crate הזה אינו כרוך ישירות בתכונת הפיקוח המאוחד במצב מנוחה, והקורא יכול במצב מנוחה להחזיר באמצעות `into_parts` / `from_parts` את `TcpStream` ואת `TlsState` התחתונים ולמסור אותם לניהול `hio_tcp::idle::IdleTcpSet`.
- משא ומתן ALPN: `alpn_protocol` מחזיר את פרוטוקול היישום שנבחר בחפיפה; אחסון צפוף של 16 בתים מציג פרוטוקולים נפוצים ופרוטוקולים מותאמים שאורכם אינו עולה על 14 בתים, ופרוטוקולים ארוכים יותר מועברים אוטומטית לאחסון דק, בעוד ש-`TlsStream`, `TlsSplit` ו-`TlsState` נשמרים במלואם גם לאחר העמסת יתר לגרעין.
- שמירה על אמינות השגיאות: `TlsError::Io` נושא ישירות את `hio_trait::IoError`; סוגי השגיאות התחתונים והקודים המקוריים אינם אובדים בעת ההמרה ל-`io::Error`, וההמרה אינה מקצה זיכרון.
- פירוק דו-כיווני: `into_split_with` מחלקת את החיבור ל-`TlsReadHalf` ול-`TlsWriteHalf` לפי הסגירה שהקורא מספק; שניהם מופנים ל-`TlsSplit<R, W>`, משתפים את אותו מצב TLS, וכל כיוון מקבל נעילת ליבה יחידה, כך שקריאה וכתיבה יכולות להתקדם בו-זמנית. `TlsSplit` מספקת את `is_ktls_offloaded`, `user_tls_size` ו-`alpn_protocol`.

## הסמנטיקה לאחר ההעברה לליבה

לאחר שהגנת הרשומות מועברת לליבה, מרחב המשתמש אינו מנתח יותר אף רשומת TLS, ומכך נובעים שלושה הבדלים:

- מסלול kTLS של Linux מזהה וצורך את התראה ה-TLS `close_notify` באורך 2 בתים; הוא ממיר באופן נקי את `EIO` הנוצרת מסגירה תקינה של הצד השני ל-EOF `Ok(0)` תוך שמירה על שאר ה-`EIO` האמיתיים. רשומות בקרה אחרות שלא טופלו (כגון `NewSessionTicket` של TLS 1.3) עדיין נחשפות דרך `EIO`. אם שרת לאחר העמסת יתר והצד השני קורא באמצעות `recv`/`read` רגילים, יש להגדיר `send_tls13_tickets = 0`.
- הליבה אינה יכולה לשלוח `close_notify` מיוזמתה, ולכן `shutdown` לאחר ההעברה מבצע רק סגירה חלקית של TCP.
- KeyUpdate ומטמון כרטיסי המושב משוחררים יחד עם מכונת המצבים במרחב המשתמש. הגרעין מפענח את הרשומות, ולכן `KeyUpdate` ו-`NewSessionTicket` אינם חוזרים למרחב המשתמש, וגם אין ל-kTLS ממשק להתקנת מפתחות חדשים. לפיכך, חיבור לאחר העמסת יתר אינו עוקב אחר `KeyUpdate` ואינו עוקב אחר גבול הסודיות של מערך הצפנים; חיבורים ארוכי טווח צריכים להיבנות מחדש לפני הגעה לגבול, או להישאר ב-TLS במרחב המשתמש.

## סידור הקבצים

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ו-`KtlsState`. מחולק לפי אחריות ל-`connector.rs` (נקודות הכניסה של הלקוח והשרת), `state.rs` (מכונת מצבים וחלון רשומות), `record/` (הצפנה ופענוח רשומות: `mod.rs` הפצה, `decrypt.rs` פענוח, `encrypt.rs` הצפנה), `drive.rs` (מנהל התעבורה), `rw.rs` (העברת קריאה וכתיבה), `handshake.rs` (חפיפה, רענון וסגירה), `split.rs` (`TlsSplit` וחצאי הקריאה והכתיבה), `sni.rs` (סריקה הדרגתית של ClientHello SNI ומנתח פרוסות), `ktls.rs` (העמסת יתר לגרעין), `idle.rs` (`TlsState` ונקודות כניסה לפירוק/הרכבה).
- `src/ktls.rs`: המרה ב-Rust טהורה של מפתחות התעבורה ל-`KtlsKey`; זיהוי העמסה והתקנה בסקטה שייכים לאיגרת התעבורה של `AsKtlsFd`, וה-crate הזה אינו מוסיף שמות לחבילות פלטפורמה.
- `src/error.rs`: `TlsError` וההמרה ל-`io::Error`; וריאנט `Io` שומר על `hio_trait::IoError` כפי שהוא.
- `examples/tls_echo.rs`: הדגמה מלאה של חפיפה, החזרה וסגירה; `examples/sni_resolver.rs` מדגימה חפיפה שמקבלת תצורה באמצעות פונקציית משוב לפירוק SNI.

## שימוש וממשקים

הלקוח משתמש ב-`TlsConnector::connect`, והשרת משתמש ב-`TlsAcceptor::accept`. שניהם מקבלים זרם המקיים `TlsIo` וניתן לשכפל אותם; `Rc<BufPool>` המועבר בעת הבנייה מספק חלון לכל זרם ומשתף את אותה מערכת שחזור בתדירות 1 הרץ עם הממשק המרכזי.

`TlsIo` בבנייה רגילה שקול ל-`AsyncReadRentVec + AsyncWriteRentVec`; ב-Linux כאשר `ktls` מופעלת, נדרש גם `AsKtlsFd`. `TlsStream::get_ref` שואל את התעבורה התחתונה.

כאשר האישור משתנה בהתאם ל-SNI, משתמשים ב-`TlsAcceptor::accept_with_resolver`. הוא קורא את ה-ClientHello הראשון לגוש מאוחסן, מחכה לקריאת החזרה של הפירוש באמצעות שם המארח שהלקוח מספק, ואז מעביר את אותו הגוש לידון המחוברות, כך שלא נדרש לקרוא שוב את הטקסט המוצפן. כאשר קריאת החזרה מחזירה `None`, החיבור מסתיים באמצעות `TlsError::NoCertificate`.

הדוגמה הבאה תואמת ל-`examples/sni_resolver.rs`:

```rust
//! פירוש תצורת השרת מה-SNI של חיבור TLS מדומה.
//!
//! האישור מיוצר בתוך התהליך; קריאת החזרה לפירוש יכולה לראות את שם המארח שהלקוח מספק. השרת קורא נתח אחד ואז
//! סוגר את החיבור. כל התהליך פועל על גבי אחוריית זיכרון דטרמיניסטית.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// שם השרת המצורף באישור החתימה העצמית.
const SERVER_NAME: &str = "tenant.example.com";

/// הבתים שנשלחו על ידי הלקוח.
const PAYLOAD: &[u8] = b"ping";

/// יצירת תצורות לקוח ושרת המשתמשות באותו אישור חתימה עצמית.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let client_pool = Rc::clone(&pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = TlsAcceptor::accept_with_resolver(&pool, stream, async |sni| {
        assert_eq!(sni, Some(SERVER_NAME), "the client presented a host name");
        Some(server_cfg.clone())
      })
      .await?;
      let (res, _payload) = tls.read_exact(vec![0u8; PAYLOAD.len()]).await;
      res?;
      println!("resolved {SERVER_NAME} from SNI");
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(())
    });

    let stream = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
      .connect(addr)
      .await?;
    let mut tls = TlsConnector::new(client_cfg, client_pool)
      .connect(SERVER_NAME, stream)
      .await?;
    let (res, _sent) = tls.write_all(PAYLOAD.to_vec()).await;
    res?;
    tls.shutdown().await?;
    server.await??;
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

`parse_client_hello_sni` חושף את אותו מנתח פרוסה, כדי שזרם ה-`CRYPTO` של QUIC יוכל לשתף בו: עובר את גוף הידון של ה-ClientHello (ללא סיבית הסוג ו־שלוש הסיביות של האורך), וקורא את שם ה-DNS הראשון.

אחריות לאסטרטגיית המטמון מוטלת על הקורא; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) מספק מטמון אישורים חד־ליבה מעל נקודת ההרחה הזו.

כדי להפעיל העברה לליבה, יש תחילה לאפשר חילוץ מפתחות, ולאחר מכן להפעיל את תכונת `ktls` בבנייה ל-Linux:

```rust
use std::sync::Arc;

use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
  rustls_graviola_quic::default_provider(),
))
.with_safe_default_protocol_versions()
.expect("safe protocol versions")
.with_root_certificates(root_store)
.with_no_client_auth();
cfg.enable_secret_extraction();
```

## מצבי פריקת עומס מהליבה

`TlsStream::ktls_state()` מציין לאיזה שלב הגיע החיבור; `is_ktls_offloaded()` שקול ל-`ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: עדיין ב־TLS במרחב המשתמש — הבנייה אינה כוללת `ktls`, התעבורה אינה מספקת מתאר גולמי, הליבה אינה מכילה מודול `tls`, או שמכונת המצב במרחב המשתמש עדיין מחזיקה רשומות שלא פונו;
- `CipherUnsupported`: לחבילת הצפירה שעליה הוסכם אין פורמט רשומות בליבה; גם אם הליבה יכולה לפריקת עומס של חבילות אחרות, התהליך נשאר במרחב המשתמש;
- `Offloaded`: הליבה לקחה על עצמה את הגנת הרשומות; מכונת המצב במרחב המשתמש שוחררה;
- `Failed`: העברת המפתח כבר לקחה את מכונת המצב במרחב המשתמש אך ההתקנה נכשלה; החיבור ידווח מכאן ולהמשך כ-`ConnectionAborted`.

`hio_trait::Cap::ktls` מתאר "זמין בשלב ההתחממות ובשלב הגילוי"; `KtlsState` מתאר "לאיזה שלב הגיע הזרם בפועל" — אין לערבב בין השניים. `USER_TLS_SIZE` הוא הגבול העליון בגודל הבתים של מכונת מצב חיבור במרחב המשתמש; `user_tls_size` מחזיר את הגודל הנוכחי של הזרם, שאחרי פריקת העומס הוא 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ו-`ktls_key_of_raw` חושפים את ההמרה של גרסת rustls, חבילת הצפירה ומפתחות התעבורה לייצוג kTLS; הם משמשים רק בעת בניית פרמטרי ההתקנה בצד הנהג.

לאחר הגדרת `alpn_protocols` בתצורת rustls, אפשר לתשאל את תוצאת המשא ומתן עם סיום לחיצת הידיים:

```rust
let proto = tls.alpn_protocol();
```

## פיצול קריאה וכתיבה

לאחר השלמת לחיצת הידיים אפשר לפצל את `TlsStream` לשתי מחצויות, כך שהקריאה והכתיבה יתקדמו כל אחת בנפרד:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` מקבל רק `FnOnce(S) -> (R, W)` אחד, ולכן שכבת TLS אינה תלויה בסוג סוקט מסוים, וכל פונקציית closure שמסוגלת לפצל את התעבורה מתאימה.

שתי המחצויות חולקות את מצב ה-TLS ושני שערים חד-ליבתיים, אחד לכל כיוון: קריאת טקסט מוצפן תופסת רק את שער הקריאה, שליחת רשומות תופסת רק את שער הכתיבה, וכאשר צד אחד ממתין לרשת הצד האחר עדיין יכול לשלוח. כל מחצית מספקת את `is_ktls_offloaded`, `user_tls_size` ו-`alpn_protocol`. לאחר הפיצול, שאילתות ALPN נענות ממטמון של בית אחד; פרוטוקולים שאינם `h2` או `http/1.1` מדווחים על ידי `TlsStream` רק לפני הפיצול.

הדוגמה המלאה והניתנת להרצה שלהלן תואמת את `examples/tls_echo.rs`:

```rust
//! הדגמת נתח באמצעות מאזין TLS ולקוח TLS.
//!
//! התוכנית פועלת על גבי אחוריית זיכרון דטרמיניסטית: האישור מיוצר בתוך התהליך, ושני צדי הידון מונעים על ידי מפעיל חד־ליבה
//! באמצעות סריקה מחזורית, ולכן אורך הנתח המודפס זהה בכל פלטפורמה.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// שם השרת המצורף באישור החתימה העצמית.
const SERVER_NAME: &str = "localhost";

/// מספר הבתים שהלקוח שולח ומצפה לקבל בחזרה.
const PAYLOAD_LEN: usize = 64 * 1024;

/// יצירת תצורות לקוח ושרת המשתמשות באותו אישור חתימה עצמית.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let acceptor = TlsAcceptor::new(server_cfg, pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // השרת מקבל חיבור, קורא נתח אחד ומחזיר אותו כפי שהוא.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // הלקוח סוגר תחילה; לפני כן עדיין ניתן לקרוא את הנתונים שהוחזרו.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(PAYLOAD_LEN)
    });

    let bound = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true));
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // הודעת הסגירה של הלקוח מסיימת את הקריאה בשרת; השרת, לפני סגירת התעבורה,
    // שולח את הודעת הסגירה שלו.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## פירוט הערכת הביצועים

${ ./bench/detail.md }
