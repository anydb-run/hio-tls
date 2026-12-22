[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Englanti](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Yksinkertaistettu kiina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Dynaamisen varustevälimuistin ja alustatason tallennusjärjestelmän välinen varusteen lataussopimus.

Tämä crate määrittää, mitä välimuisti pyytää tallennusjärjestelmältä ja mitä se ilmoittaa varustetietueen vanhentumisen jälkeen. Se perustuu ainoastaan standardikirjastoon, joten tietokanta-, Redis-, S3- tai ACME-sovitukset voivat toteuttaa tämän sopimuksen ilman TLS-työkalukirjaston tai hio-runtimeen käyttöönottoa.

## Tyypit

- `CertBundle` sisältää koodatun varusteketjun ja yksityisen avaimen, ja sen voi muodostaa PEM-tekstistä tai yksittäisistä DER-varusteista; `with_scope` määrittää varusteen kattamat isännänimet.
- `CertScope`-tyypin `Exact` tarkoittaa pyynnössä esiintyvää täsmällistä isäntää, `Wildcard` kaikkia pyynnöstä johdettuja yksitasoisia alidomeeneja yleisnimen alla ja `Default` mitä tahansa isäntää, myös SNI:ta lähettämättömiä asiakkaita.
- `ExpiredCert` ilmoittaa vanhentuneen varusteen lataamisvastuullisen isännän, `not_after`-hetken sekä lehtivarusteen DER-koodauksen SHA-256-yhteenvetotuloksen. Tallennusjärjestelmä voi poistaa varusteen näiden tietojen perusteella ehtoineen ilman, että se vahinkoittaa toisella ytimellä juuri uudistettua varustetta.
- `CertLoader` lataa valinnaisen isännän varusteet ja poistaa vanhentuneet varusteet. Molemmat metodit palauttavat alkuperäisen future-tyypin ilman `Send`-rajoitusta, mikä vastaa ydintä kohti suunniteltua lankaruntimea.

Tyhjä tulos on selvä kielteinen vastaus, joka välimuistoidaan lyhyeksi ajaksi; virheet ovat hetkellisiä epäonnistumisia, joita yritetään uudelleen aiemmin.

## Käyttö

Seuraava esimerkki vastaa `examples/file_loader.rs`-tiedostoa.

```rust
//! Lataa isännänimen mukaan nimetystä hakemistosta varuste ja yksityinen avain.
//!
//! Sovitin esittää kaksi tallennusjärjestelmän toteuttamaa kutsua: kun välimuistikauppa ei osu, lue `<host>.crt` ja
//! `<host>.key`; kun välimuistissa oleva varuste vanhenee, poista nämä kaksi tiedostoa. Tässä future ei tarvitse runtimea
//! suoritettavakseen, ja esimerkki ohjaa niitä pienimmällä pollaussilmükellä.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Hakemistopohjainen varustetallennus, jonka avaimena on isännänimi.
struct FileLoader {
  /// PEM-tiedostojen juurihakemisto.
  dir: PathBuf,
}

impl FileLoader {
  /// Määrittää `dir`-hakemiston varusteiden juureksi.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Tiedoston polku isännälle `host` ja tiedostopäätteelle.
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
    // Jos tiedosto ei enää ole olemassa, poistamisen katsotaan toteutuneen; muut virheet jätetään välimuistin käsiteltäväksi.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Jos tiedosto ei enää ole olemassa, poistamisen katsotaan toteutuneen.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Ohjaa välittömästi valmista futurea sen valmistumiseen asti.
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
  // Jos hakemistossa ei ole kyseistä isäntää, lataus palauttaa `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Vanhentumisilmoitus poistaa välimuistista kyseiselle isännälle ladatut varuste ja yksityinen avain.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
