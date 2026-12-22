# hio_tls

لایهٔ TLS در hio. این لایه مستقیماً ماشین حالت بدون بافر [rustls](https://docs.rs/rustls) را اجرا می‌کند و روی هر جریانی از نوع `AsyncReadRentVec + AsyncWriteRentVec` عمل می‌نماید؛ از این پس دیگر برای هر اتصال، بافرهای دائمی 16 کیلوبایتی ارسال و دریافت در نظر گرفته نمی‌شود.

پس از خواندن متن رمز به یک بلوک از استخر بافر، بلافاصله در همان مکان به rustls تحویل داده می‌شود؛ متن آشکارِ رمزگشایی‌شده مستقیماً در بافر فراخواننده نوشته می‌شود و بلوک فوراً پس از مصرف به استخر بازمی‌گردد. اتصالات نگهدارنده در حالت بیکاری هیچ بلوک بافری اشغال نمی‌کنند؛ دستگاه وضعیت در حالت کاربر حدود ۱٫۲ کیلوبایت است.

این ویژگی به‌طور پیش‌فرض فعال نیست. در Linux، پس از فعال‌سازی `ktls`، به‌محض تکمیل مذاکره، کلیدهای ارسال و دریافت به کرنل واگذار می‌شوند: حفاظت از رکوردها به سوکت منتقل می‌شود، حافظهٔ TLS در فضای کاربر به صفر کاهش می‌یابد و سازنده‌های ارسال بدون کپی مانند `send_file` می‌توانند مستقیماً بر اتصال رمزگذاری‌شده اثر بگذارند. `ktls_compiled()` در زمان کامپایل گزارش می‌دهد که آیا ساختار فعلی از این قابلیت بهره‌مند است یا نه؛ این تابع کرنل را بررسی نمی‌کند.

## ارزیابی عملکرد

${ ./bench.md }

## ویژگی‌های اصلی

- دستگاه وضعیت بدونبُفر: اتصال فقط وضعیت و جدول کلیدهای rustls را نگه می‌دارد؛ بافر دوقلوی قابل‌افزایش رکورد وجود ندارد.
- اشغال صفر در حالت بیکاری: پنجرهٔ متن رمز (`rx_buf`) و متن آشکار موقت (`PlainBuf`) دو بلوک مستقلِ درخواستی هستند؛ هرگاه خالی یا بیکار شوند فوراً به `BufPool` بازمی‌گردند و `live_block_cnt` به صفر بازمی‌گردد؛ پنجرهٔ متن رمز از ۴ کیلوبایت به‌صورت درخواستی رشد می‌کند.
- خواندن و نوشتن جریان‌ای در سطح رکورد: در هر بار خواندن، یک رکورد پردازش می‌شود؛ نوشتن با بافر بزرگ به‌طور خودکار به چندین رکورد تقسیم و درون یک فراخوانی، حداکثر 64 KB در قالب دسته‌ای ارسال می‌شود. متن رمزنگاری‌شدهٔ دسته‌ای به‌صورت یک بلوک پُلی تنها با یک `write_all` نوشته می‌شود و متن سادهٔ باقیمانده از بافر کوچک برای خواندن بعدی ذخیره می‌شود؛ هنگامی که پنجرهٔ ذخیره‌سازی موقت نیز پر شود، رکوردهای رمزگشایی‌شدهٔ داخلی rustls نیز برای خواندن بعدی باقی می‌مانند و منتظر انتقال نمی‌مانند.
- بستن نیمه‌ای تمیز: در مسیر حالت کاربر، `shutdown` ابتدا `close_notify` ارسال و سپس سمت نوشتن لایهٔ پایین را می‌بندد؛ پس از بستن توسط طرف مقابل، خوانش صفر بازمی‌گرداند و در صورت قطعِ ناگهانی `UnexpectedEof` گزارش می‌شود.
- تسریع در کرنل: در حالت `ktls`، `AsKtlsFd` مربوط به انتقال، `ktls_supported()` و دسکتور خام را گزارش می‌دهد؛ پس از تکمیل مذاکره و نبود دادهٔ باقی‌مانده، کلیدها به `install_ktls` درایور واگذار می‌شوند تا درایور kTLS را نصب کند. اگر انتقال یا کرنل از این قابلیت پشتیبانی نکنند، اجرا به‌صورت بی‌درز در فضای کاربر باقی می‌ماند. این crate به‌طور مستقیم به `hio_linux_sys` وابسته نیست.
- انتقال شفاف و عدم وابستگی: `TlsStream`، `AsDriverSock` را فوروارد می‌کند و `hio_fs::send_file` می‌تواند مستقیماً روی جریان TLS بنویسد؛ این crate به ویژگی شنود دسته‌ای در حالت بی‌فعالی وابستگی مستقیمی ندارد. فراخواننده می‌تواند در حالت بی‌فعالی با `into_parts` / `from_parts`، `TcpStream` و `TlsState` زیربنایی را بازیابی کند و واگذاری آن‌ها را به `hio_tcp::idle::IdleTcpSet` بسپارد.
- مذاکرهٔ ALPN: `alpn_protocol` پروتکل کاربردی انتخاب‌شده در مذاکره را برمی‌گرداند؛ پروتکل‌های متداول و پروتکل‌های سفارشی با طول حداکثر 14 بایت در یک ذخیره‌سازی فشردهٔ 16 بایتی درج می‌شوند. پروتکل‌های بلندتر به‌طور خودکار به ذخیره‌سازی کم‌حجم منتقل می‌شوند و `TlsStream`، `TlsSplit` و `TlsState` پس از تسریع در کرنل نیز به‌طور کامل حفظ می‌شوند.
- حفظ صحت خطاها: `TlsError::Io` مستقیماً `hio_trait::IoError` را دربر می‌گیرد. هنگام نگاشت به `io::Error`، نوع خطای زیربنایی و کد اصلی آن از دست نمی‌روند و این تبدیل هیچ تخصیص حافظه‌ای انجام نمی‌دهد.
- تقسیم تمام‌دو‌جانبه: `into_split_with` با استفاده از تابع بستری که فراخواننده ارائه می‌دهد، اتصال را به `TlsReadHalf` و `TlsWriteHalf` تقسیم می‌کند. هر دو با دیرفرنس‌نویسی به `TlsSplit<R, W>` اشاره می‌کنند، یک وضعیت TLS مشترک دارند و برای هر جهت یک قفل تک‌هسته‌ای در نظر گرفته می‌شود؛ بنابراین خواندن و نوشتن می‌توانند هم‌زمان پیش روند. `TlsSplit` متدهای `is_ktls_offloaded`، `user_tls_size` و `alpn_protocol` را ارائه می‌دهد.

## معانی پس از واگذاری به هسته

پس از واگذاری حفاظت رکورد به هسته، حالت کاربر دیگر هیچ رکورد TLS را تحلیل نمی‌کند؛ در نتیجه سه تفاوت پدید می‌آید:

- مسیر kTLS در Linux، هشدار 2 بایتی TLS به نام `close_notify` را شناسایی و پردازش می‌کند: `EIO` ناشی از بستن نرم توسط طرف مقابل به‌صورت تمیز به EOF یعنی `Ok(0)` تبدیل می‌شود، اما سایر `EIO`های واقعی حفظ می‌شوند. سایر رکوردهای کنترلی پردازش‌نشده (مانند `NewSessionTicket` در TLS 1.3) همچنان از طریق `EIO` در دسترس قرار می‌گیرند. اگر در یک سرور تسریع‌شده، طرف مقابل با `recv`/`read` معمولی بخواند، باید `send_tls13_tickets = 0` تنظیم شود.
- هسته نمی‌تواند به‌طور فعال `close_notify` ارسال کند؛ `shutdown` پس از واگذاری فقط بستن نیمه‌ای TCP را انجام می‌دهد.
- KeyUpdate و کش تیکت‌های جلسه همراه با ماشین حالت فضای کاربر آزاد می‌شوند. کرنل رکوردها را رمزگشایی می‌کند؛ بنابراین `KeyUpdate` و `NewSessionTicket` به فضای کاربر بازنمی‌گردند و kTLS نیز رابطی برای نصب کلیدهای جدید ندارد. در نتیجه، اتصال پس از تسریع، `KeyUpdate` را دنبال نمی‌کند و محدودیت محرمانگی مجموعهٔ رمزنگاری را نیز ردیابی نمی‌کند. اتصالات بلندمدت باید پیش از رسیدن به این محدودیت، خودشان اتصال را بازسازی کنند یا در TLS فضای کاربر باقی بمانند.

## ساختار فایل‌ها

- `src/stream/`: شامل `TlsConnector`، `TlsAcceptor`، `TlsStream`، `TlsReadHalf`، `TlsWriteHalf`، `TlsIo`، `SecretExtract` و `KtlsState` است. کد بر اساس وظایف به `connector.rs` (نقاط ورودی سمت مشتری و سرور)، `state.rs` (ماشین حالت و پنجرهٔ رکوردها)، `record/` (رمزگذاری و رمزگشایی رکوردها: `mod.rs` وظایف را توزیع می‌کند، `decrypt.rs` رمزگشایی و `encrypt.rs` رمزگذاری را انجام می‌دهد)، `drive.rs` (درایور انتقال)، `rw.rs` (انتقال خواندن و نوشتن)، `handshake.rs` (مذاکره، به‌روزرسانی و بستن)، `split.rs` (`TlsSplit` و دو نیمهٔ خواندن و نوشتن)، `sni.rs` (کشف تدریجی SNI در ClientHello و تجزیه‌گر برش‌محور)، `ktls.rs` (تسریع در کرنل) و `idle.rs` (`TlsState` و نقاط ورودی اتصال و جداسازی) تقسیم شده است.
- `src/ktls.rs`: تبدیل خالص Rust کلیدهای ترافیک به `KtlsKey` را انجام می‌دهد. تشخیص قابلیت تسریع و نصب روی سوکت به قرارداد انتقال `AsKtlsFd` تعلق دارد و این crate برای پکیج‌های پلتفرمی نامی در نظر نمی‌گیرد.
- `src/error.rs`: شامل `TlsError` و نگاشت آن به `io::Error` است؛ واریانت `Io`، `hio_trait::IoError` را بدون تغییر حفظ می‌کند.
- `examples/tls_echo.rs`: نمایی کامل از مذاکره، بازتاب داده و بستن را نشان می‌دهد. `examples/sni_resolver.rs` نیز مذاکره‌ای را نمایش می‌دهد که پیکربندی آن از طریق تابع بازگشتی مبتنی بر SNI تأمین می‌شود.

## استفاده و رابط‌ها

سمت مشتری از `TlsConnector::connect` و سمت سرور از `TlsAcceptor::accept` استفاده می‌کند. هر دو، هر جریانی را که `TlsIo` را پیاده‌سازی کند می‌پذیرند و قابل کلون‌کردن هستند. `Rc<BufPool>` ارائه‌شده هنگام ساخت، پنجرهٔ هر جریان را تأمین می‌کند و با بافرهای اصلی از یک سیستم بازیابی 1 هرتزی مشترک بهره می‌برند.

در ساختارهای معمول، `TlsIo` معادل `AsyncReadRentVec + AsyncWriteRentVec` است؛ اما در Linux و هنگام فعال‌بودن `ktls`، شرط `AsKtlsFd` نیز لازم است. `TlsStream::get_ref` انتقال زیربنایی را به‌صورت مرجع قرض می‌دهد.

هنگامی که گواهی‌نامه با SNI تغییر می‌کند، از `TlsAcceptor::accept_with_resolver` استفاده کنید. این تابع اولین ClientHello را در یک بلوک پُلی‌شده می‌خواند، با نام میزبانی داده‌شده توسط کلاینت منتظر بازگشت‌فراخوانی تحلیل می‌ماند و سپس همان بلوک را به فرآیند دست‌دادن می‌سپارد، بنابراین متن رمز‌شده دوباره خوانده نمی‌شود. اگر بازگشت‌فراخوانی مقدار `None` برگرداند، اتصال با `TlsError::NoCertificate` پایان می‌یابد.

نمونه‌ی زیر متناظر با `examples/sni_resolver.rs` است:

```rust
//! SNI یک اتصال TLS شبیه‌سازی‌شده را برای پیکربندی سرور تحلیل کنید.
//!
//! گواهی‌نامه درون فرآیند تولید می‌شود و بازگشت‌فراخوانی تحلیل می‌تواند نام میزبانی داده‌شده توسط کلاینت را ببیند؛ سرور پس از خواندن یک بار مفید
//! اتصال را می‌بندد. کل فرآیند روی بستر حافظه‌ی قطعی اجرا می‌شود.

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

/// نام سرور همراه با گواهی‌نامه‌ی خودامضا.
const SERVER_NAME: &str = "tenant.example.com";

/// بایت‌های ارسالی کلاینت.
const PAYLOAD: &[u8] = b"ping";

/// پیکربندی کلاینت و سرور برای ساخت گواهی‌نامه‌ی خودامزای یکسان.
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

`parse_client_hello_sni` همان تحلیل‌گر برشی را در دسترس قرار می‌دهد تا جریان `CRYPTO` در QUIC آن را دوباره استفاده کند: بدنه‌ی دست‌دادن ClientHello را (بدون یک بایت نوع و سه بایت طول) دریافت کرده و اولین نام DNS را می‌خواند.

استراتژی کش‌کردن بر عهده‌ی فراخواننده است؛ [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) روی این قلاب، کش گواهی‌نامه‌ی تک‌هسته‌ای ارائه می‌دهد.

برای فعال‌سازی واگذاری به هسته، ابتدا استخراج کلید را باز کنید، سپس در ساخت Linux ویژگی `ktls` را فعال کنید:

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

## وضعیت باری‌اندازی هسته

`TlsStream::ktls_state()` نشان می‌دهد این اتصال تا چه مرحله‌ای پیش رفته است؛ `is_ktls_offloaded()` معادل `ktls_state() == KtlsState::Offloaded` است:

- `Unsupported`: هنوز TLS در حالت کاربری است — در ساختار `ktls` وجود ندارد، انتقال نمی‌تواند دسکتور خام را دریافت کند، ماژول `tls` در هسته نیست، یا ماشین حالت کاربری هنوز رکوردهای تخلیه‌نشده دارد؛
- `CipherUnsupported`: مجموعه‌ی رمزنگاری‌شده‌ی هماهنگ‌شده قالب رکورد هسته‌ای ندارد؛ حتی اگر هسته بتواند مجموعه‌های دیگر را باری‌اندازی کند، اتصال در حالت کاربری باقی می‌ماند؛
- `Offloaded`: هسته حفاظت از رکوردها را بر عهده گرفته و ماشین حالت کاربری آزاد شده است؛
- `Failed`: انتقال کلید، ماشین حالت کاربری را گرفته اما نصب ناموفق بوده است؛ از این لحظه اتصال با خطای `ConnectionAborted` گزارش می‌شود.

`hio_trait::Cap::ktls` «دسترس‌پذیری در زمان کامپایل و کشف» را توصیف می‌کند و `KtlsState` «مرحله‌ی واقعی پیشروی این جریان» را نشان می‌دهد؛ این دو را با هم اشتباه نگیرید. `USER_TLS_SIZE` حداکثر اندازه‌ی بایتی ماشین حالت یک اتصال کاربری است و `user_tls_size` مقدار فعلی اشغال‌شده‌ی این جریان را برمی‌گرداند که پس از باری‌اندازی برابر با 0 است.

`ktls_version`، `ktls_cipher`، `ktls_key_of_secret` و `ktls_key_of_raw` تبدیل نسخه‌ی rustls، مجموعه‌ی رمزنگاری و کلیدهای ترافیک را به نمایش kTLS در دسترس قرار می‌دهند؛ این‌ها فقط هنگام ساخت پارامترهای نصب در سمت درایور استفاده می‌شوند.

پس از تنظیم `alpn_protocols` در پیکربندی rustls، می‌توانید نتایج مذاکره را پس از پایان دست‌یابی استعلام کنید:

```rust
let proto = tls.alpn_protocol();
```

## ترمیم خواندن و نوشتن

پس از تکمیل دست‌یابی، می‌توان `TlsStream` را به دو نیمه تقسیم کرد تا خواندن و نوشتن به‌طور مستقل پیش برود:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` فقط یک `FnOnce(S) -> (R, W)` را می‌پذیرد؛ بنابراین لایهٔ TLS به نوع خاص سوکت وابسته نیست و هر کلوژوری که بتواند انتقال را ترمیم کند قابل استفاده است.

هر دو نیمه از وضعیت TLS و قفل یک‌هسته‌ای هر دو جهت مشترک استفاده می‌کنند: خواندن متن رمز فقط قفل خواندن را اشغال می‌کند، ارسال رکورد فقط قفل نوشتن را؛ وقتی یک انتها در انتظار شبکه است، انتهای دیگر همچنان می‌تواند بفرستد. هر نیمه `is_ktls_offloaded`، `user_tls_size` و `alpn_protocol` را ارائه می‌دهد. ALPN پس از ترمیم با یک بایت کش پاسخ داده می‌شود؛ پروتکل‌هایی غیر از `h2` و `http/1.1` فقط پیش از ترمیم توسط `TlsStream` گزارش می‌شوند.

نمونهٔ کامل و قابل‌اجرای زیر معادل `examples/tls_echo.rs` است:

```rust
//! از طریق یک شنونده‌ی TLS و یک کلاینت TLS، یک بار مفید را بازتاب دهید.
//!
//! برنامه روی بستر حافظه‌ی قطعی اجرا می‌شود: گواهی‌نامه درون فرآیند تولید می‌شود و دست‌دادن هر دو طرف توسط یک اجرایی تک‌هسته‌ای
//! به‌صورت پُلی‌ای پیش می‌رود؛ بنابراین طول بار مفید چاپ‌شده در هر پلتفرمی یکسان خواهد بود.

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

/// نام سرور همراه با گواهی‌نامه‌ی خودامضا.
const SERVER_NAME: &str = "localhost";

/// تعداد بایت‌هایی که کلاینت می‌فرستد و انتظار دارد بازتاب شوند.
const PAYLOAD_LEN: usize = 64 * 1024;

/// پیکربندی کلاینت و سرور برای ساخت گواهی‌نامه‌ی خودامزای یکسان.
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
    // سرور یک اتصال را می‌پذیرد، یک بار مفید را می‌خواند و آن را عیناً بازتاب می‌دهد.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // کلاینت زودتر می‌بندد؛ پیش از آن، داده‌های بازتاب‌شده همچنان قابل خواندن است.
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

    // اطلاعیه‌ی بستن کلاینت، خواندن در سرور را پایان می‌دهد و سرور پیش از بستن انتقال
    // اطلاعیه‌ی بستن خود را ارسال می‌کند.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## جزئیات ارزیابی عملکرد

${ ./bench/detail.md }
