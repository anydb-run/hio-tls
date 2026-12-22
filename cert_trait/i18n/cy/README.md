[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Saesneg](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Tsieinëeg Symlifol](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Contract llwytho tystiolaethau rhwng storio dros dro tystiolaethau ddeinamig a'r storfa sylfaenol.

Mae'r crate hwn yn diffinio beth mae'r storio dros dro yn ei ofyn gan y storfa, a beth yw'r adroddiad ar ôl i gofnod tystiolaeth ddod i ben. Nid yw'n dibynnu ond ar y llyfrgell safonol; gall addaswyr datafeydd, Redis, S3 neu ACME gwireddu'r contract hwn heb fewnforio stac TLS na rhaglen weithredu hio.

## Mathau

- Mae `CertBundle` yn cario cadwyn tystiolaeth wedi'i chodio a allwedd breifat, a gellir ei ffurfio â thestun PEM neu un tystiolaeth DER am bob cofnod; mae `with_scope` yn datgan yr enw gwesteiwr y mae'r tystiolaeth yn ei gorchuddio.
- Mae `Exact` yn `CertScope` yn dynodi'r gwesteiwr union a geisir, mae `Wildcard` yn dynodi pob isdomain un lefel o dan y parth cyffredinol a ddeillir o'r cais, ac mae `Default` yn dynodi unrhyw westeiwr, gan gynnwys cleientiaud nad ydynt wedi anfon SNI.
- Mae `ExpiredCert` yn adrodd enw'r gwesteiwr lle cafodd y tystiolaeth ddod i ben ei llwytho, yr amser `not_after`, a chrynodeb SHA-256 DER y tystiolaeth ddeheuol; gall y storfa ddileu yn amodol ar hynny heb ddileu'n anghywir tystiolaeth newydd a ddiweddarwyd gan gryn arall.
- Mae `CertLoader` yn llwytho tystiolaethau yn ôl enw gwesteiwr dewisol ac yn dileu tystiolaethau sydd wedi dod i ben; mae'r ddau ddull yn dychwelyd dyfodolion brodorol heb gyfyngiad `Send`, yn gyson â rhaglen weithredu un gryn fesul craidd.

Mae canlyniad gwag yn ateb negyddol eglur, a fydd yn cael ei storio dros dro; mae camgymeriadau yn methiannau dros dro, a byddant yn cael eu hailgeisio'n gynharach.

## Defnydd

Mae'r enghraifft isod yn cyfateb i `examples/file_loader.rs`.

```rust
//! Llwytho tystiolaeth ac allwedd breifat o ffolder a enwir gan enw gwesteiwr.
//!
//! Mae'r addasydd yn dangos y ddau alwad y mae angen i'r storfa eu gwireddu: pan fydd y storio dros dro heb y tystiolaeth, darllen `<host>.crt` a
//! `<host>.key`; pan fydd y tystiolaeth wedi dod i ben, dileu'r ddau ffeil hyn. Nid oes angen rhaglen weithredu ar y dyfodol hwn i'w
//! gwblhau; mae'r enghraifft yn eu gyrru gyda chylch polio lleiaf.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Stori tystiolaethau mewn ffolderi sy'n defnyddio enwau gwesteion fel allwedd.
struct FileLoader {
  /// Y ffolder wreiddiol lle mae ffeiliau PEM yn cael eu storio.
  dir: PathBuf,
}

impl FileLoader {
  /// Defnyddio `dir` fel ffolder wreiddiol y tystiolaethau.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Llwybr y ffeil sy'n cyfateb i'r gwesteiwr `host` a'r estyniad.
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
    // Os nad yw'r ffeil yn bodoli mwyach, ystyrir bod y dileu wedi'i gwblhau; gadaelir camgymeriadau eraill i'r storio dros dro eu trin.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Os nad yw'r ffeil yn bodoli mwyach, ystyrir bod y dileu wedi'i gwblhau.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Gyrru dyfodol sy'n barod ar unwaith nes iddo gael ei gwblhau.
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
  // Pan nad oes y gwesteiwr yn y ffolder, mae'r llwytho'n dychwelyd `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Mae'r adroddiad am ddod i ben yn dileu'r tystiolaeth ac allwedd breifat a lwythwyd i'r storio dros dro ar gyfer y gwesteiwr hwnnw.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
