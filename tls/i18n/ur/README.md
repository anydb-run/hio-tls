# hio_tls

hio کا TLS تہہ۔ یہ براہِ راست [rustls](https://docs.rs/rustls) کی بفر کے بغیر اسٹیٹ مشین کو چلاتا ہے اور کسی بھی `AsyncReadRentVec + AsyncWriteRentVec` اسٹریم پر چلتا ہے، اس لیے اب ہر کنکشن کے لیے مستقل طور پر 16 KB کے ارسال اور وصولی کے بفرز کی ضرورت نہیں رہتی۔

انکرپٹڈ ڈیٹا کو بفر پول کے ایک بلاک میں پڑھنے کے بعد اسے rustls کو وہیں پروسیس کرنے کے لیے دیا جاتا ہے، ڈیکرپٹڈ پلین ٹیکسٹ کالر کے بفر میں براہ راست لکھا جاتا ہے؛ بلاک جیسے ہی ختم ہو جائے پول میں فوراً واپس کر دیا جاتا ہے۔ خالی کیو-آلو کنکشنز کوئی بفر بلاک نہیں رکھتے، یوزر اسٹیٹ اسٹیٹ مشین تقریباً 1.2 KB ہے۔

ڈیفالٹ طور پر یہ فیچر فعال نہیں ہوتا۔ Linux پر `ktls` فعال کرنے کے بعد، ہینڈشیک مکمل ہوتے ہی ارسال اور وصولی کی کلیدیں کرنل کو سونپ دی جاتی ہیں: ریکارڈ پروٹیکشن سوکٹ میں منتقل ہو جاتی ہے، یوزر-اسپیڈ TLS میموری صفر ہو جاتی ہے، اور `send_file` جیسے زیرو-کاپی ارسال کنندہ براہِ راست انکریپٹ شدہ کنکشن پر کام کر سکتے ہیں۔ `ktls_compiled()` کمپائل ٹائم پر بتاتا ہے کہ موجودہ بلڈ میں یہ صلاحیت موجود ہے یا نہیں؛ یہ کرنل کی جانچ نہیں کرتا۔

## کارکردگی کا جائزہ

${ ./bench.md }

## مرکزی خصوصیات

- غیر بافرڈ اسٹیٹ مشین: کنکشن صرف rustls کی حالت اور کیز ٹیبل رکھتا ہے، توسیعی ریکارڈ ڈبل بفر نہیں۔
- خالی ہوتے پر صفر احرازی: انکرپٹڈ ڈیٹا ونڈو (`rx_buf`) اور عارضی پلین ٹیکسٹ (`PlainBuf`) دو آزادانہ منڈمبل بلاک ہیں، ہر ایک خالی یا صفر حالت میں ہوتے ہی فوراً `BufPool` میں واپس کر دیا جاتا ہے، `live_block_cnt` 0 پر واپس آ جاتا ہے؛ انکرپٹڈ ڈیٹا ونڈو 4 KB سے شروع ہو کر منڈمبل بڑھتی ہے۔
- ریکارڈ سطح پر اسٹریمری پڑھائی اور لکھائی: ہر بار پڑھنے پر ایک ریکارڈ کو الگ الگ پروسیس کیا جاتا ہے؛ بڑے بفر سے لکھتے وقت اسے خودکار طور پر کئی ریکارڈز میں تقسیم کرکے ایک ہی کال کے اندر زیادہ سے زیادہ 64 KB تک بچھ کر بھیجا جاتا ہے۔ بچھائے گئے خفیہ متن کو ایک ہی پول بلاک کے طور پر `write_all` کے ذریعے لکھا جاتا ہے، جبکہ چھوٹے بفر میں بچا ہوا واضح متن اگلی پڑھائی تک عارضی طور پر محفوظ رہتا ہے۔ اگر اس عارضی ذخیرہ خانے کی گنجائش بھی بھر جائے، تو rustls کے اندر پہلے ہی ڈیکریپٹ ہو چکے ریکارڈز بھی اگلی پڑھائی تک وہیں رہتے ہیں اور منتقلی کی منتظر نہیں رہتے۔
- صاف ستھرا ہاف-کلوز: یوزر اسٹیٹ راستے میں `shutdown` پہلے `close_notify` بھیجتا ہے پھر بنیادی رائٹ سمت بند کر دیتا ہے؛ دوسری طرف بند ہونے کے بعد ریڈ 0 واپس کرتا ہے، ٹرنکیشن پر `UnexpectedEof` رپورٹ ہوتی ہے۔
- کرنل اَن لوڈ: `ktls` فیچر کے تحت ٹرانسپورٹ کرنے والا `AsKtlsFd`، `ktls_supported()` اور خام ڈسکرپٹر کی اطلاع دیتا ہے؛ ہینڈشیک مکمل ہونے اور کوئی باقی ڈیٹا نہ رہنے پر کلیدیں ڈرائیور کے `install_ktls` کو سونپ دی جاتی ہیں، جو kTLS انسٹال کرتا ہے۔ اگر ٹرانسپورٹ یا کرنل اسے سپورٹ نہ کرے تو کنکشن بآسانی یوزر-اسپیڈ میں رہتا ہے۔ یہ کریٹ براہِ راست `hio_linux_sys` پر انحصار نہیں کرتا۔
- شفٹ پاسنگ اور زیرو کپلنگ: `TlsStream`، `AsDriverSock` کو فارورڈ کرتا ہے، اور `hio_fs::send_file` براہِ راست TLS اسٹریم پر لکھ سکتا ہے؛ یہ کریٹ آئیڈل بچ ہارسٹننگ فیچر سے براہِ راست کپل نہیں ہوتا۔ کال کرنے والا آئیڈل حالت میں `into_parts` / `from_parts` کے ذریعے بنیادی `TcpStream` اور `TlsState` واپس لے کر انہیں `hio_tcp::idle::IdleTcpSet` کے حوالے کر سکتا ہے۔
- ALPN مذاکرات: `alpn_protocol` ہینڈشیک میں منتخب کردہ ایپلیکیشن پروٹوکول واپس کرتا ہے؛ 16 بائٹس کے کمپیکٹ ان لائن اسٹوریج میں عام پروٹوکولز اور زیادہ سے زیادہ 14 بائٹس کے کسٹم پروٹوکولز رکھے جاتے ہیں، جبکہ طویل پروٹوکولز خودکار طور پر سادہ اسٹوریج پر منتقل ہو جاتے ہیں۔ کرنل اَن لوڈ کے بعد بھی `TlsStream`، `TlsSplit` اور `TlsState` مکمل طور پر محفوظ رہتے ہیں۔
- ایرر کی صداقت: `TlsError::Io` براہِ راست `hio_trait::IoError` کو رکھتا ہے؛ بنیادی ایرر کی قسم اور اصل کوڈ `io::Error` میں نقش کرتے وقت ضائع نہیں ہوتے، اور اس تبدیل میں کوئی الوکیشن نہیں ہوتی۔
- فل ڈوپلیکس تقسیم: `into_split_with` کال کرنے والے کے فراہم کردہ کلوزر کے مطابق کنکشن کو `TlsReadHalf` اور `TlsWriteHalf` میں تقسیم کرتا ہے؛ دونوں ڈیریفرنس کرکے `TlsSplit<R, W>` تک پہنچتے ہیں، جو ایک ہی TLS اسٹیٹ شیئر کرتے ہیں۔ ہر سمت کے لیے ایک سنگل-کور گیٹ ہوتا ہے، اس لیے ریڈ اور رائٹ بیک وقت آگے بڑھ سکتے ہیں۔ `TlsSplit`، `is_ktls_offloaded`، `user_tls_size` اور `alpn_protocol` فراہم کرتا ہے۔

## کورنلے آف لوڈنگ کے بعد کی معنویت

ریکارڈ پروٹیکشن کورنلے کو دے دی جانے کے بعد، یوزر اسٹیٹ کسی TLS ریکارڈ کی تحلیل نہیں کرتا، جس سے تین فرق پیدا ہوتے ہیں:

- Linux kTLS راستہ 2 بائٹس کے TLS `close_notify` الرٹ کو پہچان کر استعمال کرتا ہے؛ دور دراز فریق کے معمول کے بند ہونے سے پیدا ہونے والا `EIO` صاف طور پر EOF `Ok(0)` میں تبدیل کر دیتا ہے، جبکہ باقی حقیقی `EIO` محفوظ رکھتا ہے۔ دیگر غیر محفوظ شدہ کنٹرول ریکارڈز (مثلاً TLS 1.3 کا `NewSessionTicket`) اب بھی `EIO` کے ذریعے ظاہر ہوتے ہیں۔ اَن لوڈ شدہ سرور کو، اگر دور دراز فریق عام `recv`/`read` سے پڑھتا ہو، `send_tls13_tickets = 0` سیٹ کرنا چاہیے۔
- کورنلے `close_notify` خودکار طور پر نہیں بھیج سکتا، آف لوڈنگ کے بعد `shutdown` صرف TCP ہاف-کلوز کرتا ہے۔
- KeyUpdate اور سیشن ٹکٹ کی کیش یوزر-اسپیڈ اسٹیٹ مشین کے ساتھ آزاد کر دی جاتی ہے۔ کرنل ریکارڈز ڈیکریپٹ کرتا ہے، اس لیے `KeyUpdate` اور `NewSessionTicket` یوزر-اسپیڈ میں واپس نہیں آتے؛ نیز kTLS میں نئی کلید انسٹال کرنے کا کوئی انٹرفیس نہیں ہے۔ لہٰذا اَن لوڈ شدہ کنکشن `KeyUpdate` کی پیروی نہیں کرتا اور نہ ہی کریپٹو سوئٹ کے خفیہ پن کی حد کو ٹریک کرتا ہے۔ طویل کنکشنز کو اس حد تک پہنچنے سے پہلے خود دوبارہ قائم کرنا چاہیے، یا انہیں یوزر-اسپیڈ TLS میں رکھنا چاہیے۔

## فائل کا انتظام

- `src/stream/`: `TlsConnector`، `TlsAcceptor`، `TlsStream`، `TlsReadHalf`، `TlsWriteHalf`، `TlsIo`، `SecretExtract` اور `KtlsState`۔ انہیں ذمہ داری کے مطابق `connector.rs` (کلائنٹ اور سرور کے انٹری پوائنٹس)، `state.rs` (اسٹیٹ مشین اور ریکارڈ ونڈو)، `record/` (ریکارڈ انکریپشن/ڈیکریپشن: `mod.rs` ڈسپیچ، `decrypt.rs` ڈیکریپشن، `encrypt.rs` انکریپشن)، `drive.rs` (ٹرانسپورٹ ڈرائیو)، `rw.rs` (ریڈ/رائٹ ٹرانسپورٹ)، `handshake.rs` (ہینڈشیک، ریفریش اور بندش)، `split.rs` (`TlsSplit` اور ریڈ/رائٹ ہافز)، `sni.rs` (انکریمنٹل ClientHello SNI اسپاٹنگ اور اسلائیسر)، `ktls.rs` (کرنل اَن لوڈ)، اور `idle.rs` (`TlsState` اور انش/ڈیش انٹری پوائنٹس) میں تقسیم کیا گیا ہے۔
- `src/ktls.rs`: ٹریفک کلیدوں کو `KtlsKey` میں خالص Rust تبدیلی؛ اَن لوڈ کی جانچ اور سوکٹ انسٹالیشن `AsKtlsFd` ٹرانسپورٹ معاہدے کا حصہ ہیں، اس لیے یہ کریٹ کسی پلیٹ فارم پیکیج کو نام نہیں دیتا۔
- `src/error.rs`: `TlsError` اور `io::Error` میں نقشہ بندی؛ `Io` ویریئنٹ `hio_trait::IoError` کو جوں کا توں محفوظ رکھتا ہے۔
- `examples/tls_echo.rs`: ہینڈشیک، ایچو اور بندش کی مکمل نمائندگی؛ `examples/sni_resolver.rs` SNI ریزولوشن کال بیک کے ذریعے کنفیگریشن فراہم کرتے ہوئے ہینڈشیک کی نمائندگی کرتا ہے۔

## استعمال اور انٹرفیس

کلائنٹ `TlsConnector::connect` اور سرور `TlsAcceptor::accept` استعمال کرتے ہیں۔ دونوں کسی بھی `TlsIo` نفاذ والی اسٹریم قبول کرتے ہیں اور کلون کیے جا سکتے ہیں؛ تعمیر کے وقت فراہم کردہ `Rc<BufPool>` ہر اسٹریم کے لیے ونڈو فراہم کرتا ہے اور مرکزی بفرز کے ساتھ ایک ہی 1 Hz بازیافت شیئر کرتا ہے۔

عام بلڈ میں `TlsIo`، `AsyncReadRentVec + AsyncWriteRentVec` کے مساوی ہے؛ Linux پر اور `ktls` فعال ہونے کی صورت میں `AsKtlsFd` بھی درکار ہے۔ `TlsStream::get_ref` بنیادی ٹرانسپورٹ کو بطور ریفرنس واپس دیتا ہے۔

جب سرٹیفکیٹ SNI کے ساتھ تبدیل ہوتا ہے تو `TlsAcceptor::accept_with_resolver` استعمال کیا جاتا ہے۔ یہ پہلے ClientHello کو پُول شدہ بلاک میں پڑھتا ہے، کلائنٹ کے فراہم کردہ ہوسٹ نام کے لیے ریزولوشن کال بیک کا انتظار کرتا ہے، اور پھر اسی بلاک کو ہینڈ شاکیں کو سونپ دیتا ہے، اس لیے خفیہ متن دوبارہ نہیں پڑھا جاتا۔ جب کال بیک `None` لوٹائے تو کنکشن `TlsError::NoCertificate` کے ساتھ ختم ہو جاتا ہے۔

درج ذیل مثال `examples/sni_resolver.rs` سے مطابقت رکھتی ہے:

```rust
//! ایک نقلی TLS کنکشن کے SNI سے سرور کی ترتیب پارس کرنا۔
//!
//! سرٹیفکیٹ پروسیس کے اندر بنایا جاتا ہے، ریزولوشن کال بیک کلائنٹ کے فراہم کردہ ہوسٹ نام کو دیکھ سکتا ہے، اور سرور ایک پیلوڈ پڑھنے کے بعد
//! کنکشن بند کر دیتا ہے۔ پورا عمل تعیناتی میموری بیک اینڈ پر چلتا ہے۔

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

/// خود دستخط شدہ سرٹیفکیٹ میں شامل سرور کا نام۔
const SERVER_NAME: &str = "tenant.example.com";

/// کلائنٹ کے بھیجے گئے بائٹس۔
const PAYLOAD: &[u8] = b"ping";

/// ایک ہی خود دستخط شدہ سرٹیفکیٹ کے لیے کلائنٹ اور سرور کی ترتیبیں تیار کرنا۔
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

`parse_client_hello_sni` ایک ہی اسلائس پارسر ظاہر کرتا ہے، جسے QUIC کے `CRYPTO` اسٹریم دوبارہ استعمال کر سکتے ہیں: اسے ClientHello کا ہینڈ شاکیں باڈی (ایک بائٹ قسم اور تین بائٹ لمبائی کے علاوہ) پاس کیا جاتا ہے، جو پہلا DNS نام پڑھتا ہے۔

کیشنگ کی حکمتِ عملی کا ذمہ دار کال کرنے والا فریق ہوتا ہے، اور [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) اس ہک کے اوپر سنگل کور سرٹیفکیٹ کیش فراہم کرتا ہے۔

کورنلے آف لوڈنگ فعال کرنے کے لیے، پہلے کیز ایکسٹرکشن آن کریں، پھر Linux بلڈ میں `ktls` فیچر فعال کریں:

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

## کرنل اَن لوڈنگ کی حالت

`TlsStream::ktls_state()` بتاتا ہے کہ یہ کنکشن کس مرحلے تک پہنچ چکا ہے، جبکہ `is_ktls_offloaded()` کا مطلب `ktls_state() == KtlsState::Offloaded` ہے:

- `Unsupported`: فی الحال اب بھی یوزر-اسٹیٹ TLS ہے—بِلڈ میں `ktls` شامل نہیں، ٹرانسپورٹ کو خام ڈسکرپٹر نہیں مل سکا، کرنل میں `tls` ماڈیول موجود نہیں، یا یوزر-اسٹیٹ اسٹیٹ مشین پر ابھی خالی نہ کیے گئے ریکارڈ موجود ہیں؛
- `CipherUnsupported`: طے شدہ سائفر سوٹ کے لیے کرنل ریکارڈ فارمیٹ موجود نہیں؛ اگرچہ کرنل دوسرے سوٹس کو اَن لوڈ کر سکتا ہو، تب بھی یہ یوزر-اسٹیٹ پر رہتا ہے؛
- `Offloaded`: کرنل نے ریکارڈ پروٹیکشن سنبھال لی ہے، اور یوزر-اسٹیٹ اسٹیٹ مشین کو آزاد کر دیا گیا ہے؛
- `Failed`: کلید منتقلی نے یوزر-اسٹیٹ اسٹیٹ مشین کو لے تو لیا، مگر انسٹالیشن ناکام ہو گئی؛ اس کے بعد کنکشن `ConnectionAborted` کے تحت خطا دیتا ہے۔

`hio_trait::Cap::ktls` "کمپائل ٹائم اور ڈٹیکشن ٹائم پر دستیابی" بیان کرتا ہے، جبکہ `KtlsState` "اس اسٹریم کے حقیقی مرحلے" کو ظاہر کرتا ہے؛ دونوں کو ملا کر استعمال نہ کریں۔ `USER_TLS_SIZE` ایک یوزر-اسٹیٹ کنکشن اسٹیٹ مشین کی زیادہ سے زیادہ بائٹ حد ہے، اور `user_tls_size` اس اسٹریم کے موجودہ استعمال کو لوٹاتا ہے؛ اَن لوڈنگ کے بعد یہ 0 ہو جاتا ہے۔

`ktls_version`، `ktls_cipher`، `ktls_key_of_secret` اور `ktls_key_of_raw` rustls ورژن، سائفر سوٹ اور ٹریفک کلید کو kTLS نمائندگی میں تبدیل کرنے کے طریقے ظاہر کرتے ہیں؛ انہیں صرف ڈرائیور سائیڈ کے انسٹالیشن پیرامیٹرز تیار کرتے وقت استعمال کیا جاتا ہے۔

rustls کنفیگ میں `alpn_protocols` سیٹ کرنے کے بعد، ہینڈشیک مکمل ہوتے ہی نیگوشیشن کا نتیجہ دیکھا جا سکتا ہے:

```rust
let proto = tls.alpn_protocol();
```

## ریڈ/رائٹ اسپلیٹ

ہینڈشیک مکمل ہونے کے بعد `TlsStream` کو دو حصوں میں تقسیم کیا جا سکتا ہے، تاکہ ریڈ اور رائٹ آزادانہ آگے بڑھ سکیں:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` صرف ایک `FnOnce(S) -> (R, W)` قبول کرتا ہے، اس لیے TLS لیئر کسی مخصوص سوکیٹ قسم پر انحصار نہیں کرتا، کوئی بھی کلائوس جو ٹرانسمیشن کو تقسیم کر سکتا ہے وہ قابلِ استعمال ہے۔

دونوں طرف TLS حالت اور دونوں سمتوں کے سنگل-کور لوکز شیئر ہوتے ہیں: انکرپٹڈ ڈیٹا ریڈ صرف ریڈ لوک استعمال کرتا ہے، ریکارڈ بھیجنے صرف رائٹ لوک استعمال کرتے ہیں، ایک طرف نیٹ ورک کی منتظر ہو تو دوسری طرف ابھی بھی بھیج سکتا ہے۔ ہر طرف `is_ktls_offloaded`، `user_tls_size` اور `alpn_protocol` فراہم کرتا ہے۔ اسپلیٹ کے بعد ALPN ایک بائٹ کیش سے جواب دیتا ہے، `h2` اور `http/1.1` کے علاوہ کے پروٹیکولز صرف اسپلیٹ سے پہلے `TlsStream` رپورٹ کرتا ہے۔

درج ذیل مکمل قابلِ عمل نمونہ `examples/tls_echo.rs` سے مطابقت رکھتا ہے:

```rust
//! TLS لسنر اور TLS کلائنٹ کے ذریعے ایک پیلوڈ کو ایچو کرنا۔
//!
//! پروگرام تعیناتی میموری بیک اینڈ پر چلتا ہے: سرٹیفکیٹ پروسیس کے اندر بنایا جاتا ہے، اور دونوں جانب ہینڈ شاکیں کو سنگل کور ایکزیکیوٹر
//! پول کر کے آگے بڑھاتا ہے، اس لیے ہر پلیٹ فارم پر پرنٹ ہونے والی پیلوڈ لمبائی یکساں رہتی ہے۔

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

/// خود دستخط شدہ سرٹیفکیٹ میں شامل سرور کا نام۔
const SERVER_NAME: &str = "localhost";

/// کلائنٹ کے بھیجے گئے اور واپس ملنے کی توقع والے بائٹس کی تعداد۔
const PAYLOAD_LEN: usize = 64 * 1024;

/// ایک ہی خود دستخط شدہ سرٹیفکیٹ کے لیے کلائنٹ اور سرور کی ترتیبیں تیار کرنا۔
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
    // سرور ایک کنکشن قبول کرتا ہے، ایک پیلوڈ پڑھتا ہے اور اسے جوں کا توں واپس بھیجتا ہے۔
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // کلائنٹ پہلے بند ہو جاتا ہے؛ اس سے پہلے ایچو کیا گیا ڈیٹا اب بھی پڑھا جا سکتا ہے۔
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

    // کلائنٹ کا بند ہونے کا اطلاع نامہ سرور کے پڑھنے کو ختم کرتا ہے، اور سرور ٹرانسپورٹ بند ہونے سے پہلے
    // اپنا بند ہونے کا اطلاع نامہ بھیجتا ہے۔
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## کارکردگی کے جائزے کی تفصیلات

${ ./bench/detail.md }
