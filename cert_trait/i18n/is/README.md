[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Einföld kínversk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Samkomul um hleðslu vottorða milli kvikrar vottorðabúffers og undirliggjandi geymslu.

Þessi crate skilgreinir hvað búfferið óskar eftir frá geymslunni og hvað það tilkynnir þegar vottorðsskrárunni rennur út. Hann styðst eingöngu við staðalbókasafnið; gagnagrunns-, Redis-, S3- eða ACME-viðmót geta uppfyllt þetta samkomul án þess að innleiða TLS-stakk eða hio-keðjustýringu.

## Tegundir

- `CertBundle` ber með sér kóðaða vottorðakeðju og einkalykil og má búa til úr PEM-texta eða DER-vottorðum (eitt fyrir hvern hlut); `with_scope` tilgreinir gildishluta sem vottorðið nær yfir.
- Hlutfallið `Exact` í `CertScope` táknar nákvæma gildishlutanum sem óskað er eftir, `Wildcard` táknar alla einstaka undirgilda undir almennum gildishluta sem leiddur er af beiðninni og `Default` táknar hvaða gildishluta sem er, þar á meðal viðskiptavini sem senda ekki SNI.
- `ExpiredCert` tilkynnir gildishlutann sem útrunnna vottorð var hlaðið fyrir, `not_after`-tímapunktinn og SHA-256-dreifimynd af DER-gögnunum í blaðvottorðinu. Geymslan getur þá eytt vottorðinu skilyrðislaust án þess að eyða óvart nýju vottorði sem annar kjarni hefur rétt nýlega.
- `CertLoader` hleður vottorð eftir valfrjálslegum gildishluta og eyðir útrunnin vottorð. Báðar aðgerðirnar skila innfæddum future án `Send`-skorðunar, í samræmi við þræð-a-kjarna keðjustýringu.

Tóm niðurstaða er skýr neikvæð svar og er geymd í búfferi í stutta tíma; villur teljast tímabundnir hörmungar og eru reyndar aftur fyrr.

## Notkun

Eftirfarandi dæmi samsvarar `examples/file_loader.rs`.

```rust
//! Hleð vottorð og einkalykil úr möppu sem nefnd er eftir gildishluta.
//!
//! Viðmótið sýnir tvær köllunir sem geymslan þarf að útfæra: þegar búfferið skilar ekki niðurstöðu er lesið úr `<host>.crt` og
//! `<host>.key`; þegar vottorð í búfferi rennur út eru þessar tvær skrár eytt. Future-ið hér þarf ekki keðjustýringu til að
//! ljúka; dæmið keyrir þau með lágmarks endurtekningarslyngu.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Vottorðageymsla í möppu þar sem gildishlutinn er lykillinn.
struct FileLoader {
  /// Rótarmappa fyrir PEM-skrár.
  dir: PathBuf,
}

impl FileLoader {
  /// Notaðu `dir` sem rótarmöppu vottorða.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Skráarleið fyrir gildishlutann `host` og útdráttinn.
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
    // Ef skráin er ekki lengur til telst eyðingin lokið; aðrar villur eru látnar búfferinu sinna.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ef skráin er ekki lengur til telst eyðingin lokið.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Keyrðu future sem er tilbúið samstundis þar til það lýkur.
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
  // Ef gildishlutinn er ekki í möppunni skilar hleðslan `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Við tilkynningu um útrunnið vottorð eru vottorðið og einkalykillinn sem hlaðnir voru fyrir gildishlutann eytt úr búfferinu.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
