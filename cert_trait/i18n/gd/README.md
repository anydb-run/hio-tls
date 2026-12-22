[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Beurla](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Sìneach shìmplidh](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Conbhantas luchdachaidh teisteanasan eadar tasgadan teisteanasan dinimigeach agus an stòras ìosal.

Tha an crate seo a' mìneachadh dè a dh'iarras an tasgadan air an stòras, agus dè a thilleas e nuair a tha clàran teisteanasan air dol seachad. Chan eil e an urra ach ris an leabharlann àbhaisteach; chan fheum co-chòrdadairean stòrais-dàta, Redis, S3 no ACME stac TLS no àrainneachd-ruith hio a thoirt a-steach gus an conbhantas seo a choileanadh.

## Seòrsaichean

- Bheir `CertBundle` leatha slabhraidh teisteanasan chòdaichte agus iuchair phrìobhaideach; faodar a cruthachadh le teacsa PEM no le aon theisteanas DER airson gach eileamaid; `with_scope` a' dearbhadh ainmean-uisge a bheil an teisteanas a' còmhdach.
- Ann an `CertScope`, tha `Exact` a' riochdachadh an t-ainm-uisge mionaideach a chaidh iarraidh, tha `Wildcard` a' riochdachadh gach fo-ainm aon-ìre fo an t-ainm-siocaireach a thèid a thomhas bhon iarrtas, agus tha `Default` a' riochdachadh àrainne sam bith, a' gabhail a-steach cliantan nach do chuir SNI.
- Bheir `ExpiredCert` air ais ainm-uisge an teisteanais a chaidh a luchdadh, am puing-ama `not_after`, agus geàrr-chunntas SHA-256 DER an teisteanais fhàirlich. Faodaidh an stòras sguabadh às air a' bhunait seo gun a bhith a' sguabadh teisteanas ùr a chaidh ùrachadh le cridhe eile.
- Luchdaich `CertLoader` teisteanasan a rèir ainm-uisge roghnach agus sguab e teisteanasan a tha air an ùine aca. Thilleas an dà mhodh am future tùsail gun chuingealachadh `Send`, a rèir àrainneachd-ruith aon-snaithleach gach cridhe.

Tha toradh falamh na fhreagairt àicheil shoilleir agus thèid a chumail san tasgadan airson greis; tha mearachdan nan teip mion-ùine agus thèid feuchainn a-rithist nas tràithe.

## Cleachdadh

Tha an eisimpleir a leanas a' freagairt ri `examples/file_loader.rs`.

```rust
//! Luchdaich teisteanas agus iuchair phrìobhaideach à pasgan ainmichte le ainm-uisge.
//!
//! Tha an co-chòrdadair a' sealltainn an dà ghairm a dh'fheumas an stòras a choileanadh: nuair nach eil an tasgadan ann, leugh `<host>.crt` agus
//! `<host>.key`; nuair a thèid teisteanas tasgadan seachad, sguab às an dà fhaidhle seo. Chan eil feum aig an future an seo air àrainneachd-ruith
//! gus crìoch a chur air; tha an eisimpleir a' cleachdadh lùb phollachaidh as lugha gus an stiùireadh.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Stòras teisteanasan ann am pasganan, le h-ainm-uisge mar iuchair.
struct FileLoader {
  /// Am pasgan-ìre as ìsle far a bheil faidhleachan PEM air an stòradh.
  dir: PathBuf,
}

impl FileLoader {
  /// Cleachd `dir` mar phasgan-ìre nas àirde airson teisteanasan.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Slighe an fhaidhle airson an ainm-uisge `host` agus an leudachadh.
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
    // Ma chan eil am faidhle ann tuilleadh, gabh ris gun deach a sguabadh às; leig leis an tasgadan làimhseachadh mearachdan eile.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ma chan eil am faidhle ann tuilleadh, gabh ris gun deach a sguabadh às.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Stiùir future a tha deiseil sa bhad gus an tèid e seachad.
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
  // Nuair nach eil an t-ainm-uisge ann am pasgan, tilleas an luchdachadh `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Nì an t-aithris seachad teisteanas agus iuchair phrìobhaideach a chaidh a luchdadh airson an t-ainm-uisge sin a sguabadh às an tasgadan.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
