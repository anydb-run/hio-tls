[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ইংরেজি](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![সরলীকৃত চীনা](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ডাইনামিক সার্টিফিকেট ক্যাশ এবং অধঃস্তন সংরক্ষণের মধ্যে সার্টিফিকেট লোডিং চুক্তি।

এই crate-টি নির্ধারণ করে ক্যাশ সংরক্ষণ থেকে কী কী চায় এবং সার্টিফিকেট রেকর্ডের মেয়াদ শেষ হওয়ার পর কী ফেরত দেয়। এটি কেবল স্ট্যান্ডার্ড লাইব্রেরির ওপর নির্ভরশীল; ডেটাবেস, Redis, S3 বা ACME অ্যাডাপ্টারগুলো TLS স্ট্যাক বা hio রানটাইম অন্তর্ভুক্ত না করেই এই চুক্তি বাস্তবায়ন করতে পারে।

## টাইপ

- `CertBundle`-এ এনকোড করা সার্টিফিকেট চেইন এবং প্রাইভেট কী থাকে; এটি PEM টেক্সট বা প্রতিটি সার্টিফিকেটের জন্য একটি করে DER ফাইল দিয়ে তৈরি করা যায়। `with_scope` সার্টিফিকেটটি কোন হোস্টনামগুলোকে কভার করে তা ঘোষণা করে।
- `CertScope`-এর `Exact` অনুরোধকৃত নির্দিষ্ট হোস্টকে নির্দেশ করে, `Wildcard` অনুরোধ থেকে নির্ণীত ওয়াইল্ডকার্ড ডোমেনের অধীনস্থ সব এক-স্তরের সাবডোমেইনকে নির্দেশ করে, আর `Default` যেকোনো হোস্টকে নির্দেশ করে—এর মধ্যে SNI পাঠানো না-করা ক্লায়েন্টও অন্তর্ভুক্ত।
- `ExpiredCert` মেয়াদোত্তীর্ণ সার্টিফিকেটটি লোড করা হোস্ট, `not_after` সময় এবং লিফ সার্টিফিকেটের DER-এর SHA-256 ডাইজেস্ট ফেরত দেয়। সংরক্ষণ ব্যবস্থা এই তথ্যের ভিত্তিতে সেটি মুছে ফেলতে পারে, ফলে অন্য কোরে সদ্য নবায়ন করা নতুন সার্টিফিকেট ভুল করে মুছে যায় না।
- `CertLoader` অপশনাল হোস্ট অনুযায়ী সার্টিফিকেট লোড করে এবং মেয়াদোত্তীর্ণ সার্টিফিকেট মুছে ফেলে। দুটি পদ্ধতিই `Send` সীমাবদ্ধতাবিহীন নেটিভ future ফেরত দেয়, যা প্রতি কোরে চালিত থ্রেডের রানটাইমের সঙ্গে সামঞ্জস্যপূর্ণ।

খালি ফলাফল স্পষ্ট নেতিবাচক উত্তর হিসেবে বিবেচিত হয় এবং সাময়িকভাবে ক্যাশে রাখা হয়; ত্রুটিগুলো তাৎক্ষণিক ব্যর্থতা হিসেবে গণ্য হয় এবং অধিক তাড়াতাড়ি পুনরায় চেষ্টা করা হয়।

## ব্যবহার

নিম্নলিখিত উদাহরণটি `examples/file_loader.rs`-এর সঙ্গে সামঞ্জস্যপূর্ণ।

```rust
//! হোস্টনাম অনুযায়ী নামকরণ করা ডিরেক্টরি থেকে একটি সার্টিফিকেট ও প্রাইভেট কী লোড করুন।
//!
//! অ্যাডাপ্টারটি সংরক্ষণকে যে দুটি কল বাস্তবায়ন করতে হয় তা প্রদর্শন করে: ক্যাশ মিস হলে `<host>.crt` এবং
//! `<host>.key` পড়তে হয়; ক্যাশে থাকা সার্টিফিকেটের মেয়াদ শেষ হলে এই দুটি ফাইল মুছে ফেলতে হয়। এখানকার future-টি রানটাইম ছাড়াই
//! সম্পন্ন হতে পারে; উদাহরণটি একটি সর্বনিম্ন পোলিং লুপ দিয়ে এগুলোকে চালায়।

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// হোস্টনামকে কী হিসেবে ব্যবহারকারী ডিরেক্টরিভিত্তিক সার্টিফিকেট সংরক্ষণ।
struct FileLoader {
  /// PEM ফাইল সংরক্ষণের রুট ডিরেক্টরি।
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`-কে সার্টিফিকেটের রুট ডিরেক্টরি হিসেবে ব্যবহার করুন।
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// হোস্ট `host` এবং এক্সটেনশনের সঙ্গে সংশ্লিষ্ট ফাইল পাথ।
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
    // ফাইলটি ইতিমধ্যেই নেই বলে বিবেচিত হলে মুছে ফেলা সম্পন্ন হয়েছে ধরে নেওয়া হয়; অন্যান্য ত্রুটি ক্যাশকে সামলাতে দেওয়া হয়।
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ফাইলটি ইতিমধ্যেই নেই বলে বিবেচিত হলে মুছে ফেলা সম্পন্ন হয়েছে ধরে নেওয়া হয়।
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// অবিলম্বে প্রস্তুত একটি future-কে সম্পন্ন না হওয়া পর্যন্ত চালান।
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
  // ডিরেক্টরিতে সংশ্লিষ্ট হোস্ট না থাকলে লোডিং `Ok(None)` ফেরত দেয়।
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // মেয়াদোত্তীর্ণ হওয়ার ফলাফল সেই হোস্টের জন্য ক্যাশে লোড করা সার্টিফিকেট ও প্রাইভেট কী মুছে ফেলে।
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
