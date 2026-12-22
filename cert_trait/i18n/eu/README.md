[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Ingelesa](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Txineraz sinplifikatua](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Ziurtagiri-dinamikoak gordetzeko kutxa goralearen eta beheko biltegiratzearen arteko ziurtagiriak kargatzeko kontratua.

Crate honek definitzen du kutxa goraleak biltegiratzearen zer eskatzen duen, eta ziurtagiri-erregistroa iraungitu ondoren zer itzultzen duen. Liburutegi estandarra baino ez du behar; datu-baseen, Redisen, S3ren edo ACMEren egokigailuek ez dute TLS stackik edo hio runtimik behar kontratu hau gauzatzeko.

## Motak

- `CertBundle`-k kodeatutako ziurtagiri-katea eta gakoa daramatzat; PEM testu bidez edo elementu bakoitza DER ziurtagiri bakarra izanik eraiki daiteke; `with_scope` funtzioak ziurtagiriak estaltzen dituen ostalari-izena adierazten du.
- `CertScope` motaren `Exact` bertsioak eskaeran adierazitako ostalari zehatza adierazten du, `Wildcard` bertsioak eskaeratik ondorioztatutako domeinu orokorreko maila bakarreko azpidomeinu guztiak adierazten ditu, eta `Default` bertsioak ostalari edozein adierazten du, SNI bidali ez duten bezeroak barne.
- `ExpiredCert`-k iraungitako ziurtagiriaren kargatze-ostalaria, `not_after` unea eta hosto-ziurtagiriaren DER formatuko SHA-256 laburpena itzultzen ditu; biltegiratzeak baldintza horien arabera ezaba ditzake, beste nukleo batek berriki berritutako ziurtagiri berria akatsaz ezabatu gabe.
- `CertLoader`-k ostalari aukeragarriz kargatzen du ziurtagiriak eta iraungituak ezabatzen ditu; bi metodok `Send` murrizketarik gabeko future jatorrak itzultzen dituzte, hiri nukleo-bakarrikoko runtime-arekin bat datorren moduan.

Emaitza hutsa ukazio argia da eta denbora laburrez gordeko da kutxa goralean; akatsak une jakin bateko porrotak dira eta lehenbailehen berriz saiatuko da.

## Erabilera

Hurrengo adibidea `examples/file_loader.rs` fitxategiari dagokio.

```rust
//! Ostalari-izenarekin izendatutako direktorio batetik ziurtagiri bat eta gakoa kargatzea.
//!
//! Egokigailuak erakusten du biltegiratzeak gauzatu behar dituen bi deialdi: kutxa goraleko ukitu ezin denean `<host>.crt` eta
//! `<host>.key` irakurtea, eta kutxa goraleko ziurtagiria iraungitzean bi fitxategi horiek ezabatzea. Hemen futureek ez dute runtimik behar
//! amaitzeko; adibideak ziklo minimo bat erabiltzen ditu haien gidatzeko.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Ostalari-izena gako gisa erabiltzen duen direktorio bateko ziurtagiri-biltegiratzea.
struct FileLoader {
  /// PEM fitxategiak gordetzen dituen erro-direktorioa.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` erabiltzen du ziurtagirien erro-direktorio gisa.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` ostalariaren eta hedapenaren arabera, fitxategiaren bidea.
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
    // Fitxategia dagoeneko ez badago, ezabatzea amaitutzat jotzen da; gainerako akatsak kutxa goraleak kudeatzen ditu.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Fitxategia dagoeneko ez badago, ezabatzea amaitutzat jotzen da.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Berehala prest dagoen future bat abiarazten du amaitu arte.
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
  // Direktorioan ostalari hori ez badago, kargatzeak `Ok(None)` itzultzen du.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Iraungitzearen berriak kutxa goralean ostalari horretarako kargatutako ziurtagiria eta gakoa ezabatzen ditu.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
