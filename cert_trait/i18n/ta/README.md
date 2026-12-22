[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ஆங்கிலம்](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![சரளமைக்கப்பட்ட சீனம்](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

இயங்குதிறன் சான்றிதழ் கேஷிங்கும் அடிப்படை சேமிப்பகமும் இடையிலான சான்றிதழ் ஏற்ற ஒப்பந்தம்.

இந்த crate, கேஷ் சேமிப்பகத்திடம் எதைத் தேடுகிறது மற்றும் சான்றிதழ் பதிவுகள் காலாவதியான பிறகு எதைத் திருப்பி அளிக்கிறது என்பதை வரையறுக்கிறது. இது தரநிலை நூலகத்தை மட்டுமே சார்ந்துள்ளது; தரவுத்தளம், Redis, S3 அல்லது ACME அடாப்டர்கள் TLS ஸ்டாக்கையும் hio இயங்குநேரத்தையும் அறிமுகப்படுத்தாமலேயே இந்த ஒப்பந்தத்தைச் செயல்படுத்த முடியும்.

## வகைகள்

- `CertBundle` குறியாக்கப்பட்ட சான்றிதழ் சங்கிலியையும் தனிச்சாவியையும் கொண்டுள்ளது; இதை PEM உரையாலோ அல்லது ஒவ்வொரு DER சான்றிதழாலோ உருவாக்கலாம்; `with_scope` சான்றிதழ் சார்ந்திருக்கும் முகவர்பெயரை அறிவிக்கிறது.
- `CertScope`-இன் `Exact` கோரப்பட்ட துல்லியமான முகவர்பெயரைக் குறிக்கிறது; `Wildcard` கோரிக்கையிலிருந்து பெறப்பட்ட பொதுப்பெயரின் கீழ உள்ள அனைத்து ஒற்றைநிலை துணைப்பெயர்களையும் குறிக்கிறது; `Default` எந்த முகவர்பெயரையும் குறிக்கிறது, SNI அனுப்பாத வாடிக்கையாளர்களும் இதில் அடங்கும்.
- `ExpiredCert` காலாவதியான சான்றிதழ் ஏற்ற முகவர்பெயரை, `not_after` நேரத்தையும் இலைச் சான்றிதழ் DER-இன் SHA-256 சுருக்கத்தையும் திருப்பி அளிக்கிறது; சேமிப்பகம் இதன் அடிப்படையில் நிபந்தனைப்படி நீக்கலாம், மற்றொரு கோர் இப்போதுதான் புதுப்பித்த புதிய சான்றிதழைத் தவறாக நீக்குவது இல்லை.
- `CertLoader` தேர்வுசார் முகவர்பெயரின் அடிப்படையில் சான்றிதழ்களை ஏற்றி காலாவதியான சான்றிதழ்களை நீக்குகிறது; இரு முறைகளும் `Send` கட்டுப்பாடு இல்லாத அசல் future-களைத் திருப்பி அளிக்கின்றன, இது தாரையொன்று-கோர்-ஒன்று இயங்குநேரத்துடன் ஒத்துப்போகிறது.

வெற்று முடிவு என்பது தெளிவான மறுப்புப் பதிலாகும்; அது சிறிது நேரத்திற்கு கேஷ் செய்யப்படும். பிழைகள் தற்காலிகமான த

## பயன்பாடு

பின்வரும் உதாரணம் `examples/file_loader.rs`-க்குப் பொருந்தும்.

```rust
//! தளப்பெயரால் பெயரிடப்பட்ட கோப்புறையிலிருந்து ஒரு சான்றிதழ் மற்றும் தனிச்சாவிஐ ஏற்றுதல்.
//!
//! சேமிப்பகம் அமல்படுத்த வேண்டிய இரண்டு அழைப்புகளைத் தாங்கிமுறுவோர் காட்டுகிறார்: கேஷ் தடுமாற்றத்தில் `<host>.crt` ஐப் படிக்கவும்
//! `<host>.key` ஐப் படிக்கவும்; கேஷ் சான்றிதழ் காலாவதியானால் இந்த இரண்டு கோப்புகளையும் நீக்கவும். இங்குள்ள future ஆகளுக்கு இயக்கநேரம் தேவை இல்லை
//! முடித்துக்கொள்ள, உதாரணம் ஒரு குறைந்தபட்ச சுழற்சி மூலம் அவற்றை இயக்குகிறது.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// தளப்பெயரை விளக்கியாகக் கொண்ட கோப்புறை சான்றிதழ் சேமிப்பகம்.
struct FileLoader {
  /// PEM கோப்புகள் வைக்கப்படும் மூலக் கோப்புறை.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` ஐ சான்றிதழ் மூலக் கோப்புறையாகப் பயன்படுத்துதல்.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// தளம் `host` மற்றும் விரிவாக்கப் பெயருக்குப் பொருந்தும் கோப்புப் பாதை.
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
    // கோப்பு ஏற்கனவே இல்லையெனில் நீக்கம் முடிந்ததாகக் கருதப்படும்; மற்ற பிழைகளைக் கேஷ் கையாள்ளும்.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// கோப்பு ஏற்கனவே இல்லையெனில் நீக்கம் முடிந்ததாகக் கருதப்படும்.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// உடனடியாகத் தயாராகிய future ஐ முடிவு வரை இயக்குதல்.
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
  // கோப்புறையில் அந்தத் தளம் இல்லையெனில், ஏற்றுதல் `Ok(None)` ஐத் திருப்பித் தரும்.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // காலாவதி அறிவிப்பு, அந்தத் தளத்திற்கு ஏற்றப்பட்ட சான்றிதழ் மற்றும் தனிச்சாவியைக் கேஷிலிருந்து நீக்கும்.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
