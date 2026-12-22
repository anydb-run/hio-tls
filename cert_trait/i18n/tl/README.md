[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Ingles](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Simplets na Tsino](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Kontrata para sa pag-load ng mga sertipiko sa pagitan ng dynamic na certificate cache at ng underlying storage.

Itinatakda ng crate na ito kung ano ang hinihingi ng cache mula sa storage at kung ano ang ibinabalik kapag nag-expire na ang isang certificate record. Umaasa lamang ito sa standard library; ang mga adapter para sa database, Redis, S3, o ACME ay maaaring magpatupad ng kontratang ito nang hindi kailangang mag-introduce ng TLS stack o ng hio runtime.

## Mga Type

- `CertBundle` ay naglalaman ng naka-encode na certificate chain at private key, at maaaring buuin gamit ang PEM text o isang DER certificate bawat item; idinedeklara ng `with_scope` ang mga hostname na sakop ng sertipiko.
- Ang `Exact` sa `CertScope` ay kumakatawan sa eksaktong hostname na hiniling, ang `Wildcard` ay kumakatawan sa lahat ng single-level subdomain sa ilalim ng wildcard domain na hinango mula sa request, at ang `Default` ay kumakatawan sa anumang hostname, kabilang ang mga client na hindi nagpadala ng SNI.
- Ang `ExpiredCert` ay nagbabalik ng hostname kung saan na-load ang expired na sertipiko, ang `not_after` timestamp, at ang SHA-256 digest ng leaf certificate DER. Batay dito, maaaring burahin ng storage ang sertipiko nang hindi aksidenteng nabubura ang isang bagong sertipiko na kakarenew lang ng ibang core.
- Ang `CertLoader` ay naglo-load ng mga sertipiko ayon sa opsyonal na hostname at nagbubura ng mga expired na sertipiko. Ang parehong method ay nagbabalik ng native future na walang `Send` constraint, na naaayon sa per-core runtime ng mga thread.

Ang empty result ay isang malinaw na negatibong sagot at panandaliang i-cache; ang mga error naman ay itinuturing na panandaliang failure at susubukang ulitin nang mas maaga.

## Paggamit

Ang sumusunod na halimbawa ay tumutugma sa `examples/file_loader.rs`.

```rust
//! Mag-load ng isang sertipiko at private key mula sa isang directory na pinangalanan ayon sa hostname.
//!
//! Ipinapakita ng adapter ang dalawang call na kailangang ipatupad ng storage: kapag cache miss, basahin ang `<host>.crt` at
//! `<host>.key`; kapag nag-expire na ang na-cache na sertipiko, burahin ang dalawang file na ito. Ang future dito ay hindi nangangailangan ng runtime para
//! makumpleto; gumagamit ang halimbawa ng isang minimal na polling loop para patakbuhin ang mga ito.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Isang certificate storage na nakaayos sa directory gamit ang hostname bilang key.
struct FileLoader {
  /// Ang root directory kung saan nakalagay ang mga PEM file.
  dir: PathBuf,
}

impl FileLoader {
  /// Gamitin ang `dir` bilang root directory para sa mga sertipiko.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Ang file path para sa hostname `host` at sa extension.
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
    // Kung wala na ang file, ituturing itong tapos na ang pagbura; ang ibang error ay ipapaubaya sa cache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Kung wala na ang file, ituturing itong tapos na ang pagbura.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Patakbuhin ang isang future na handa nang agad hanggang sa makumpleto.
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
  // Kapag walang ganoong hostname sa directory, magbabalik ang load ng `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Ang pagbabalik ng expired na sertipiko ay magbubura sa cache ng sertipiko at private key na na-load para sa hostname na iyon.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
