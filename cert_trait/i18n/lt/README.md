[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglų kalba](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Paprastoji kinų kalba](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Sertifikatų įkėlimo sutartis tarp dinaminės sertifikatų talpyklos ir bazinės saugyklos.

Šis crate apibrėžia, ko talpykla prašo saugyklos ir ką praneša pasibaigus sertifikatų įrašo galiojimui. Jis remiasi tik standartinėmis bibliotekomis, todėl duomenų bazių, Redis, S3 ar ACME adapteriai gali įgyvendinti šią sutartį neįtraukdami TLS krūvos ar hio vykdymo aplinkos.

## Tipai

- `CertBundle` neša užkoduotą sertifikatų grandinę ir privačiąją raktą; jį galima sudaryti iš PEM teksto arba kiekvienam elementui skirto DER sertifikato. `with_scope` nurodo sertifikatui priskirtus pagrindinių domenų pavadinimus.
- `CertScope` variantas `Exact` reiškia tiksliai nurodytą pagrindinį domeną, `Wildcard` – visus vieno lygio subdomenus pagal iš užklausos išvestą laukinįjį domeną, o `Default` – bet kurį pagrindinį domeną, įskaitant klientus, nesiuntusius SNI.
- `ExpiredCert` praneša apie pasibaigusio galiojimo sertifikatą: įkelto pagrindinio domeno pavadinimą, `not_after` momentą ir lapinio sertifikato DER SHA-256 maišą. Saugykla gali pagal šias sąlygas ištrinti sertifikatą, netrukdydama kito branduolio ką tik atnaujintam sertifikato kopijai.
- `CertLoader` įkelia sertifikatus pagal neprivalomą pagrindinio domeno pavadinimą ir ištrina pasibaigusius sertifikatus. Abu metodai grąžina natūralius future be `Send` apribojimo, atitinkančius vieno gijo per branduolį vykdymo aplinką.

Tuščias rezultatas yra aiškus neigiamas atsakymas ir trumpam įrašomas į talpyklą; klaidos laikomos momentiniais nesėkmės atvejais, todėl bandymas kartojamas anksčiau.

## Naudojimas

Žemiau pateiktas pavyzdys atitinka `examples/file_loader.rs`.

```rust
//! Įkelia sertifikatą ir privačiąją raktą iš katalogo, pavadinto pagrindinio domeno vardu.
//!
//! Adapteris parodo dvi saugyklai įgyvendintinas funkcijas: talpyklos trūkumo atveju skaitant `<host>.crt` ir
//! `<host>.key`, o talpykloje esančiam sertifikatui pasibaigus galiojimui – ištrinant abu failus. Čia pateikti future gali
//! būti užbaigti be vykdymo aplinkos, todėl pavyzdyje jiems vykdyti naudojamas minimalus apklausos ciklas.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Katalogo saugykla, kurioje pagrindinio domeno pavadinimas naudojamas kaip raktas.
struct FileLoader {
  /// Viršutinis katalogas, kuriame saugomi PEM failai.
  dir: PathBuf,
}

impl FileLoader {
  /// Nustato `dir` kaip sertifikatų viršutinį katalogą.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Failo kelias, atitinkantis pagrindinio domeno pavadinimą `host` ir plėtinį.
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
    // Jei failo nebėra, ištrynimas laikomas baigtu; kitas klaidas pritaria talpykla.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Jei failo nebėra, ištrynimas laikomas baigtu.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Vykdo iškart paruoštą future tol, kol jis bus užbaigtas.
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
  // Jei kataloge nėra šio pagrindinio domeno pavadinimo, įkėlimas grąžina `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Pranešimas apie pasibaigusį galiojimą ištrina talpykloje šiam pagrindiniam domenui įkeltus sertifikatą ir privačiąją raktą.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
