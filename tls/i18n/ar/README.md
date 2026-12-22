# hio_tls

طبقة TLS الخاصة بـ hio. تدير مباشرةً آلة الحالات عديمة المخزن المؤقت التابعة لـ [rustls](https://docs.rs/rustls)، وتعمل فوق أي تدفق من نوع `AsyncReadRentVec + AsyncWriteRentVec`، دون الاحتفاظ بمخزن مؤقت ثابت للإرسال والاستقبال بحجم 16 كيلوبايت لكل اتصال.

بعد قراءة النص المشفر في كتلة من حوض المُخزِّنين يُسلَّم النصّ محليًا لمعالجته بواسطة rustls، ويُكتَب النصّ السائر المفكَّك مباشرةً في مُخزّن المُستدعي؛ وعند نفاد الكتلة يُعادها إلى الحوض فورًا. اتصالات البقاء الحيّة الخاملة لا تشغل أي كتلة مُخزّن، وحجم آلة الحالة في حالة المستخدم يقارب 1.2 KB.

لا تُفعَّل هذه الميزة افتراضيًا. عند تمكين `ktls` على Linux، تُسلَّم مفاتيح التشفير والإرسال إلى النواة فور اكتمال المصافحة: تُنقل حماية السجلات إلى المقبس، ويصل استخدام ذاكرة TLS في وضع المستخدم إلى صفر، فتصبح أدوات الإرسال عديمة النسخ مثل `send_file` قادرةً على العمل مباشرةً على الاتصال المشفر. وتُبلّغ `ktls_compiled()` وقت التجميع عما إذا كانت البنية الحالية تدعم هذه القدرة، دون استكشاف النواة.

## تقييم الأداء

${ ./bench.md }

## الميزات الأساسية

- آلة حالة بدون مُخزِّنات: الاحتفاظ بالاتصال بحالة rustls وجدول المفاتيح فقط، دون مُخزِّنين مزدوجين قابلين للتوسّع للسجّلات.
- صفر استهلاك في الخمول: نافذة النص المشفر (`rx_buf`) والنصّ السائر المؤقَّت (`PlainBuf`) كتلتان مستقلّتان تُطلَبان عند الحاجة؛ عند إفراغ أيٍّ منهما أو خموله يُعاد فورًا إلى `BufPool`، ويعود `live_block_cnt` إلى 0؛ وتبدأ نافذة النص المشفر من 4 KB وتكبر عند الحاجة.
- القراءة والكتابة التدفقية على مستوى السجل: تُعالج كل عملية قراءة سجلاً واحداً، بينما تُقسَّم الكتابة ذات المخزن المؤقت الكبير تلقائياً إلى عدة سجلات وتُرسَل دفعةً واحدة ضمن استدعاء واحد بحجم أقصى 64 كيلوبايت. ويُكتب النص المشفر المجمع ككتلة واحدة من مجمع الذاكرة عبر استدعاء واحد لـ `write_all`، أما ما يتبقى من النص الصريح في المخزن المؤقت الصغير فيُحتفظ به مؤقتاً حتى عملية القراءة التالية؛ وعندما تمتلئ نافذة التخزين المؤقت أيضاً، تُترك السجلات التي فكّت rustls تشفيرها بالفعل حتى القراءة التالية، ولا تنتظر بدلاً من ذلك اكتمال الإرسال.
- إغلاق نصف نظيف: دالة `shutdown` في مسار المستخدم تُرسل `close_notify` أولًا ثم تُغلق اتجاه الكتابة على المستوى السفلي؛ بعد إغلاق الطرف الآخر تُعيد القراءة 0، وعند القطع غير المتوقَّع تُبلَّغ `UnexpectedEof`.
- إلغاء التحميل إلى النواة: عند استخدام ميزة `ktls`، يُبلّغ `AsKtlsFd` الخاص بالنقل عن `ktls_supported()` وعن واصف الملف الخام؛ وعند اكتمال المصافحة وعدم وجود بيانات متبقية، تُسلَّم المفاتيح إلى `install_ktls` الخاص بالبرنامج التشغيلي، فيقوم بتثبيت kTLS. وإن لم يدعم النقل أو النواة ذلك، يبقى النظام بسلاسة في وضع المستخدم. ولا تعتمد هذه الحزمة مباشرةً على `hio_linux_sys`.
- التمرير الشفاف وفصل الاقتران: يُمرِّر `TlsStream` بيانات `AsDriverSock`، ويمكن لـ `hio_fs::send_file` الكتابة مباشرةً على تدفق TLS. ولا ترتبط هذه الحزمة مباشرةً بميزة الاستماع المجمع أثناء الخمول؛ إذ يمكن للمستدعي، عند الخمول، استرداد `TcpStream` و`TlsState` الأساسيين عبر `into_parts` / `from_parts` وتسليمهما إلى `hio_tcp::idle::IdleTcpSet` لإدارتهما.
- تفاوض ALPN: تُرجِع `alpn_protocol` بروتوكول التطبيق المختار أثناء المصافحة. وتُخزَّن البروتوكولات الشائعة والبروتوكولات المخصصة التي لا يتجاوز طولها 14 حرفًا بشكل مدمج ضمن 16 بايت، بينما تُحوَّل البروتوكولات الأطول تلقائيًا إلى تخزين نحيف. ويظلّ `TlsStream` و`TlsSplit` و`TlsState` محفوظةً بالكامل حتى بعد إلغاء التحميل إلى النواة.
- الحفاظ على دقة الأخطاء: تحمل `TlsError::Io` مباشرةً `hio_trait::IoError`، فلا تُفقد أنواع الأخطاء الأساسية ورموزها الأصلية عند تحويلها إلى `io::Error`، كما لا يتطلب هذا التحويل تخصيص ذاكرة.
- الانقسام ثنائي الاتجاه: تقسم `into_split_with` الاتصال إلى `TlsReadHalf` و`TlsWriteHalf` وفقًا للإغلاق الذي يقدمه المستدعي. ويشير كلاهما إلى `TlsSplit<R, W>`، ويتشاركان نفس حالة TLS، مع وجود بوابة أحادية النواة لكل اتجاه، ما يسمح بالتقدم المتزامن في القراءة والكتابة. ويوفّر `TlsSplit` دوال `is_ktls_offloaded` و`user_tls_size` و`alpn_protocol`.

## الدلالات بعد الإسناد إلى النواة

بعد إسناد حماية السجّلات إلى النواة، لا تُحلِّل حالة المستخدم أي سجلّ TLS بعد ذلك، مما ينتج عنه ثلاث اختلافات:

- يتعرّف مسار Linux kTLS على تنبيه TLS `close_notify` المكوّن من بايتين ويستهلكه، فيحوّل `EIO` الناتج عن الإغلاق الطبيعي للطرف الآخر إلى EOF بصيغة `Ok(0)` مع الاحتفاظ بباقي أخطاء `EIO` الحقيقية. أما سجلات التحكم الأخرى غير المعالجة (مثل `NewSessionTicket` في TLS 1.3) فتظلّ متاحة عبر `EIO`. وإذا قرأ الطرف الآخر البيانات باستخدام `recv`/`read` العادية في خادم أُزيل تحميله، فيجب ضبط `send_tls13_tickets = 0`.
- لا تستطيع النواة إرسال `close_notify` بشكل استباقي، و`shutdown` بعد الإسناد لا يُغلق إلا نصفًا من TCP.
- يُحرَّر `KeyUpdate` ومخزّن تذاكر الجلسة المؤقّت مع آلة الحالة في وضع المستخدم. وتقوم النواة بفك تشفير السجلات، فلا تعود `KeyUpdate` أو `NewSessionTicket` إلى وضع المستخدم، كما لا توجد واجهة في kTLS لتثبيت مفاتيح جديدة. ولذلك لا يتّبع الاتصال بعد إلغاء التحميل تحديثات `KeyUpdate`، ولا يتتبع حدود السرية الخاصة بمجموعات التشفير. ويجب على الاتصالات طويلة الأمد إعادة إنشائها قبل الوصول إلى هذه الحدود، أو إبقاؤها ضمن TLS في وضع المستخدم.

## تخطيط الملفات

- `src/stream/`: تحتوي على `TlsConnector` و`TlsAcceptor` و`TlsStream` و`TlsReadHalf` و`TlsWriteHalf` و`TlsIo` و`SecretExtract` و`KtlsState`. وهي مقسّمة حسب المسؤوليات إلى `connector.rs` (نقاط الدخول للعميل والخادم)، و`state.rs` (آلة الحالة ونافذة السجلات)، و`record/` (تشفير وفك تشفير السجلات: `mod.rs` للتوجيه، و`decrypt.rs` لفك التشفير، و`encrypt.rs` للتشفير)، و`drive.rs` (محرك النقل)، و`rw.rs` (نقل القراءة والكتابة)، و`handshake.rs` (المصافحة والتحديث والإغلاق)، و`split.rs` (`TlsSplit` ونصفَي القراءة والكتابة)، و`sni.rs` (استكشاف ClientHello SNI المتزايد ومحلّل الشرائح)، و`ktls.rs` (إلغاء التحميل إلى النواة)، و`idle.rs` (`TlsState` ونقاط تجميع/فك التجميع).
- `src/ktls.rs`: تحويل مفاتيح حركة المرور إلى `KtlsKey` باستخدام Rust خالص. أما استكشاف إلغاء التحميل وتثبيته على المقبس فينتميان إلى عقد نقل `AsKtlsFd`، ولا تُسمّي هذه الحزمة حزمة المنصة.
- `src/error.rs`: `TlsError` وطرق تحويله إلى `io::Error`؛ ويحافظ متغيّر `Io` على `hio_trait::IoError` كما هو دون تعديل.
- `examples/tls_echo.rs`: عرض كامل للمصافحة وإعادة الإرسال والإغلاق؛ و`examples/sni_resolver.rs`: عرض للمصافحة التي تُقدَّم إعداداتها عبر استدعاء استرجاع تحليل SNI.

## الاستخدام والواجهات

يستخدم العميل `TlsConnector::connect`، بينما يستخدم الخادم `TlsAcceptor::accept`. ويقبل كلاهما أي تدفق يطبّق `TlsIo`، كما يمكن نسخهما؛ ويوفّر `Rc<BufPool>` الممرَّر عند الإنشاء نافذةً لكل تدفق، ويتشارك مع المخزن المؤقت الأساسي نفس آلية الاسترداد التي تعمل بمعدّل 1 هرتز.

في البنى العادية، تعادل `TlsIo` النوع `AsyncReadRentVec + AsyncWriteRentVec`؛ أما على Linux عند تمكين `ktls`، فيُشترط أيضًا تطبيق `AsKtlsFd`. وتُرجِع `TlsStream::get_ref` مرجعًا إلى النقل الأساسي.

عند تغيُّر الشهادة مع SNI، يُستخدَم `TlsAcceptor::accept_with_resolver`. يقرأ أول ClientHello في كتلة مُجمَّعة، ينتظر استدعاءً استرجاعيًا للتفكيك باستخدام اسم المضيف الذي قدَّمه العميل، ثم يمرر الكتلة نفسها إلى المصافحة، فلا يُعاد قراءة النص المشفَّر. عند إرجاع الاستدعاء الاسترجاعي `None`، ينتهي الاتصال بـ `TlsError::NoCertificate`.

يتوافق المثال التالي مع `examples/sni_resolver.rs`:

```rust
//! تحليل تكوين الخادم من SNI اتصال TLS محاكى.
//!
//! تُنشأ الشهادة داخل العملية، ويمكن للاستدعاء الاسترجاعي الخاص بالتفكيك رؤية اسم المضيف الذي قدَّمه العميل، يقرأ الخادم حمولةً واحدة ثم
//! يُغلق الاتصال. تُنفَّذ العملية كاملةً على خلفية ذاكرة حتمية.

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

/// اسم الخادم المرفق بالشهادة ذاتية التوقيع.
const SERVER_NAME: &str = "tenant.example.com";

/// البايتات التي يرسلها العميل.
const PAYLOAD: &[u8] = b"ping";

/// تكوينات العميل والخادم المُنشأة بالشهادة ذاتية التوقيع نفسها.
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

يكشف `parse_client_hello_sni` عن محلل الشرائح نفسه لإعادة استخدامُه في تدفق `CRYPTO` الخاص بـ QUIC: يُمرَّر إليه جسم مصافحة ClientHello (بدون بايت النوع وبايتات الطول الثلاثة)، فيقرأ أول اسم DNS.

تقع سياسة التخزين المؤقت على عاتق المستدعي، وتوفِّر [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ذاكرة مؤقتة أحادية النواة للشهادات فوق هذا الخطاف.

لتمكين الإسناد إلى النواة، يُفعَّل استخراج المفاتيح أولًا ثم تُمَكَّن ميزة `ktls` في بناء Linux:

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

## حالة تفريغ النواة

يُرجع `TlsStream::ktls_state()` المرحلة التي بلغها هذا الاتصال، و`is_ktls_offloaded()` تكافئ `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: لا يزال الاتصال على مستوى المستخدم — لا يتضمن البناء `ktls`، أو لا يستطيع النقل الحصول على واصف خام، أو تفتقر النواة إلى وحدة `tls`، أو ما تزال آلة الحالة على مستوى المستخدم تحتفظ بسجلات لم تُفرَّغ بعد؛
- `CipherUnsupported`: لا توجد صيغة سجل في النواة لمجموعة التشفير المتفاوض عليها، فيبقى الاتصال على مستوى المستخدم حتى لو كانت النواة قادرة على تفريغ مجموعات تشفير أخرى؛
- `Offloaded`: تولَّت النواة حماية السجلات، وأُفرِغت آلة الحالة على مستوى المستخدم؛
- `Failed`: استحوذ تسليم المفاتيح على آلة الحالة على مستوى المستخدم لكن فشل التثبيت، ويبدأ الاتصال من الآن بالإبلاغ عن `ConnectionAborted`.

يصف `hio_trait::Cap::ktls` التوفر في وقت التجميع واكتشاف الميزات، بينما يصف `KtlsState` المرحلة التي وصلت إليها هذه التدفقة فعليًا؛ لا تخلط بينهما. `USER_TLS_SIZE` هو الحد الأقصى لعدد البايتات في آلة حالة اتصال المستخدم، وتُرجع `user_tls_size` الحجم الذي تشغله هذه التدفقة حاليًا، ويصبح 0 بعد إلغاء التحميل.

تكشف `ktls_version` و`ktls_cipher` و`ktls_key_of_secret` و`ktls_key_of_raw` عن تحويلات إصدار rustls وحزمة التشفير ومفاتيح حركة المرور إلى تمثيل kTLS؛ ولا تُستخدم إلا عند بناء معلمات التثبيت بجهة السائق.

بعد ضبط `alpn_protocols` في إعدادات rustls، يمكن استعلام نتيجة المفاوضة فور انتهاء المصافحة:

```rust
let proto = tls.alpn_protocol();
```

## تقسيم القراءة والكتابة

بعد إتمام المصافحة يمكن تقسيم `TlsStream` إلى نصفين ليتدقّما القراءة والكتابة كلٌّ على حدى:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

يقبل `into_split_with` دالة مغلقة واحدة من نوع `FnOnce(S) -> (R, W)`، لذا لا تعتمد طبقة TLS على نوع مقبس محدّد، بل أي دالة مغلقة تقسِّم الناقل تصلح.

يتشارك النصفان حالة TLS وبوابات الحصر الأحادية النواة للاتجاهين: قراءة النص المشفر تشغل بوابة القراءة فقط، وإرسال السجّلات تشغل بوابة الكتابة فقط، فبينما ينتظر أحد الطرفين الشبكة يستطيع الآخر الإرسال. كل نصف يوفّر `is_ktls_offloaded` و`user_tls_size` و`alpn_protocol`. ALPN بعد التقسيم يُجاب عنه بخزّان بايت واحد، والبروتوكولات خارج `h2` و`http/1.1` يُبلَّغ عنها `TlsStream` فقط قبل التقسيم.

المتصفّلة الكاملة القابلة للتشغيل أدناه تُقابل `examples/tls_echo.rs`:

```rust
//! يُعيد صدى حمولة عبر مستمع TLS وعميل TLS.
//!
//! يعمل البرنامج على خلفية ذاكرة حتمية: تُنشأ الشهادات داخل العملية، ويُنفَّذ المصافحة على الطرفين بواسطة منفذ أحادي النواة
//! بالتتابع (استطلاع دوري)، لذا يكون طول الحمولة المطبوع متطابقًا على جميع المنصات.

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

/// اسم الخادم المرفق في الشهادة ذاتية التوقيع.
const SERVER_NAME: &str = "localhost";

/// عدد البايتات التي يرسلها العميل ويتوقع استعادتها.
const PAYLOAD_LEN: usize = 64 * 1024;

/// تكوينات العميل والخادم لبناء نفس الشهادة ذاتية التوقيع.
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
    // يقبل الخادم اتصالًا ويقرأ حمولة ويعيد إرسالها كما هي.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // يُغلق العميل أولًا؛ وقبل ذلك تظل البيانات المُصدَّّة قابلة للقراءة.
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

    // يُنهي إشعار إغلاق العميل قراءة الخادم، ويقوم الخادم قبل إنهاء الإرسال
    // بإصدار إشعار الإغلاق الخاص به.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## تفاصيل تقييم الأداء

${ ./bench/detail.md }
