[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inglise keel](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Lihtsustatud hiina keel](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Dünaamilise sertifikaadi vahemälu ja aluskihi salvestusruumi vaheline sertifikaatide laadimisleping.

See crate määratleb, mida vahemälu salvestusruumilt nõuab ning mida tagastatakse pärast sertifikaadi aegumist. See sõltub ainult standardteegist – andmebaasi, Redis, S3 või ACME adapterid saavad selle lepingu rakendada ilma TLS-i tehnoloogiahunnikut või hio käituskeskkonda sisse tuumata.

## Tüübid

- `CertBundle` kannab kodeeritud sertifikaadiahela ja privaatvõtme ning selle saab konstrueerida kas PEM-tekstist või iga sertifikaadi kohta ühest DER-sertifikaadist; `with_scope` määratleb hosti nime, mida sertifikaat katseb.
- `CertScope` tüübi `Exact` tähistab päringu täpset hosti, `Wildcard` kõiki ühetasemelisi alamdomeene päringust tuletatud wildcard-domeeni all ning `Default` suvalist hosti, sealhulgas kliente, kes pole SNI-d saatnud.
- `ExpiredCert` tagastab aegunud sertifikaadi laadimiseks kasutatud hosti, `not_after` ajahetke ning lehesertifikaadi DER-koodi SHA-256 kokkuvõtte. Salvestusruum saab selle alusel tingimuslikult kustutada, et ei kustutaks kogemata teise tuuma just uuendatud uut sertifikaati.
- `CertLoader` laadib valikulise hosti jaoks sertifikaadid ning kustutab aegunud sertifikaadid. Mõlemad meetodid tagastavad `Send`-piiranguta kohalikud future'd, mis vastavad ühe lõnga ühe tuuma käituskeskkonnale.

Tühi tulemus on selge eitav vastus ja vahemällu lühikeseks ajaks salvestatakse; vead on hetkelised ebaõnnestumised ning neid proovitakse varem uuesti.

## Kasutamine

Järgmine näide vastab failile `examples/file_loader.rs`.

```rust
//! Laadib hosti nime järgi nimetatud kaustast ühe sertifikaadi ja privaatvõtme.
//!
//! Adapter näitab kahte salvestusruumile vajalikku kõnet: vahemälu tabamata jäämisel loetakse failid `<host>.crt` ja
//! `<host>.key`; kui vahemällu salvestatud sertifikaat aegub, kustutatakse need kaks faili. Siinset future't ei vaja
//! täitmiseks käituskeskkonda, näide ajab neid edasi minimaalse pollimissilmuga.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Hosti nime võtmeks kasutav kaustapõhine sertifikaadisalvestus.
struct FileLoader {
  /// PEM-faile sisaldava kausta juur.
  dir: PathBuf,
}

impl FileLoader {
  /// Kasutab `dir`-i sertifikaatide juurkaustana.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Hostile `host` ja laiendile vastav failitee.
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
    // Kui faili enam ei leidu, loetakse kustutamine lõpuleviiduks; muud vead jäetakse vahemälu käsitlema.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Kui faili enam ei leidu, loetakse kustutamine lõpuleviiduks.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Ajab kohe valmisolevat future't, kuni see lõpeb.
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
  // Kui kaustas pole antud hosti, tagastab laadimine `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Aegumisteade kustutab vahemälust selle hosti jaoks laaditud sertifikaadi ja privaatvõtme.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
