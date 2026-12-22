[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![सरलित चीनी](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

गतिकात्मक प्रमाणपत्र क्याश र न्यूनस्तरीय भण्डारणबीचको प्रमाणपत्र लोडिङ सम्झौता।

यो crate ले क्याशले भण्डारणबाट के माग्ने र प्रमाणपत्र रेकर्डको म्याद सकिएपछि के प्रतिफल दिने भन्ने परिभाषित गर्छ। यसले मानक लाइब्रेरीमा मात्र निर्भर गर्छ; डेटाबेस, Redis, S3 वा ACME एडाप्टरहरूले TLS स्ट्याक वा hio रनटाइम समावेश नगरी यो सम्झौता कार्यान्वयन गर्न सक्छन्।

## प्रकारहरू

- `CertBundle` ले एन्कोड गरिएको प्रमाणपत्र शृङ्खला र निजी कुञ्जी बोक्छ; यसलाई PEM टेक्स्ट वा प्रत्येकका लागि एउटा DER प्रमाणपत्रका रूपमा निर्माण गर्न सकिन्छ; `with_scope` ले प्रमाणपत्रले समेट्ने होस्टनाम घोषणा गर्छ।
- `CertScope` को `Exact` ले अनुरोध गरिएको ठ्याक्कै होस्ट जनाउँछ, `Wildcard` ले अनुरोधबाट व्युत्पन्न वाइल्डकार्ड डोमेनअन्तर्गतका सबै एक-स्तरीय सबडोमेन जनाउँछ, र `Default` ले SNI नपठाएका क्लाइन्टसहित जुनसुकै होस्ट जनाउँछ।
- `ExpiredCert` ले म्याद सकिएको प्रमाणपत्रको लोडिङ होस्ट, `not_after` समय र लिफ प्रमाणपत्रको DER को SHA-256 सारांश प्रतिफल दिन्छ; भण्डारणले यसै आधारमा शर्तबद्ध रूपमा हटाउन सक्छ र अर्को कोरले भर्खर नवीकरण गरेको नयाँ प्रमाणपत्र गल्तीले हटाउनेछैन।
- `CertLoader` ले वैकल्पिक होस्टअनुसार प्रमाणपत्र लोड गर्छ र म्याद सकिएका प्रमाणपत्रहरू हटाउँछ; दुवै विधिले `Send` बाध्यता नभएका मूल future फर्काउँछन्, जुन प्रत्येक कोरको थ्रेड रनटाइमसँग सुसङ्गत छ।

रिक्त परिणाम स्पष्ट अस्वीकृति हो र यसलाई केही समयका लागि क्याश गरिन्छ; त्रुटि तत्काल असफलता हो र यसलाई अझ चाँडो पुनःप्रयास गरिन्छ।

## प्रयोग

निम्न उदाहरण `examples/file_loader.rs` सँग मेल खान्छ।

```rust
//! होस्टनामअनुसार नामाङ्कित निर्देशिकाबाट एउटा प्रमाणपत्र र निजी कुञ्जी लोड गर्ने।
//!
//! एडाप्टरले भण्डारणले कार्यान्वयन गर्नुपर्ने दुई कल देखाउँछ: क्याश मिस भएको बेला `<host>.crt` र
//! `<host>.key` पढ्ने, र क्याश गरिएको प्रमाणपत्रको म्याद सकिएको बेला यी दुवै फाइल हटाउने। यहाँका future लाई
//! पूरा हुन रनटाइम आवश्यक पर्दैन; उदाहरणले तिनलाई सञ्चालन गर्न न्यूनतम पोलिङ लूप प्रयोग गर्छ।

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// होस्टनामलाई कुञ्जीका रूपमा प्रयोग गर्ने निर्देशिकागत प्रमाणपत्र भण्डारण।
struct FileLoader {
  /// PEM फाइलहरू राखिने मूल निर्देशिका।
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` लाई प्रमाणपत्रको मूल निर्देशिकाका रूपमा प्रयोग गर्ने।
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// होस्ट `host` र एक्सटेन्सनसँग सम्बन्धित फाइल पथ।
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
    // फाइल पहिले नै नभेटिएको अवस्थालाई हटाइसकिएको मानिन्छ; अन्य त्रुटि क्याशले सम्हाल्छ।
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// फाइल पहिले नै नभेटिएको अवस्थालाई हटाइसकिएको मानिन्छ।
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// तुरुन्तै तयार हुने future लाई पूरा नहुँदासम्म सञ्चालन गर्ने।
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
  // निर्देशिकामा त्यो होस्ट नभएमा लोडिङले `Ok(None)` फर्काउँछ।
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // म्याद सकिएको प्रतिफलले त्यो होस्टका लागि क्याश गरिएका प्रमाणपत्र र निजी कुञ्जी हटाउँछ।
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
