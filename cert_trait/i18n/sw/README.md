[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Kiingereza](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Kichina Kiarifu](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Agano la kupakia vyeti kati ya akiba ya muda ya vyeti na hifadhi ya msingi.

Crate hii huainisha kile ambacho akiba ya muda inatakiwa kutoka kwenye hifadhi, na kile ambacho inarudisha baada ya rekodi ya vyeti kufikia tarehe ya mwisho. Inategemea tu maktaba sanifu; vifaa vya uunganishaji vya hifadhidata, Redis, S3 au ACME vinaweza kutekeleza agano hili bila kuingiza msimbo wa TLS au mazingira ya hio.

## Aina

- `CertBundle` hubeba mnyororo wa vyeti uliohamishwa na ufunguo binafsi, na inaweza kujengwa kwa maandishi ya PEM au kwa vyeti kimoja cha DER kwa kila kipande; `with_scope` huainisha jina la hosti ambalo vyeti linahusika.
- `CertScope` ya `Exact` inawakilisha hosti hasa iliyoombwa, `Wildcard` inawakilisha maeneo yote ya kiwango kimoja chini ya kikoa cha jumla kinachotokana na ombi, na `Default` inawakilisha hosti yoyote, wakiwemo wateja wasiowasilisha SNI.
- `ExpiredCert` hurudisha hosti iliyopakia vyeti kilichopita muda wake, wakati wa `not_after`, na muhtasari wa SHA-256 wa DER ya vyeti la juu; hifadhi inaweza kufuta kulingana na masharti haya bila kufuta kwa makosa vyeti kipya kilichotajiriwa hivi karibuni na kiini kingine.
- `CertLoader` hupakia vyeti kulingana na hosti inayoweza kuchaguliwa na hufuta vyeti vilivyopita muda wake; mbinu zote mbili hurejesha future asili isiyo na kikomo cha `Send`, iliyoendana na mazingira ya kila kiini cha utendaji wa chembechembe.

Matokeo yasiyokuwa na chochote ni jibu la kukataa lililowazi na hutengenezwa akiba ya muda; makosa ni kushindwa kwa muda mfupi na hutazamiwa kujaribiwa upya mapema zaidi.

## Matumizi

Mfano ulio hapa chini unalingana na `examples/file_loader.rs`.

```rust
//! Kupakia vyeti na ufunguo binafsi kutoka kwenye saraka iliyotajwa kwa jina la hosti.
//!
//! Kifaa cha uunganishaji huonyesha maitizo mawili ambayo hifadhi inahitaji kutekeleza: wakati akiba haijapata, soma `<host>.crt` na
//! `<host>.key`; wakati vyeti vilivyohifadhiwa vimepita muda wake, futa faili hizi mbili. Future hapa haihitaji mazingira ya utendaji ili
//! kukamilika; mfano huu hutumia mzunguko mdogo wa kupima ili kuendesha future hizo.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Hifadhi ya vyeti ya saraka inayotumia jina la hosti kama ufunguo.
struct FileLoader {
  /// Saraka kuu inayohifadhi faili za PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Kutumia `dir` kama saraka kuu ya vyeti.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Njia ya faili inayolingana na hosti `host` na kiendelezo.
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
    // Ikiwa faili haipo tena, hali hiyo huchukuliwa kuwa uondoaji umekamilika; makosa mengine huachwa kwa akiba ya muda.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Ikiwa faili haipo tena, hali hiyo huchukuliwa kuwa uondoaji umekamilika.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Kuendesha future iliyo tayari mara moja hadi ikamilike.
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
  // Ikiwa hosti hiyo haipo kwenye saraka, upakiaji hurejesha `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Taarifa ya kupita muda itaondoa vyeti na ufunguo binafsi vilivyopakwa kwa hosti hiyo kutoka kwenye akiba ya muda.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
