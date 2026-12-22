[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![इंग्रजी](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![सोप्रसिद्ध चिनी](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

डायनॅमिक सर्टिफिकेट कॅश आणि अंतर्निहित स्टोरेज यांच्यातील सर्टिफिकेट लोडिंग करार.

हा crate कॅशने स्टोरेजकडून काय मागावे आणि सर्टिफिकेट रेकॉर्ड मुदत संपल्यानंतर काय परत द्यावे, हे निर्धारित करतो. तो केवळ मानक लायब्ररीवर अवलंबून असतो; डेटाबेस, Redis, S3 किंवा ACME अॅडॅप्टरना TLS स्टॅक किंवा hio रनटाइम समाविष्ट केल्याशिवाय हा करार पूर्ण करता येतो.

## प्रकार

- `CertBundle` मध्ये एन्कोड केलेली सर्टिफिकेट चेन आणि खासगी की असतात; ती PEM मजकूर किंवा प्रत्येकी एक DER सर्टिफिकेट वापरून तयार करता येतात; `with_scope` सर्टिफिकेट कोणते होस्टनामाने कव्हर करते ते निर्दिष्ट करते.
- `CertScope` मधील `Exact` म्हणजे विनंतीतील अचूक होस्ट, `Wildcard` म्हणजे विनंतीवरून निष्कर्षित केलेल्या वाइल्डकार्ड डोमेनखालील सर्व एक-स्तरीय सबडोमेन, तर `Default` म्हणजे कोणताही होस्ट—SNI पाठवू न करणाऱ्या क्लायंटसह.
- `ExpiredCert` मुद्दा संपलेल्या प्रमाणपत्राची लोडिंग होस्ट, `not_after` वेळ आणि पान प्रमाणपत्राच्या DER च्या SHA-256 सारांश परत करते; संग्रह या अटीनुसार हटवू शकतो, आणि दुसऱ्या कोअरने नुकतेच नूतनीकरण केलेले नवे प्रमाणपत्र चुकून हटत नाही.
- `CertLoader` पर्यायी होस्टनुसार प्रमाणपत्रे लोड करतो आणि मुद्दा संपलेली प्रमाणपत्रे हटवतो; दोन्ही पद्धती `Send` बंधन नसलेले मूळ future परत करतात, जे थ्रेड प्रत्येक-कोअर रनटाइमशी सुसंगत आहे.

रिकामी उत्तर हे स्पष्ट नकारात्मक उत्तर आहे, ते थोड्या काळासाठी कॅश केले जाते; त्रुटी ही क्षणिक अपयश असते, तिचा पुनःप्रयत्न लवकर केला जातो.

## वापर

खालील उदाहरण `examples/file_loader.rs` शी संबंधित आहे.

```rust
//! होस्टनावानुसार नामित केलेल्या डायरेक्टरीतून एक प्रमाणपत्र आणि खाजगी की लोड करा.
//!
//! ॲडाप्टर संग्रहणाने अंमलात आणावयाच्या दोन कॉल दर्शवतो: कॅश मिस झाल्यास `<host>.crt` आणि
//! `<host>.key` वाचतो; कॅश केलेले प्रमाणपत्र मुद्दा संपल्यास या दोन फाइल्स हटवतो. येथील future ला पूर्ण होण्यासाठी रनटाइमची आवश्यकता नाही,
//! उदाहरण त्यांना चालवण्यासाठी एक किमान पोलिंग लूप वापरते.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// होस्टनावांना की म्हणून वापरणारी डायरेक्टरी-आधारित प्रमाणपत्र संग्रहण.
struct FileLoader {
  /// PEM फाइल्स साठवण्यासाठीची मूळ डायरेक्टरी.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` ला प्रमाणपत्रांची मूळ डायरेक्टरी म्हणून वापरा.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// होस्ट `host` आणि एक्सटेन्शनशी संबंधित फाइल पथ.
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
    // फाइल आधीच अस्तित्वात नसल्यास ती हटवली गेली मानली जाते; इतर त्रुटी कॅशने हाताळल्या जातात.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// फाइल आधीच अस्तित्वात नसल्यास ती हटवली गेली मानली जाते.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// त्वरित तयार असलेला future पूर्ण होईपर्यंत चालवा.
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
  // डायरेक्टरीमध्ये तो होस्ट नसल्यास, लोड `Ok(None)` परत करते.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // मुद्दा संपल्याचा कळवताच त्या होस्टसाठी कॅश केलेले प्रमाणपत्र आणि खाजगी की हटवले जातात.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
