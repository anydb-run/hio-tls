[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Béarla](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Sínis Shimplithe](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Conradh luchtaithe teagmhálacha idir cáithnigh theagmhálacha dinimiciúla agus an stóras bunleibhéil.

Sainíonn an crate seo cad a iarrann an cháithnigh ar an stóras agus cad a thugtar ar ais nuair a théann taifead teagmhála in éag. Ní bhraitheann sé ach ar an leabhar caighdeánach; is féidir le comhtháthaithe do bhunachair sonraí, Redis, S3 nó ACME an chonradh seo a chur i gcrích gan staic TLS ná rithneach hio a thabhairt isteach.

## Ciniálacha

- Iompraíonn `CertBundle` slabhra teagmhálacha arna gcódiú agus eochair phríobháideach; is féidir é a thógáil as téacs PEM nó as teagmhálacha DER, ceann amháin in aghaidh an eilimint. Leagann `with_scope` síos na hainmneacha óstáin a dhéanann an teagmháil ar fáil.
- In `CertScope`, ciallaíonn `Exact` an t-óstán cruinn a iarradh, ciallaíonn `Wildcard` gach fo-ainm aonleibhéil faoin ainm uileghabhálach a tháirgtear ón iarratas, agus ciallaíonn `Default` aon óstán ar bith, lena n-áirítear cliant nach seolann SNI.
- Tabharann `ExpiredCert` ar ais an t-óstán arna luchtú don teagmháil atá in éag, an tráth `not_after`, agus achoimre SHA-256 an teagmhála fhoilsíochta i DER. Is féidir leis an stóras scriosadh a dhéanamh ar an mbonn sin gan teagmháil nua a dh'fhuaraíodh díreach ar chroí eile a scriosadh de dháil.
- Luchtóidh `CertLoader` teagmhálacha de réir óstáin roghaigh agus scriosfaidh sé teagmhálacha atá in éag. Tugann an dá mhodh ar ais amhadh amhach gan srian `Send`, ag teacht le rithneach aon-snáithín-in-aghaidh-gach-croí.

Is freagra diúltach soiléir é toradh folamh, agus taisceadh go sealadach é; is teip shealadach í earráid, agus déanfar iarracht arís níos luaithe.

## Úsáid

Is ionann an sampla seo a leanas agus `examples/file_loader.rs`.

```rust
//! Luchtaigh teagmháil agus eochair phríobháideach ó fhaisnéiseoir arna ainmniú de réir ainm óstáin.
//!
//! Léiríonn an comhtháthú an dá ghlaoch a chaithfidh an stóras a chur i gcrích: nuair nach bhfuil bua sa cháithnigh, léigh `<host>.crt` agus
//! `<host>.key`; nuair a théann an teagmháil atá i gcaithnigh in éag, scrios an dá chomhad seo. Ní gá don amhadh anseo rithneach a bheith ann chun
//! é a chríochnú; úsáideann an sampla ciorcal poill íogala chun iad a thiomáint.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Stóras teagmhálacha fhaisnéiseora, arb é ainm an óstáin an eochair.
struct FileLoader {
  /// An babháil bhunúsach chun comhaid PEM a stóráil.
  dir: PathBuf,
}

impl FileLoader {
  /// Úsáid `dir` mar bhabháil bhunúsach na dteastas.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// An bealach comhaid don óst `host` agus don fhorleagan.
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
    // Má tá an comhad imithe, meastar go bhfuil an scriosadh críochnaithe; déantar earrálacha eile a láimhseáil ag an gcache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Má tá an comhad imithe, meastar go bhfuil an scriosadh críochnaithe.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Ag spreagadh future atá réidh láithreach go dtí go mbeidh sé críochnaithe.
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
  // Nuair nach bhfuil an t-óst sa bhabháil, tugann an luchtú `Ok(None)` ar ais.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Scriosfaidh an tuairisc thearmaitheach na teastais agus na príomhfhiosrúcháin a luchtaití don óst sa chache.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
