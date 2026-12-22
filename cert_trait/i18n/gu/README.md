[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ગુજરાતી](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ગતિશીલ પ્રમાણપત્ર કેશ અને નીચેના સંગ્રહ વચ્ચેનું પ્રમાણપત્ર લોડિંગ કરાર.

આ crate કેશ સંગ્રહ પાસેથી શું માંગે છે અને પ્રમાણપત્ર રેકોર્ડની મુદત પૂરી થયા પછી શું પાછું આપે છે તે વ્યાખ્યાયિત કરે છે. તે માત્ર સ્ટાન્ડર્ડ લાઇબ્રેરી પર આધારિત છે; ડેટાબેઝ, Redis, S3 કે ACME એડેપ્ટર TLS સ્ટેક કે hio રનટાઇમને સમાવ્યા વિના આ કરાર અમલમાં મૂકી શકે છે.

## પ્રકારો

- `CertBundle` એન્કોડ કરેલી પ્રમાણપત્ર શૃંખલા અને ખાનગી કી લઈ જાય છે; તે PEM ટેક્સ્ટ કે દરેક માટે એક DER પ્રમાણપત્રથી બનાવી શકાય છે; `with_scope` પ્રમાણપત્ર કયા હોસ્ટનામને આવરી લે છે તે જાહેર કરે છે.
- `CertScope` નો `Exact` અરજીમાં નામિત ચોક્કસ હોસ્ટને દર્શાવે છે, `Wildcard` અરજીમાંથી તારવાયેલા વાઇલ્ડકાર્ડ ડોમેન હેઠળના તમામ એક-સ્તરીય સબડોમેનને દર્શાવે છે, અને `Default` કોઈપણ હોસ્ટને દર્શાવે છે, જેમાં SNI ન મોકલનારા ક્લાયન્ટ પણ સામેલ છે.
- `ExpiredCert` સમયપરિપૂર્ણ પ્રમાણપત્રના લોડિંગ હોસ્ટ, `not_after` સમય અને પીક પ્રમાણપત્રના DER માટેના SHA-256 સારાંશની જાણ કરે છે; સંગ્રહ આ આધારે શરતી રીતે દૂર કરી શકે છે, જેથી બીજા કોર દ્વારા હમણાં નવીકૃત નવા પ્રમાણપત્રને ખોટી રીતે દૂર ન થાય.
- `CertLoader` વૈકલ્પિક હોસ્ટ અનુસાર પ્રમાણપત્ર લોડ કરે છે અને સમયપરિપૂર્ણ પ્રમાણપત્રો દૂર કરે છે; બંને પદ્ધતિઓ `Send` મર્યાદા વિનાના મૂળભૂત future પાછા આપે છે, જે થ્રેડ-પર-કોર રનટાઇમ સાથે સુસંગત છે.

ખાલી પરિણામ સ્પષ્ટ નકાર છે, જે થોડા સમય માટે કેશ કરવામાં આવે છે; ત્રુટિઓ આવર્તક નિષ્ફળતા છે, જે વહેલા પુનઃપ્રયાસ પામે છે.

## ઉપયોગ

નીચેનું ઉદાહરણ `examples/file_loader.rs` સાથે સંબંધિત છે.

```rust
//! હોસ્ટનામ પરથી નામિત ડિરેક્ટરીમાંથી એક પ્રમાણપત્ર અને ખાનગી કી લોડ કરો.
//!
//! એડેપ્ટર સંગ્રહે અમલમાં મૂકવાની જરૂર ધરાવતા બે કૉલ દર્શાવે છે: કેશ મિસ થાય ત્યારે `<host>.crt` અને
//! `<host>.key` વાંચવા; કેશમાં રહેલું પ્રમાણપત્ર સમયપરિપૂર્ણ થાય ત્યારે આ બંને ફાઇલો દૂર કરવી. અહીંના future પૂર્ણ થવા માટે
//! રનટાઇમની જરૂર નથી; ઉદાહરણ તેમને ચલાવવા માટે એક લઘુત્તમ પોલિંગ લૂપ વાપરે છે.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// હોસ્ટનામથી કી કરેલી ડિરેક્ટરી પ્રમાણપત્ર સંગ્રહ.
struct FileLoader {
  /// PEM ફાઇલો રાખતી રૂટ ડિરેક્ટરી.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`ને પ્રમાણપત્ર રૂટ ડિરેક્ટરી તરીકે ઉપયોગ કરો.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// હોસ્ટ `host` અને એક્સ્ટેન્શનને અનુરૂપ ફાઇલ પાથ.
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
    // ફાઇલ અસ્તિત્વમાં ન હોય તો તેને દૂર થઈ ગઈ ગણાય; અન્ય ત્રુટિઓ કેશને સંભાળવા દો.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ફાઇલ અસ્તિત્વમાં ન હોય તો તેને દૂર થઈ ગઈ ગણાય.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// તાત્કાલિક તૈયાર futureને પૂર્ણ થાય ત્યાં સુધી ચલાવો.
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
  // ડિરેક્ટરીમાં હોસ્ટ ન હોય તો લોડિંગ `Ok(None)` પાછું આપે છે.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // સમયપરિપૂર્ણતાની જાણ કરવાથી કેશએ એ હોસ્ટ માટે લોડ કરેલા પ્રમાણપત્ર અને ખાનગી કી દૂર કરવામાં આવે છે.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
