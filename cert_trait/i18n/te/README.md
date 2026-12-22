[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ఆంగ్లం](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![సరళీకృత చైనీస్](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

డైనమిక్ సర్టిఫికెట్ క్యాష్ మరియు అడుగుస్థాయి నిల్వ మధ్య సర్టిఫికెట్ లోడింగ్ ఒప్పందం.

ఈ crate క్యాష్ నిల్వ నుంచి ఏమి అడుగుతుందో, అలాగే సర్టిఫికెట్ రికార్డు ముగిసిన తర్వాత ఏమి తిరిగి ఇస్తుందో నిర్వచిస్తుంది. ఇది ప్రామాణిక లైబ్రరీపై మాత్రమే ఆధారపడుతుంది; డేటాబేస్, Redis, S3 లేదా ACME అడాప్టర్‌లు TLS స్టాక్ లేదా hio రన్‌టైమ్‌ను పరిచయం చేయకుండానే ఈ ఒప్పందాన్ని అమలు చేయగలవు.

## రకాలు

- `CertBundle` ఎన్‌కోడ్ చేసిన సర్టిఫికెట్ చైన్‌ను, ప్రైవేట్ కీని కలిగి ఉంటుంది; దీనిని PEM టెక్స్ట్‌లో లేదా ప్రతి అంశానికి ఒక DER సర్టిఫికెట్‌తో నిర్మించవచ్చు; `with_scope` సర్టిఫికెట్ వర్తించే హోస్ట్‌నామ్‌ను ప్రకటిస్తుంది.
- `CertScope`లోని `Exact` అనేది అడిగిన ఖచ్చితమైన హోస్ట్‌ను సూచిస్తుంది; `Wildcard` అనేది అడిగినదాని నుంచి ఉత్పన్నమైన వైల్డ్‌కార్డ్ డొమైన్‌లోని అన్ని ఒక్క-స్థాయి ఉపడొమైన్‌లను సూచిస్తుంది; `Default` అనేది SNI పంపని క్లయింట్‌లతో సహా ఏ హోస్ట్‌నైనా సూచిస్తుంది.
- `ExpiredCert` ముగిసిన సర్టిఫికెట్‌ను లోడ్ చేసిన హోస్ట్‌ను, `not_after` సమయాన్ని, అలాగే ఎండ్-ఎంటిటీ సర్టిఫికెట్ DER యొక్క SHA-256 డైజెస్ట్‌ను తిరిగి ఇస్తుంది; నిల్వ దీని ఆధారంగా షరతుతో డిలీట్ చేయగలదు, తద్వారా మరో కోర్ ఇప్పుడే పునరుద్ధరించిన కొత్త సర్టిఫికెట్‌ను తప్పుదారి పట్టి డిలీట్ చేయదు.
- `CertLoader` ఎంపికాత్మక హోస్ట్ ఆధారంగా సర్టిఫికెట్‌లను లోడ్ చేసి, ముగిసిన సర్టిఫికెట్‌లను డిలీట్ చేస్తుంది; రెండు పద్ధతులూ `Send` పరిమితి లేని నేటివ్ futureలను తిరిగి ఇస్తాయి, ఇది ప్రతి కోర్‌కు థ్రెడ్ రన్‌టైమ్‌కు అనుగుణంగా ఉంటుంది.

ఖాళీ ఫలితం స్పష్టమైన నకారాత్మక సమాధానం; దాన్ని కొద్దిసేపు క్యాష్ చేస్తారు; పొరపాటు క్షణిక వైఫల్యం అని పరిగణించబడి, మరింత త్వరగా పునఃప్రయత్నం చేయబడుతుంది.

## ఉపయోగం

కింది ఉదాహరణ `examples/file_loader.rs`కు అనుగుణంగా ఉంటుంది.

```rust
//! హోస్ట్‌నామ్‌తో పేర్కొన్న డైరెక్టరీ నుంచి ఒక సర్టిఫికెట్‌ను, ప్రైవేట్ కీని లోడ్ చేయండి.
//!
//! అడాప్టర్ నిల్వ అమలు చేయాల్సిన రెండు కాల్‌లను చూపిస్తుంది: క్యాష్ మిస్స్ అయినప్పుడు `<host>.crt` మరియు
//! `<host>.key`ను చదవడం; క్యాష్ చేసిన సర్టిఫికెట్ ముగిసినప్పుడు ఈ రెండు ఫైళ్లను డిలీట్ చేయడం. ఇక్కడ futureలు రన్‌టైమ్ లేకుండానే
//! పూర్తి చేయగలవు; ఈ ఉదాహరణ వాటిని నడపడానికి కనిష్ఠ పోలింగ్ లూ

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// హోస్ట్‌నేమ్‌ను కీగా తీసుకునే డైరెక్టరీ సర్టిఫికేట్ స్టోరేజ్.
struct FileLoader {
  /// PEM ఫైళ్లను నిల్వ చేయడానికి మూల డైరెక్టరీ.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`‌ను సర్టిఫికేట్ మూల డైరెక్టరీగా ఉపయోగించడం.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// హోస్ట్ `host` మరియు ఎక్స్టెన్షన్‌కు సంబంధించిన ఫైల్ పాత్.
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
    // ఫైల్ ఇప్పటికే లేకపోతే తొలగింపు పూర్తయిందని భావించడం; ఇతర దోషాలను కేషుకి వదిలివేయడం.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ఫైల్ ఇప్పటికే లేకపోతే తొలగింపు పూర్తయిందని భావించడం.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// తక్షణమే సిద్ధమైన future‌ను పూర్తికావడం వరకు నడిపించడం.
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
  // డైరెక్టరీలో ఆ హోస్ట్ లేనప్పుడు, లోడ్ `Ok(None)`‌ను తిరిగి ఇస్తుంది.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // క్యాక్స్‌పిరేషన్ కాలిబేక్ ఆ హోస్ట్ కోసం కేషులో లోడ్ చేయబడిన సర్టిఫికేట్‌ను మరియు ప్రైవేట్ కీ‌ను తొలగిస్తుంది.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
