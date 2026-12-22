[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ইংৰাজী](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![সৰলীকৃত চীনা](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

গতিশীল প্ৰমাণপত্ৰ ক'চ আৰু তলৰ সঁৰাকিৰ মাজত প্ৰমাণপত্ৰ ল'ড কৰাৰ চুক্তি।

এই crate-এ ক'চে সঁৰাকিৰ পৰা কি বিচৰায় আৰু প্ৰমাণপত্ৰ ৰেকৰ্ডৰ মেয়াদ শেষ হোৱাৰ পিছত কি পুনৰ বিচাৰে, সেয়া সংজ্ঞা ধাৰ্য কৰে। ই কেৱল মানক লাইব্ৰেৰীৰ ওপৰত নিৰ্ভৰশীল; ডাটাবেছ, Redis, S3 বা ACME এডাপ্টাৰে এই চুক্তি প্ৰকৃতপক্ষ কৰিবলৈ TLS স্টাক বা hio ৰাণ্টাইম অন্তৰ্ভুক্ত কৰাৰ প্ৰয়োজন নাই।

## প্ৰকাৰ

- `CertBundle`-এ এনক'ড প্ৰমাণপত্ৰ চেইন আৰু প্ৰাইভেট কী বহন কৰে; PEM টেক্সট বা প্ৰতিটোতে এটা DER প্ৰমাণপত্ৰৰে ইয়াক নিৰ্মাণ কৰিব পাৰি; `with_scope`-এ প্ৰমাণপত্ৰে প্ৰদান কৰা হ'ষ্টৰ নাম সংজ্ঞা কৰে।
- `CertScope`-ৰ `Exact`-এ অনুৰোধৰ নিৰ্দিষ্ট হ'ষ্ট বুজায়, `Wildcard`-এ অনুৰোধৰ পৰা নিৰ্ধাৰিত হোৱা ৱাইল্ডকাৰ্ড ড'মেইনৰ তলৰ সকলো প্ৰথম-স্তৰৰ উপ-ড'মেইন বুজায়, আৰু `Default`-এ যিকোনো হ'ষ্ট বুজায়, য'ত SNI পঠোৱা নাই ক্লায়েণ্টও অন্তৰ্ভুক্ত।
- `ExpiredCert`-এ মেয়াদ শেষ হোৱা প্ৰমাণপত্ৰৰ ল'ড হোৱা হ'ষ্ট, `not_after` সময় আৰু শাখা প্ৰমাণপত্ৰৰ DER-ৰ SHA-256 সংকৰণ পুনৰ বিচাৰে, যেন সঁৰাকিয়ে এই চৰ্ত অনুসৰি মচি পেলাব পাৰে আৰু আন এটা নিউক্ৰে নতুনকৈ নবায়ন কৰা প্ৰমাণপত্ৰ ভুলকৈ নাওলায়।
- `CertLoader`-এ বাছনি কৰা হ'ষ্ট অনুসৰি প্ৰমাণপত্ৰ ল'ড কৰে আৰু মেয়াদ শেষ হোৱা প্ৰমাণপত্ৰ মচি পেলে; দুয়োটা পদ্ধতিয়ে `Send` সীমাবদ্ধতা নথকা প্ৰকৃত future ঘূৰাই দিয়ে, যি থ্ৰেড-প্ৰ-নিউক্ৰ ৰাণ্টাইমৰ সৈতে মিলে।

খালি ফল প্ৰত্যাহ্বনি প্ৰতিষ্ঠিত প্ৰত্যাখ্যা, যি টোপনিৰ বাবে ক'চ কৰা হয়; ত্ৰুটি আৰম্ভিক ব্যৰ্থতা, যি অধিক পূৰ্বত পুনৰ চেষ্টা কৰা হয়।

## ব্যৱহাৰ

তলত দিয়া উদাহৰণটো `examples/file_loader.rs`-ৰ সৈতে মিলে।

```rust
//! হ'ষ্ট নামেৰে নামকৰণ কৰা ডায়েৰটৰীৰ পৰা এটা প্ৰমাণপত্ৰ আৰু প্ৰাইভেট কী ল'ড কৰা।
//!
//! এডাপ্টাৰে সঁৰাকিয়ে প্ৰকৃতপক্ষ কৰিব পৰা দুটা কল দেখুৱায়: ক'চ মিছ হ'লে `<host>.crt` আৰু
//! `<host>.key` পঢ়ে, ক'চত প্ৰমাণপত্ৰৰ মেয়াদ শেষ হ'লে এই দুয়োটা ফাইল মচি পেলায়। ইয়াত future-বোৰক ৰাণ্টাইমৰ প্ৰয়োজন নাই
//! সম্পূৰ্ণ কৰিবলৈ, উদাহৰণটোৱে এটা নূন্যতম প'লিং লুপে ইহো চালায়।

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// হ'ষ্ট নামক চাবী হিচাপে ব্যৱহাৰ কৰা ডায়েৰটৰী প্ৰমাণপত্ৰ সঁৰাকি।
struct FileLoader {
  /// PEM ফাইল ৰখা মূৰ ডায়েৰটৰী।
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`-ক প্ৰমাণপত্ৰৰ মূৰ ডায়েৰটৰী হিচাপে লয়।
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// হ'ষ্ট `host` আৰু সম্প্ৰসাৰণৰ সৈতে সম্পৰ্কিত ফাইলৰ পথ।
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
    // ফাইলটো নাথকা মানে মচি পেলাই দিয়াৰ সম্পূৰ্ণ কৰা বুলি গণ্য কৰা হয়; আন ত্ৰুটিবোৰ ক'চে পৰিচালনা কৰে।
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ফাইলটো নাথকা মানে মচি পেলাই দিয়াৰ সম্পূৰ্ণ কৰা বুলি গণ্য কৰা হয়।
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// তৎক্ষণাৎ তৈয়াৰী future এটা সম্পূৰ্ণ হোৱালৈ চালায়।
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
  // ডায়েৰটৰীত সেই হ'ষ্ট নাথকালৈ ল'ড-এ `Ok(None)` ঘূৰাই দিয়ে।
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // মেয়াদ শেষ পুনৰ বিচাৰাই ক'চত সেই হ'ষ্টৰ বাবে ল'ড কৰা প্ৰমাণপত্ৰ আৰু প্ৰাইভেট কী মচি পেলায়।
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
