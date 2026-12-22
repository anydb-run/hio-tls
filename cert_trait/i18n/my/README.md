[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![အင်္ဂလိပ်](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![တရုတ်ပြည့်စုံ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ဒိုင်းနမစ် ဆာရှ်ကက်ရှ်နှင့် အောက်ခံသိုလှောင်မှုတို့အကြား ဆာရှ်တင်ဆက်မှုဆိုင်ရာ သဘောတူညီချက်။

ဤ crate သည် ကက်ရှ်က သိုလှောင်မှုထံ မည်သည့်အရာကို တောင်းဆိုရမည်၊ ဆာရှ်မှတ်တမ်းများ သက်တမ်းကုန်ဆုံးပြီးနောက် မည်သည့်အရာကို ပြန်လည်ပေးအပ်ရမည်ကို သတ်မှတ်ထားသည်။ ၎င်းသည် စံကျမ်းဂန်ကိုသာ အားကိုးထားသဖြင့် ဒေတာဘေ့စ်၊ Redis၊ S3 သို့မဟုတ် ACME adapter များသည် TLS stack သို့မဟုတ် hio runtime ကို မတင်ပါဘဲ ဤသဘောတူညီချက်ကို အကောင်အထည်ဖော်နိုင်သည်။

## အမျိုးအစားများ

- `CertBundle` တွင် ကုဒ်ပြောင်းထားသော ဆာရှ်ချိန်းနှင့် ပုဂ္ဂလိကသော့တို့ ပါဝင်ပြီး PEM စာသားဖြင့် သို့မဟုတ် အပိုင်းတစ်ခုစီအတွက် DER ဆာရှ်တစ်ခုစီဖြင့် ဖန်တီးနိုင်သည်။ `with_scope` သည် ဆာရှ်က ဖုံးကွယ်ထားသော ဟိုက်စ်နာမည်များကို ကြေညာသည်။
- `CertScope` ၏ `Exact` သည် တောင်းဆိုထားသော တိကျသည့် ဟိုက်စ်ကို ကိုယ်စားပြုပြီး၊ `Wildcard` သည် တောင်းဆိုမှုမှ ဆင်းသက်ရရှိသော wildcard domain အောက်ရှိ တစ်အဆင့်သာရှိသည့် subdomain အားလုံးကို ကိုယ်စားပြုသည်၊ `Default` သည် SNI မပို့သော client များအပါအဝင် မည်သည့်ဟိုက်စ်မဆိုကို ကိုယ်စားပြုသည်။
- `ExpiredCert` သည် သက်တမ်းကုန်ဆုံးသွားသော ဆာရှ်၏ တင်ဆက်ခဲ့သည့် ဟိုက်စ်၊ `not_after` အချိန်နှင့် leaf ဆာရှ် DER ၏ SHA-256 digest တို့ကို ပြန်လည်ပေးအပ်သည်။ သိုလှောင်မှုသည် ဤအချက်အလက်များအပေါ် အခြေခံ၍ ဖျက်သိမ်းနိုင်ပြီး core တစ်ခုစီက မကြာသေးမီက renewal လုပ်ထားသော ဆာရှ်အသစ်များကို မမှားမယွင်း ဖျက်သိမ်းမည်မဟုတ်ပေ။
- `CertLoader` သည် ရွေးချယ်နိုင်သော ဟိုက်စ်အလိုက် ဆာရှ်များကို တင်ဆက်ပြီး သက်တမ်းကုန်ဆုံးသော ဆာရှ်များကို ဖျက်သိမ်းသည်။ နည်းလမ်းနှစ်ခုစလုံးသည် `Send` constraint မပါသော မူလ future များကို ပြန်လည်ပေးအပ်ပြီး thread တစ်ခုလျှင် core တစ်ခု runtime နှင့် ကိုက်ညီသည်။

အလွတ်ရလဒ်သည် ရှင်းလင်းစွာ ငြင်းဆိုထားသော အဖြေဖြစ်ပြီး အချိန်တိုအတွင်း ကက်ရှ်တင်ထားမည်ဖြစ်သည်။ အမှားများသည် ယာယီအောင်မြင်မှုမရှိသော ဖြစ်ရပ်များဖြစ်သဖြင့် ပိုမိုစောစွာ ပြန်လည်ကြိုးစားမည်ဖြစ်သည်။

## အသုံးပြုနည်း

အောက်ပါဥပမာသည် `examples/file_loader.rs` နှင့် ကိုက်ညီသည်။

```rust
//! ဟိုက်စ်နာမည်အလိုက် အမည်ပေးထားသော directory မှ ဆာရှ်တစ်ခုနှင့် ပုဂ္ဂလိကသော့တစ်ခုကို တင်ဆက်သည်။
//!
//! Adapter သည် သိုလှောင်မှုအတွက် လိုအပ်သော ခေါ်ဆိုမှုနှစ်ခုကို ပြသထားသည်။ ကက်ရှ်မတွေ့ရှိသောအခါ `<host>.crt` နှင့်
//! `<host>.key` တို့ကို ဖတ်ရှုရန်၊ ကက်ရှ်ထားသော ဆာရှ်များ သက်တမ်းကုန်ဆုံးသောအခါ ဤဖိုင်နှစ်ခုကို ဖျက်သိမ်းရန် ဖြစ်သည်။ ဤနေရာရှိ future များသည် runtime မပါဘဲ
//! ပြီးစီးနိုင်သဖြင့် ဥပမာတွင် အနည်းဆုံး polling loop တစ်ခုဖြင့် ၎င်းတို့ကို လည်ပတ်ထားသည်။

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ဟော့စ်နာမည်ကို ကီးအဖြစ် သုံးသော ဒိုင်းရက်ထိုရီ လက်မှတ် သိုလှောင်။
struct FileLoader {
  /// PEM ဖိုင်များ ထားရှိသော အမြစ် ဒိုင်းရက်ထိုရီ။
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` ကို လက်မှတ် အမြစ် ဒိုင်းရက်ထိုရီ အဖြစ် သုံးသည်။
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ဟော့စ် `host` နှင့် extension သက်ဆိုင်သော ဖိုင် လမ်းကြောင်း။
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
    // ဖိုင် မရှိတော့ပါက ဖျက်သိမ်းပြီးဟု မှတ်ယူသည်။ အခြား အမှားများကို ကက်ရှ်က ကိုင်တွယ်မည်။
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ဖိုင် မရှိတော့ပါက ဖျက်သိမ်းပြီးဟု မှတ်ယူသည်။
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// ချက်ချင်း အသင့်ဖြစ်နေသော future တစ်ခုကို ပြီးဆုံးသည်အထိ drive လုပ်သည်။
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
  // ဒိုင်းရက်ထိုရီတွင် ယင်း ဟော့စ် မပါရှိလျှင်၊ load လုပ်သည့်အခါ `Ok(None)` ပြန်ပေးမည်။
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // သက်တမ်းကုန်ဆုံး callback က ယင်း ဟော့စ်အတွက် ကက်ရှ်က load လုပ်ထားသော လက်မှတ်နှင့် private key များကို ဖျက်သိမ်းမည်။
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
