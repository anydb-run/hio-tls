[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angļu](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Vienkāršā ķīniešu](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Certifikātu ielādes līgums starp dinamisko sertifikātu kešatmiņu un zemāka līmeņa glabātavu.

Šis crate definē, ko kešatmiņa pieprasa no glabātavas un ko tā atgriež pēc sertifikātu ierakstu derīguma termiņa beigām. Tas balstās tikai uz standarta bibliotēku, un datubāzes, Redis, S3 vai ACME adapteri var īstenot šo līgumu, neiekļaujot TLS kaudzi vai hio izpildlaiku.

## Tipi

- `CertBundle` nes kodētu sertifikātu ķēdi un privāto atslēgu; to var izveidot no PEM teksta vai izmantojot atsevišķu DER sertifikātu katram elementam; `with_scope` norāda hosta nosaukumus, kurus aptver sertifikāts.
- `CertScope` variants `Exact` apzīmē precīzi pieprasīto hostu, `Wildcard` — visus viena līmeņa apakšdomēnus, kas izsecināmi no pieprasījuma, bet `Default` — jebkuru hostu, tostarp klientus, kuri nesūta SNI.
- `ExpiredCert` atgriež hostu, no kura tika ielādēts sertifikāts, kam beidzies derīguma termiņš, `not_after` laika momentu un gala sertifikāta DER SHA-256 kontroļsummu; glabātava var pamatojoties uz to veikt nosacītu dzēšanu, nejauši nedzēšot citā kodolā tikko atjauninātu jauno sertifikātu.
- `CertLoader` ielādē sertifikātus atbilstoši nepieciešamības gadījumā norādītajam hostam un dzēš sertifikātus, kuriem beidzies derīguma termiņš; abas metodes atgriež vietējos future bez `Send` ierobežojuma, kas atbilst katra kodola izpildlaikam.

Tukšs rezultāts ir skaidra noraidoša atbilde, kas tiek īslaicīgi ielikta kešatmiņā; kļūdas tiek uzskatītas par momentānu neveiksmi, tāpēc tās tiek atkārtotas agrāk.

## Lietošana

Nākamais piemērs atbilst `examples/file_loader.rs`.

```rust
//! Ielādē sertifikātu un privāto atslēgu no hosta nosaukumā nosauktas direktorijas.
//!
//! Adapteris parāda divus izsaukumus, kurus glabātavai jāīsteno: kešatmiņas trāpījuma trūkuma gadījumā lasa `<host>.crt` un
//! `<host>.key`, bet, kad kešatmiņā esošajam sertifikātam beidzas derīguma termiņš, dzēš šos abus failus. Šeit future var pabeigties
//! bez izpildlaika; piemērā tos darbina minimāls aptaujas cikls.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Direktorijas sertifikātu glabātava, kuras atslēga ir hosta nosaukums.
struct FileLoader {
  /// PEM failu glabāšanas pamatdirektorija.
  dir: PathBuf,
}

impl FileLoader {
  /// Izmanto `dir` kā sertifikātu pamatdirektoriju.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Faila ceļš, kas atbilst hostam `host` un paplašinājumam.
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
    // Ja fails vairs neeksistē, uzskata, ka dzēšana ir pabeigta; citas kļūdas nodod kešatmiņai apstrādei.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ja fails vairs neeksistē, uzskata, ka dzēšana ir pabeigta.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Vadīt nekavējoties gatavu future, līdz tas ir pabeigts.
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
  // Ja katalogā nav šīs hostes, ielāde atgriež `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Novecojušas atbildes izdzēš kešatmiņā šai hostei ielādētos sertifikātus un privātos atslēgas.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
