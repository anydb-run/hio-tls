[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![အင်္ဂလိပ်](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![တရုတ်ရှင်းလင်း](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio ၏ single-core ဒိုင်းနမစ် ဆန်းတကျစာချုပ် ကက်ရှ်။

TLS listener သို့မဟုတ် QUIC endpoint များသည် hostname အလိုက် ကက်ရှ်ထဲမှ server-side configuration ကို တောင်းယူသည်။ ကူးလဲသော hostname များသည် လုပ်ဆောင်မှုတစ်ကြိမ်တည်းသာ လှုံ့ဆော်ပြီး၊ လုပ်ဆောင်မှုကို [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) ၏ `CertLoader` ဖြင့် ပြီးမြောက်စေသည်။ hostname တစ်ခုတည်းအတွက် တစ်ပြိုင်နက်တည်း တောင်းဆိုမှုများသည် ဤလုပ်ဆောင်မှုကို မျှဝေပြီး၊ ဝန်းကျင်ဒိုမိန်းဆန်းတကျစာချုပ်များက ယင်းတို့၏ အဆင့်တစ်ခုသာရှိသော subdomain အားလုံးကို ဖုံးအုပ်သည်။

ကက်ရှ်သည် cross-core primitive များကို မထိန်းသိမ်းပေ။ အခြေအနေများကို `Rc`၊ `RefCell` နှင့် `Cell` တို့တွင် ထားရှိသည်။ rustls constructor မှ တောင်းဆိုသော shared configuration များတွင်သာ `Arc` ကို အသုံးပြုသည်။

## အဓိကလက္ခဏာများ

- လိုအပ်သည့်အခါ SNI လုပ်ဆောင်ခြင်း—`hio_cert_trait` ၏ async `CertLoader` contract မှတစ်ဆင့် လုပ်ဆောင်သည်။ ဆန်းတကျစာချုပ်ကို တစ်ကြိမ်တည်းသာ ဖတ်ရှုပြီး၊ private key ကို graviola provider မှ leaf certificate နှင့် ညှိပေါင်းသည်။ entry တစ်ခုစီတွင် TCP နှင့် QUIC server-side configuration နှစ်မျိုးစလုံးကို တစ်ပြိုင်နက် ထိန်းသိမ်းထားသည်။
- တစ်ပြိုင်နက် miss ကာကွယ်ရေး — အတူတူ host name ၏ တစ်ပြိုင်နက် miss များကို load တစ်ကြိမ်သာ လုပ်ဆောင်မည်။ host တစ်ခုစီအတွက် `Notify` တစ်ခုဖြင့် စောင့်ဆိုင်းနေသူအားလုံးကို နိုးဆော်မည်၊ လုပ်ဆောင်နေသော load table တွင် အများဆုံးအကန့်အသတ်ရှိပြီး slot ပြန်လည်လွှတ်ပေးသည့်အခါ စင်္ကြံတွင် စောင့်နေသော request အားလုံးကို နိုးဆော်မည်၊ load တစ်ကြိမ်လျှင် timeout ရှိသည်။
- သီးသန့် negative cache—ဆန်းတကျစာချုပ်မရှိခြင်းနှင့် "တင်ပြီးချင်း သက်တမ်းကုန်" cache များကို တစ်မိနစ်ကြာ ထိန်းသိမ်းသည်။ loader ၏ ချက်ချင်းဖြစ်ပေါ်သော အမှားများတွင် ပိုတိုသော backoff ကို အသုံးပြုပြီး၊ `remove` ကို မည်သည့်အခါမှ မခေါ်ဆိုပေ။
- ပုံမှန် S3-FIFO ဖယ်ရှားမှု—အသစ်ထည့်သွင်းသော entry များကို အသေးစား queue ထဲသို့ ထည့်သွင်းပြီး၊ ပြန်လည်အသုံးပြုသော entry များကို main queue ထဲသို့ မြှင့်တင်သည်။ သန့်စင်စစ်ဆေးမှုသက်သက်ဖြင့် main queue ကို မညစ်ညမ်းစေပေ။ LRU ကိုလည်း ရွေးချယ်နိုင်ပြီး၊ `max_cert_cnt` ဖင့် host entry အရေအတွက်ကို ကန့်သတ်သည်။
- သက်တမ်းကုန်ခြင်းတွင် လမ်းကြောင်းနှစ်ခုရှိသည်။ `not_after` ကို ကျော်လွန်ပြီးသော entry ကို တွေ့ရှိသည့်အခါ ဖယ်ရှားပြီး loader ထံ ပြန်လည်အသိပေးကာ တစ်ကြိမ်ပြန်တင်သည်။ ပြန်တင်ခြင်းတွင်လည်း expired certificate ဖြစ်နေပါက ထပ်မံအသိပေးပြီး negative cache ထဲသို့ ရေးသွင်းသည်။ core တစ်ခုစီတွင် scan coroutine တစ်ခုစီသည် တစ်ရက်အတွင်း သက်တမ်းကုန်တော့မည့် entry များကို ဖယ်ရှားရန်၊ expired certificate များကို ပြန်လည်အသိပေးရန်နှင့် idle entry များ၊ negative cache များကို သန့်စင်ရန် တာဝန်ရှိသည်။
- ဝန်းကျင်ဒိုမိန်းဆန်းတကျစာချုပ်များသည် အဆင့်တစ်ခုသာရှိသော subdomain အားလုံးကို ဖုံးအုပ်ပြီး၊ top-level domain ကို သီးခြားဖတ်ရှုသည်။ ပုံမှန် scope certificate များသည် SNI မပို့သော client များအပါအဝင် မည်သည့် host မဆိုကို တုံ့ပြန်နိုင်သည်။
- `resolve_tcp` နှင့် `resolve_quic` တို့သည် entry တစ်စုကို မျှဝေသော်လည်း ၎င်းတို့၏ ALPN စာရင်းနှင့် သက်ဆိုင်ရာ configuration ကို သီးခြားပြန်ပေးသည်။ အခြား core များက certificate အသစ် ထုတ်ပြန်မပေးမီ `invalidate` ဖြင့် ထို host၊ ၎င်း၏ negative answer နှင့် မျှဝေထားသော default entry တို့ကို ဖျက်ပစ်နိုင်သည်။ default entry သည် host အားလုံးကို ဝန်ဆောင်မှုပေးသောကြောင့် ၎င်းအပေါ် မှီခိုနေသော အခြား host များသည်လည်း နောက်တစ်ကြိမ် resolve လုပ်သည့်အခါ ပြန်လည် load လုပ်မည်။
- leaf certificate ၏ သက်တမ်းကို Rust သက်သား DER reader က ဖတ်ရှုပြီး RFC 5280 ၏ `UTCTime` နှင့် `GeneralizedTime` တို့ကို ပံ့ပိုးသည်။ leaf certificate fingerprint ကို graviola ၏ SHA-256 ဖင့် အသုံးပြုသည်။
- `ExecClock` မှတစ်ဆင့် လက်ရှိ `hio` အက်ဆက်တာ၏ ကက်ရှတွင်သိမ်းထားသော ကြမ်းတမ်းသည့် နာရီစက်အချိန်ကို တိုက်ရိုက်ဖတ်ယူခြင်းဖြင့်（ရန်တိုင်း မရှိပါက စနစ်နာရီသို့ ပြန်လည်သုံးပါ），လက်ဆုပ်ခြင်းနှင့် စကင်းလမ်းကြောင်းများတွင် စနစ်ခေါ်ဆိုမှုများ မကြာခဏမလုပ်ရန် ရှောင်ပါ။
- အများသုံး နှောင်နှိုင့်မော်ဂျူးများ `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`）နှင့် `client`（`ClientVerifyMode`、`client_config_builder`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`）တို့ကို အောက်ခြေပိုင်းများအတွက် သက်သေခံလက်မှတ်ဖြတ်ထုတ်ခြင်း၊ kTLS ဝန်ဆောင်မှုပေးသူချိန်ညှိမှုနှင့် `SSL_CERT_FILE`/`SSL_CERT_DIR` ဖောက်သူယုံကြည်မှုစစ်ဆေးခြင်းတို့ ပြန်လည်အသုံးပြုနိုင်ရန် ဖွင့်ထားပါသည်။

## ချိန်ညှိမှုများ

`CertStoreCfg::new` ၏ ကနဦးမူဝါဒ—

- ပုံမှန်အားဖြင့် `EvictPolicy::S3Fifo` ကို အသုံးပြုသည်။
- တိကျသော ဒိုမိန်းနှင့် ဝန်းကျင်ဒိုမိန်း entry များတွင် အရေအတွက်အကန့်အသတ်ရှိပြီး၊ ပုံမှန်အားဖြင့် idle lifetime ကို မဖွင့်ထားပေ။
- in-flight လုပ်ဆောင်မှုများတွင် အများဆုံးအရေအတွက်အကန့်အသတ်ရှိပြီး၊ လုပ်ဆောင်မှုတစ်ကြိမ်စီတွင် timeout ရှိသည်။
- negative response များတွင် lifetime ရှိပြီး၊ ချက်ချင်းပျက်ကွက်မှုများတွင် ပိုတိုသော lifetime ကို အသုံးပြုသည်။ နှစ်မျိုးစလုံးတွင် အရေအတွက်အကန့်အသတ်ရှိသည်။
- scan သည် သက်တမ်းမကုန်မီ မည်မျှကြာမီ entry များကို ဖယ်ရှားမည်နှင့် background scan ၏ interval။
- TCP နှင့် QUIC ၏ ALPN list များသည် ပုံမှန်အားဖြင့် လွတ်နေပြီး၊ ထင်ရှားစွာ သတ်မှတ်ရန်လိုအပ်သည်။

## အသုံးပြုပုံ

အောက်ပါဥပမာသည် `examples/static_cert.rs` နှင့် ကိုက်ညီသည်။

```rust
//! cache မှတစ်ဆင့် TCP နှင့် QUIC တို့အတွက် တစ်ခုတည်းသော test fixture certificate ကို ပံ့ပိုးပေးသည်။
//!
//! ပုံမှန် scope သည် နာမည်ပေးထားသော host များနှင့် SNI မပို့သော client များအားလုံးကို တစ်ပြိုင်နက်တည်း တုံ့ပြန်ပြီး၊
//! cache က လုပ်ဆောင်ခြင်းတစ်ကြိမ်တည်းဖြင့် ၎င်းတို့၏ ALPN list များအလိုက် TCP နှင့် QUIC server-side configuration များကို တည်ဆောက်ပေးသည်။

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
