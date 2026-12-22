[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![अंग्रेज़ी](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![सरलीकृत चीनी](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

डायनामिक सर्टिफ़िकेट कैश और अंतर्निहित स्टोरेज के बीच सर्टिफ़िकेट लोडिंग अनुबंध।

यह crate परिभाषित करता है कि कैश को स्टोरेज से क्या माँगना है और सर्टिफ़िकेट रिकॉर्ड के एक्सपायर होने के बाद क्या वापस करना है। यह केवल मानक लाइब्रेरी पर निर्भर करता है; डेटाबेस, Redis, S3 या ACME एडैप्टर बिना TLS स्टैक या hio रनटाइम को शामिल किए इस अनुबंध को लागू कर सकते हैं।

## प्रकार

- `CertBundle` में एन्कोड की गई सर्टिफ़िकेट चेन और प्राइवेट की होती है, जिसे PEM टेक्स्ट या प्रत्येक के लिए एक DER सर्टिफ़िकेट के रूप में बनाया जा सकता है; `with_scope` उन होस्टनेम को घोषित करता है जिन्हें सर्टिफ़िकेट कवर करता है।
- `CertScope` का `Exact` अनुरोधित सटीक होस्ट को दर्शाता है, `Wildcard` अनुरोध से व्युत्पन्न वाइल्डकार्ड डोमेन के तहत सभी सिंगल-लेवल सबडोमेन को दर्शाता है, और `Default` किसी भी होस्ट को दर्शाता है, जिसमें बिना SNI भेजने वाले क्लाइंट भी शामिल हैं।
- `ExpiredCert` एक्सपायर हो चुके सर्टिफ़िकेट के लोडिंग होस्ट, `not_after` समय और लीफ़ सर्टिफ़िकेट DER के SHA-256 हैश को वापस करता है; स्टोरेज इस आधार पर डिलीट कर सकता है, जिससे किसी अन्य कोर द्वारा हाल ही में रिन्यू किए गए नए सर्टिफ़िकेट की गलती से डिलीट होने की संभावना नहीं रहती।
- `CertLoader` वैकल्पिक होस्ट के अनुसार सर्टिफ़िकेट लोड करता है और एक्सपायर हो चुके सर्टिफ़िकेट को डिलीट करता है; दोनों मेथड `Send` बाधा के बिना नेटिव future लौटाते हैं, जो प्रति-कोर थ्रेड रनटाइम के अनुरूप है।

खाली परिणाम एक स्पष्ट नकारात्मक उत्तर है, जिसे थोड़ी देर के लिए कैश किया जाएगा; त्रुटियाँ तात्कालिक विफलताएँ हैं और इनका जल्दी से पुनःप्रयास किया जाएगा।

## उपयोग

निम्नलिखित उदाहरण `examples/file_loader.rs` के अनुरूप है।

```rust
//! होस्टनेम से नामित डायरेक्टरी से एक सर्टिफ़िकेट और प्राइवेट की लोड करें।
//!
//! एडैप्टर उन दो कॉल्स को दर्शाता है जिन्हें स्टोरेज को लागू करने की आवश्यकता है: कैश मिस होने पर `<host>.crt` को
//! `<host>.key` पढ़ें; कैश किए गए सर्टिफ़िकेट के एक्सपायर होने पर इन दोनों फ़ाइलों को
//! पूरा हो गया; उदाहरण में एक न्यूनतम पोलिंग लूप से उन्हें संचालित किया जाता है।

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// होस्टनाम को कुंजी के रूप में उपयोग करने वाली डायरेक्टरी-आधारित प्रमाणपत्र भंडारण।
struct FileLoader {
  /// PEM फ़ाइलों को संग्रहीत करने वाली रूट डायरेक्टरी।
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` को प्रमाणपत्र रूट डायरेक्टरी के रूप में उपयोग करें।
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// होस्ट `host` और एक्सटेंशन से मेल खाने वाला फ़ाइल पथ।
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
    // यदि फ़ाइल अब मौजूद नहीं है, तो हटाना पूर्ण माना जाता है; अन्य त्रुटियों को कैश के हाथ में सौंपा जाता है।
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// यदि फ़ाइल अब मौजूद नहीं है, तो हटाना पूर्ण माना जाता है।
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// एक तुरंत तैयार future को पूर्ण होने तक संचालित करें।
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
  // जब डायरेक्टरी में वह होस्ट नहीं होता है, तो लोड `Ok(None)` लौटाता है।
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // समाप्ति कॉलबैक कैश में उस होस्ट के लिए लोड किए गए प्रमाणपत्र और निजी कुंजी हटा देगा।
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
