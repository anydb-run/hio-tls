[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![انگریزی](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![سادہ چینی](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio کا سنگل کور متحرک سرٹیفکیٹ کیش۔

TLS لسنر یا QUIC اینڈ پوائنٹ ہوسٹ نام کے مطابق کیش سے سرور کنفیگریشن حاصل کرتے ہیں۔ ٹھنڈا ہوسٹ نام صرف ایک بار لوڈنگ ٹرگر کرتا ہے، اور یہ لوڈنگ [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) کے `CertLoader` کے ذریعے مکمل ہوتی ہے؛ ایک ہی ہوسٹ نام کی متوازی درخواستیں اس لوڈنگ کو شیئر کرتی ہیں، جبکہ وائلڈ کارڈ ڈومین سرٹیفکیٹ اپنی تمام سنگل لیول سب ڈومینز پر ایک ہی کاپی سے حاوی ہو جاتا ہے۔

کیش کراس کور پرائمیٹوز برقرار نہیں رکھتا: حالت `Rc`، `RefCell` اور `Cell` میں رکھی جاتی ہے۔ صرف rustls کنسٹرکٹر کے مطلوبہ مشترکہ کنفیگریشن کو `Arc` استعمال ہوتا ہے۔

## بنیادی خصوصیات

- طلب کے مطابق SNI لوڈنگ: `hio_cert_trait` کے ایسینک `CertLoader` معاہدے کے ذریعے لوڈ کی جاتی ہے۔ سرٹیفکیٹ صرف ایک بار پارس ہوتا ہے، پرائیویٹ کی کو graviola فراہم کنندہ کے ذریعے ایف سرٹیفکیٹ سے ملا ہوتا ہے، اور ہر اندراج میں TCP اور QUIC دونوں کی سرور کنفیگریشن محفوظ رہتی ہے۔
- کنکارنسی پینتھرو تحفظ: ایک ہی ہوسٹ نام کے کنکارنٹ میز صرف ایک بار لوڈ کیا جاتا ہے۔ ہر ہوسٹ کے لیے ایک `Notify` تمام منتظرین کو بیدار کرتا ہے؛ زیرِ عمل لوڈنگ ٹیبل کی حد مقرر ہے، سلاٹ خالی ہونے پر قطار میں موجود تمام درخواستوں کو بیدار کیا جاتا ہے، اور ہر لوڈنگ کے لیے ٹائم آؤٹ مقرر ہے۔
- الگ نیگیٹو کیش: سرٹیفکیٹ نہ ہونا اور "لوڈ ہوتے ہی منقضی" ایک منٹ تک کیش میں رہتا ہے؛ لوڈر کی فوری خرابیوں کے لیے مختصر بیک آف استعمال ہوتا ہے، اور `remove` کبھی کال نہیں کیا جاتا۔
- بطور ڈیفالٹ S3-FIFO اویکشن: نئے اندراج چھوٹی قطار میں داخل ہوتے ہیں، دوبارہ استعمال ہونے والے اندراج مرکزی قطار میں ترقی پاتے ہیں، اور محض اسکیننگ مرکزی قطار کو متاثر نہیں کرتی؛ LRU بھی منتخب کیا جا سکتا ہے، جبکہ `max_cert_cnt` ہوسٹ اندراجات کی تعداد محدود کرتا ہے۔
- انقضاء کے دو راستے ہیں: جب `not_after` سے آگے کا اندراج ملے تو اسے ہٹا کر لوڈر کو اطلاع دی جاتی ہے اور ایک بار دوبارہ لوڈ کیا جاتا ہے؛ اگر دوبارہ لوڈنگ پر بھی سرٹیفکیٹ منقضی ہو تو دوبارہ اطلاع دی جاتی ہے اور اسے نیگیٹو کیش میں لکھا جاتا ہے۔ ہر کور پر ایک اسکیننگ کو روٹین ایسے اندراجات ہٹاتی ہے جو ایک دن کے اندر منقضی ہونے والے ہیں، منقضی سرٹیفکیٹس کی اطلاع دیتی ہے، اور غیر سرگرم اندراجات اور نیگیٹو کیش صاف کرتی ہے۔
- وائلڈ کارڈ ڈومین سرٹیفکیٹ تمام سنگل لیول سب ڈومینز پر حاوی ہوتا ہے، جبکہ ٹاپ لیول ڈومین الگ پارس ہوتا ہے؛ ڈیفالٹ اسکوپ سرٹیفکیٹ کسی بھی ہوسٹ کو جواب دیتا ہے، حتیٰ کہ ان کلائنٹس کو بھی جنہوں نے SNI نہیں بھیجا۔
- `resolve_tcp` اور `resolve_quic` اسی انٹری کو شیئر کرتے ہیں، لیکن ہر ایک کو اپنے ALPN لسٹ کی ترتیب واپس ملتی ہے؛ دوسرے کورز کی جانب سے سرٹیفکیٹ کی تجدید جاری کیے جانے سے پہلے `invalidate` کے ذریعے اس ہوسٹ، اس کے نفی جواب اور شیئر کردہ ڈیفالٹ انٹری کو حذف کیا جا سکتا ہے۔ ڈیفالٹ انٹری تمام ہوسٹس کو سروس فراہم کرتی ہے، اس لیے اس پر انحصار کرنے والے دیگر ہوسٹس بھی اگلی بار تحلیل کرتے وقت دوبارہ لوڈ کیے جائیں گے۔
- ایف سرٹیفکیٹ کی مدتِ اعتبار خالص Rust کے DER ریڈر کے ذریعے پارس ہوتی ہے، جو RFC 5280 کے `UTCTime` اور `GeneralizedTime` دونوں کو سپورٹ کرتا ہے؛ ایف سرٹیفکیٹ کا فنگر پرنٹ graviola کے SHA-256 سے بنایا جاتا ہے۔
- `ExecClock` کے ذریعے موجودہ `hio` ایکزیکیوٹر کی کیش شدہ بھاری پیمانے کی وال کلک براہِ راست پڑھیں (اگر رن ٹائم نہ ہو تو سسٹم کلک پر واپسی کریں)، تاکہ ہینڈ شاکیں اور اسکیننگ راستوں پر بار بار سسٹم کالز سے اجتناب کیا جا سکے۔
- ذیلی ماڈیول `bundle`（`prepare`، `chain_der`، `key_der`، `server_config_builder`، `build_server_config`، `build_ktls_server_cfg`، `build_cfg`） اور `client`（`ClientVerifyMode`، `client_config_builder`، `load_system_root_store`، `load_pem_root_store`، `NoVerify`، `VerifyChain`، `client_config`، `tls_connector`） کو عوامی قرار دیں، تاکہ زیریں درجے کے ماڈیول سرٹیفکیٹ پارسنگ، kTLS سرور کنفیگریشن، اور `SSL_CERT_FILE`/`SSL_CERT_DIR` کے ذریعے کلائنٹ اعتماد کی جانچ کو دوبارہ استعمال کر سکیں۔

## کنفیگریشن

`CertStoreCfg::new` کی ابتدائی پالیسی:

- بطور ڈیفالٹ `EvictPolicy::S3Fifo` استعمال ہوتا ہے۔
- بالکل مطابق اور وائلڈ کارڈ ڈومین اندراجات کی تعداد محدود ہے، جبکہ غیر سرگرمی کی مدت بطور ڈیفالٹ فعال نہیں ہوتی۔
- زیرِ عمل لوڈنگز کی تعداد محدود ہے اور ہر لوڈنگ کا ٹائم آؤٹ بھی مقرر ہے۔
- نفی جوابات کی مدتِ بقا ہوتی ہے، اور فوری ناکامیوں کے لیے یہ مدت مختصر ہوتی ہے؛ دونوں کی تعداد الگ الگ محدود ہے۔
- اسکیننگ منقضی ہونے سے کتنی پہلے اندراجات ہٹاتی ہے، اور بیک گراؤنڈ اسکیننگ کا وقفہ۔
- TCP اور QUIC کی ALPN لسٹس بطور ڈیفالٹ خالی ہوتی ہیں اور انہیں واضح طور پر مقرر کرنا ضروری ہے۔

## استعمال

درج ذیل مثال `examples/static_cert.rs` سے مطابقت رکھتی ہے۔

```rust
//! کیش کے ذریعے TCP اور QUIC دونوں کو ایک ہی فکسچر سرٹیفکیٹ فراہم کیا جاتا ہے۔
//!
//! ڈیفالٹ اسکوپ نام والے ہوسٹس اور SNI نہیں بھیجنے والے کلائنٹس دونوں کو جواب دیتا ہے،
//! کیش ایک ہی لوڈنگ سے ان دونوں کے لیے الگ ALPN لسٹس والے TCP اور QUIC سرور کنفیگریشن تیار کرتی ہے۔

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
