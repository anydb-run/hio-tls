[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angla](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Simpligita ĉina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Kontrakto pri la ŝarĝado de atestiloj inter la dinamika atestila bufrmemoro kaj la suba konservilo.

Tiu crate difinas, kion la bufrmemoro postulas de la konservilo, kaj kion ĝi raportas post la eksvalidiĝo de atestila registro. Ĝi dependas nur de la norma biblioteko; adaptantoj por datumbazo, Redis, S3 aŭ ACME povas realigi tiun kontrakton sen enkonduki TLS-stakon aŭ la hio-rundigan medion.

## Tipoj

- `CertBundle` portas la koditan atestilan ĉenon kaj la privatan ŝlosilon, kaj povas esti konstruita el PEM-teksto aŭ el unu DER-atestilo por ĉiu elemento; `with_scope` deklaras la gastonomon, kiun la atestilo kovras.
- La `Exact` de `CertScope` indikas la precize postulitan gaston, `Wildcard` indikas ĉiujn ununivelajn subdomajnojn sub la ĝenerala domajno derivita el la peto, kaj `Default` indikas ajnan gaston, inkluzive de klientoj, kiuj ne sendis SNI.
- `ExpiredCert` raportas la gaston, por kiu la eksvalidiĝinta atestilo estis ŝargita, la momenton `not_after` kaj la SHA-256-kolerton de la folia atestilo en DER; la konservilo povas surbaze de tiuj informoj kondicie forigi ĝin, sen erare forigi novan atestilon, kiun alia kerno ĵus renovigis.
- `CertLoader` ŝarĝas atestilojn laŭ opcia gastonomo kaj forigas eksvalidiĝintajn atestilojn; ambaŭ metodoj returnas naciajn estontecojn sen la `Send`-limigo, kongruajn kun la laŭkerna rundiga medio.

Malplena rezulto estas klara nea respondo kaj estos mallonge bufrmemorita; eraroj estas momentaj malsukcesoj kaj estos reprovitaj pli frue.

## Uzo

La jena ekzemplo respondas al `examples/file_loader.rs`.

```rust
//! Ŝarĝu atestilon kaj privatan ŝlosilon el direktorio nomita laŭ la gastonomo.
//!
//! La adaptanto montras du alvokojn, kiujn la konservilo devas realigi: kiam la bufrmemoro ne trafas, legu `<host>.crt` kaj
//! `<host>.key`; kiam la bufrmemorita atestilo eksvalidiĝas, forigu tiujn du dosierojn. Ĉi tie la estontecoj povas
//! finiĝi sen rundiga medio; la ekzemplo pelas ilin per minimuma sondociklo.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Atestila konservilo en direktorio, kie la ŝlosilo estas la gastonomo.
struct FileLoader {
  /// La radika direktorio por konservi PEM-dosierojn.
  dir: PathBuf,
}

impl FileLoader {
  /// Uzu `dir` kiel la radikan atestilan direktorion.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Dosiera vojo por la gastonomo `host` kaj la koncerna aldono.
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
    // Se la dosiero jam ne ekzistas, rigardu ĝin kiel forigitan; aliaj eraroj estas transdonitaj al la bufrmemoro.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Se la dosiero jam ne ekzistas, rigardu ĝin kiel forigitan.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Pelu tuj pretan estontecon ĝis ĝi finiĝos.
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
  // Se la direktorio ne enhavas tiun gastonomon, la ŝarĝado returnas `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // La eksvalidiĝraporto forigos el la bufrmemoro la atestilon kaj la privatan ŝlosilon ŝargitajn por tiu gastonomo.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
