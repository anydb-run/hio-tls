[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![الإنجليزية](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![الصينية المبسطة](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

ذاكرة التخزين المؤقت الديناميكية للشهادات أحادية النواة في hio.

يطلب مستمع TLS أو نقطة نهاية QUIC التكوين الخادمي من ذاكرة التخزين المؤقت وفقًا لاسم المضيف. لا يُحفَّز التحميل إلا مرة واحدة للمضيفات الباردة، ويُكمل التحميل عبر `CertLoader` الخاص بـ [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)؛ وتتشارك الطلبات المتزامنة لنفس اسم المضيف في هذا التحميل، بينما تغطي شهادة النطاق العام نسخة واحدة جميع نطاقاتها الفرعية من المستوى الأول.

لا تحتفظ ذاكرة التخزين المؤقت بأي بني أولية عابرة للأنوية: تُخزَّن الحالة في `Rc` و`RefCell` و`Cell`. ولا يُستخدَم `Arc` إلّا للتكوينات المشتركة التي يتطلبها منشئ rustls.

## الميزات الأساسية

- تحميل SNI عند الطلب: يتم التحميل عبر عقد `CertLoader` غير المتزامن الخاص بـ `hio_cert_trait`. لا تُحلَّل الشهادة إلّا مرة واحدة، وتُطابِق مفتاح graviola الخاصّي مع الشهادة الورقية، ويحتفظ كل إدخال بتكوينين خادميين: أحدهما لـ TCP والآخر لـ QUIC.
- حماية من انهمار التزامن: عند حدوث إصابات متزامنة غير مُصيفة لنفس اسم المضيف، يُنفَّذ التحميل مرةً واحدة فقط. لكل مضيف إشعار `Notify` واحد يُوقظ جميع المنتظرين، مع حدّ أقصى لجدول التحميلات قيد التنفيذ؛ عند تحرير خانة يتم إيقاظ جميع الطلبات المصطفّة، ولكل عملية تحميل مهلة زمنية.
- ذاكرة تخزين مؤقت سلبية مستقلة: تُخزَّن حالات «عدم وجود شهادة» و«انتهت الصلاحية فور التحميل» لمدة دقيقة واحدة؛ أمّا الأخطاء اللحظية في المُحمِّل فتستخدم فترة تراجع أقصر، ولا يُستدعى `remove` أبدًا.
- سياسة استبعاد افتراضية من نوع S3-FIFO: تدخل الإدخالات الجديدة إلى طابور صغير، وترقى الإدخالات المعاد استخدامها إلى الطابور الرئيسي، ولا تؤثر عمليات المسح البحت على الطابور الرئيسي؛ كما يمكن اختيار LRU، ويقيّد `max_cert_cnt` عدد إدخالات المضيفات.
- ل لانتهاء الصلاحية مساران: عند إصابة إدخال تجاوز `not_after`، يُزال ويُبلَّغ المُحمِّل لإعادة تحميله؛ وإن بقيت الشهادة منتهية بعد إعادة التحميل، يُبلَّغ المُحمِّل مرة أخرى وتُسجَّل الحالة في ذاكرة التخزين المؤقت السلبية. ويتولّى خيط مسح لكل نواة إزالة الإدخالات التي ستنتهي صلاحيتها خلال يوم واحد، والإبلاغ عن الشهادات المنتهية، وتنظيف الإدخالات الخاملة وذاكرة التخزين المؤقت السلبية.
- تغطي شهادات النطاق العام جميع نطاقاتها الفرعية من المستوى الأول، بينما يُحلَّل النطاق الأعلى على حدة؛ وتستجيب شهادات النطاق الافتراضي لأي مضيف، بما في ذلك العملاء الذين لم يرسلوا SNI.
- يتشارك `resolve_tcp` و`resolve_quic` في نفس مجموعة الإدخالات، لكنهما يُرجعان تكوينات قوائم ALPN الخاصة بكلٍّ منهما؛ وقبل أن تُنشِر الأنوية الأُخرى شهادات التجديد، يمكن استخدام `invalidate` للتخلّي عن هذا المضيف وإجاباته السلبية والإدخال الافتراضي المشترك. يخدم الإدخال الافتراضي جميع المضيفين، لذا فإنّ المضيفين الآخرين الذين يعتمدون عليه سيُعيدون التحميل عند المرة التالية من الحلّ.
- يحلَّل تاريخ انتهاء الشهادة الورقية بواسطة قارئ DER مكتوب بلغة Rust البحتة، ويدعم `UTCTime` و`GeneralizedTime` وفقًا لـ RFC 5280؛ وتُحسب بصمة الشهادة الورقية باستخدام SHA-256 الخاص بـ graviola.
- من خلال `ExecClock`، يُقْرَأ مباشرةً التوقيت الجداري ذو الحبيبات الخشنة المخزَّن مؤقتًا لدى منفّذ `hio` الحالي (مع الرجوع إلى ساعة النظام في غياب بيئة التشغيل)، تفاديًا للاستدعاءات المتكررة لنظام التشغيل على مساري المصافحة والمسح.
- تُفتَح الوحدات الفرعية `bundle` (`prepare`، `chain_der`، `key_der`، `server_config_builder`، `build_server_config`، `build_ktls_server_cfg`، `build_cfg`) و`client` (`ClientVerifyMode`، `client_config_builder`، `load_system_root_store`، `load_pem_root_store`، `NoVerify`، `VerifyChain`، `client_config`، `tls_connector`) لإعادة استخدامها منسجمًا مع المكوّنات اللاحقة في تحليل الشهادات، وتكوينات خادم kTLS، والتحقق من ثقة العميل عبر `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## التكوين

السياسة الأولية لـ `CertStoreCfg::new`:

- تُستخدَم `EvictPolicy::S3Fifo` افتراضيًا.
- توجد حدود قصوى لعدد إدخالات النطاقات الدقيقة والعامة، ولا يُفعَّل عمر الخمول افتراضيًا.
- توجد حدّ أقصى لعدد التحميلات الجارية، وحدّ زمني لكل عملية تحميل.
- لإجابات النفي مدة صلاحية، وتُستخدَم مدة أقصر للإخفاقات اللحظية، ولكلٍّ منهما حدّ أقصى للعدد.
- المدة التي تسبق انتهاء الصلاحية والتي يُزال فيها الإدخال، والفاصل الزمني بين عمليات المسح الخلفية.
- قوائم ALPN الخاصة بـ TCP وQUIC فارغة افتراضيًا، ويجب تعيينها صراحةً.

## الاستخدام

يتوافق المثال التالي مع `examples/static_cert.rs`.

```rust
//! توفير نفس شهادة المِثبَت لـ TCP وQUIC عبر ذاكرة التخزين المؤقت.
//!
//! يستجيب النطاق الافتراضي للمضيفات المسماة والعملاء الذين لم يرسلوا SNI معًا،
//! وتُنتج ذاكرة التخزين المؤقت من تحميل واحد تكوينات TCP وQUIC الخادمية بقائمتي ALPN الخاصتين بكل منهما.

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
