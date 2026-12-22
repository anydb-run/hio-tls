[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ଇଂରାଜୀ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ସରଳୀକୃତ ଚୀନୀ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ଡାଇନାମିକ୍ ସେସେଟିଫିକେଟ୍ କ୍ୟାଶ୍ ଓ ଅଧୋସ୍ତରୀୟ ସ୍ଟୋରେଜ୍ ମଧ୍ୟରେ ସେସେଟିଫିକେଟ୍ ଲୋଡିଂ ଚୁକ୍ତି।

ଏହି crate କ୍ୟାଶ୍ ସ୍ଟୋରେଜ୍‌କୁ କ'ଣ ମାଗିବ, ଏବଂ ସେସେଟିଫିକେଟ୍ ରେକର୍ଡର ମାଣିଆତ୍ମକତା ଶେଷ ହେଲା ପରେ କ'ଣ ପ୍ରତିକୃତ ହେବ, ତାହା ନିର୍ଦ୍ଧାରଣ କରେ। ଏହା କେବଳ ସ୍ଟାଣ୍ଡାର୍ଡ ଲାଇବ୍ରେରୀ ଉପରେ ନିର୍ଭର କରେ; ଡାଟାବେସ୍, Redis, S3 କିମ୍ବା ACME ଆଡାପ୍ଟରଗୁଡ଼ିକ TLS ସ୍ଟ୍ୟାକ୍ କିମ୍ବା hio ରଣ୍ଟାଇମ୍ ଆଣିବା ବିନା ଏହି ଚୁକ୍ତିକୁ ଅବ୍ୟବହାର କରିପାରିବେ।

## ପ୍ରକାର

- `CertBundle` ଏନ୍କୋଡ୍ଡ ସେସେଟିଫିକେଟ୍ ଚେନ୍ ଓ ପ୍ରାଇଭେଟ୍ କି ବହନ କରେ; ଏହାକୁ PEM ଟେକ୍ସଟ୍ କିମ୍ବା ପ୍ରତ୍ୟେକ DER ସେସେଟିଫିକେଟ୍ ପାଇଁ ଗୋଟିଏ ପ୍ରତି ଗଠନ କରାଯାଇପାରେ; `with_scope` ସେସେଟିଫିକେଟ୍ ଯେଉଁ ହୋଷ୍ଟନେମ୍‌କୁ ଆବରଣ କରେ, ତାହା ଘୋଷଣା କରେ।
- `CertScope` ର `Exact` ଅର୍ଥ ଅନୁରୋଧିତ ସଠିକ୍ ହୋଷ୍ଟ, `Wildcard` ଅର୍ଥ ଅନୁରୋଧରୁ ବ୍ୟୁତ୍ପନ୍ନ ହୋଇଥିବା ୱାଇଲ୍ଡକାର୍ଡ ଡୋମେନ୍‌ର ସମସ୍ତ ଗୋଟିଏ-ସ୍ତରୀୟ ସବଡୋମେନ୍, ଏବଂ `Default` ଅର୍ଥ ଯେକୌଣସି ହୋଷ୍ଟ—SNI ପଠାଉନଥିବା କ୍ଲାଏଣ୍ଟ୍‌କୁ ମଧ୍ୟ ସାମିଲ କରି।
- `ExpiredCert` ମାଣିଆତ୍ମକ ସେସେଟିଫିକେଟ୍‌ର ଲୋଡ୍ ହୋଇଥିବା ହୋଷ୍ଟ, `not_after` ସମୟ ଏବଂ ଲିଫ୍ ସେସେଟିଫିକେଟ୍ DER ର SHA-256 ଡାଇଜେଷ୍ଟ ପ୍ରତିକୃତ କରେ। ସ୍ଟୋରେଜ
- `CertLoader` ବୈକଳ୍ପିକ ହୋଷ୍ଟ ଅନୁସାରେ ସର୍ଟିଫିକେଟ୍ ଲୋଡ୍ କରେ ଏବଂ ସମୟସୀମା ଅତିକ୍ରାନ୍ତ ସର୍ଟିଫିକେଟ୍‌ଗୁଡ଼ିକୁ ଡିଲିଟ୍ କରେ; ଉଭୟ ପଦ୍ଧତି `Send` ବାଧ୍ୟତା ବିନା native future ଫେରାଏ, ଯାହା ପ୍ରତି-କୋର୍ ଥ୍ରେଡ୍ ରନଟାଇମ୍ ସହ ସମତୁଲ୍ୟ।

ଖାଲି ଫଳାଫଳ ଏକ ସ୍ପଷ୍ଟ ନାକାରାତ୍ମକ ଉତ୍ତର, ଯାହାକୁ ସ୍ୱଳ୍ପ କାଳ ପାଇଁ କ୍ୟାଶ୍‌ରେ ରଖାଯାଏ; ତ୍ରୁଟି ତାତ୍କାଳିକ ବିଫଳତା, ତେଣୁ ଆହୁରି ଶୀଘ୍ର ପୁନଃପ୍ରୟାସ କରାଯାଏ।

## ବ୍ୟବହାର

ନିମ୍ନଲିଖିତ ଉଦାହରଣ `examples/file_loader.rs` ସହ ସମ୍ପୃକ୍ତ।

```rust
//! ହୋଷ୍ଟନାମ୍‌ରେ ନାମିତ ଡିରେକ୍ଟୋରିରୁ ଏକ ସର୍ଟିଫିକେଟ୍ ଏବଂ ପ୍ରାଇଭେଟ୍ କି ଲୋଡ୍ କରନ୍ତୁ।
//!
//! ଆଡାପ୍ଟର୍‌ଟି ସ୍ଟୋରେ ପାଇଁ ଦୁଇଟି ଆବଶ୍ୟକୀୟ କଲ୍ ଦେଖାଏ: କ୍ୟାଶ୍ ମିସ୍ ହେଲେ `<host>.crt` ପଢ଼ିବା ଏବଂ
//! `<host>.key`; କ୍ୟାଶ୍‌ରେ ଥିବା ସର୍ଟିଫିକେଟ୍‌ର ସମୟସୀମା ଅତିକ୍ରାନ୍ତ ହେଲେ ଏହି ଦୁଇଟି ଫାଇଲ୍ ଡିଲିଟ୍ କରନ୍ତୁ। ଏଠାକାର future ଗୁଡ଼ିକୁ ରନଟାଇମ୍ ବିନା
//! ସମ୍ପୂର୍ଣ୍ଣ କରିପାରେ; ଉଦାହରଣଟି ଏକ ସର୍ବନିମ୍ନ ପୋଲିଂ ଲୁପ୍‌ରେ ସେଗୁଡ଼ିକୁ ଚାଲାଏ।

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ହୋଷ୍ଟନାମ୍‌କୁ କୀ ଭାବେ ବ୍ୟବହାର କରୁଥିବା ଡିରେକ୍ଟୋରି ସର୍ଟିଫିକେଟ୍ ସ୍ଟୋରେ।
struct FileLoader {
  /// PEM ଫାଇଲ୍ ସାଇତିବା ପାଇଁ ରୁଟ୍ ଡିରେକ୍ଟୋରି।
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`କୁ ସର୍ଟିଫିକେଟ୍ ରୁଟ୍ ଡିରେକ୍ଟୋରି ଭାବେ ବ୍ୟବହାର କରନ୍ତୁ।
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ହୋଷ୍ଟ `host` ଏବଂ ଏକ୍ସଟେନ୍ସନ୍ ସହ ସମ୍ପୃକ୍ତ ଫାଇଲ୍ ପାଥ୍।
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
    // ଫାଇଲ୍ ଆଉ ନାହିଁ ଠାରୁ ଡିଲିସନ୍ ସମ୍ପୂର୍ଣ୍ଣ ବୋଲି ଧରାଯାଏ; ଅନ୍ୟାନ୍ୟ ତ୍ରୁଟି କ୍ୟାଶ୍ ଦ୍ୱାରା ପ୍ରକ୍ରିୟା କରାଯାଏ।
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ଫାଇଲ୍ ଆଉ ନାହିଁ ଠାରୁ ଡିଲିସନ୍ ସମ୍ପୂର୍ଣ୍ଣ ବୋଲି ଧରାଯାଏ।
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// ଏକ ତୁରନ୍ତ ପ୍ରସ୍ତୁତ futureକୁ ସମ୍ପୂର୍ଣ୍ଣତା ପର୍ଯ୍ୟନ୍ତ ଚାଲାଏ।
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
  // ଡିରେକ୍ଟୋରିରେ ସେହି ହୋଷ୍ଟ ନଥାହଲେ, ଲୋଡ୍ `Ok(None)` ଫେରାଏ।
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ସମୟସୀମା ଅତିକ୍ରାନ୍ତ ସୂଚନା ସେହି ହୋଷ୍ଟ ପାଇଁ କ୍ୟାଶ୍ ହୋଇଥିବା ସର୍ଟିଫିକେଟ୍ ଏବଂ ପ୍ରାଇଭେଟ୍ କିକୁ ଡିଲିଟ୍ କରେ।
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
