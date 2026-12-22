[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ഇംഗ്ലീഷ്](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ലളിത ചൈനീസ്](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ഡൈനാമിക് സർട്ടിഫിക്കറ്റ് കാഷും അടിത്തറ സ്റ്റോറേജും തമ്മിലുള്ള സർട്ടിഫിക്കറ്റ് ലോഡിംഗ് കരാർ.

ഈ crate കാഷ് സ്റ്റോറേജിൽനിന്ന് എന്താണ് ആവശ്യപ്പെടുന്നതെന്നും സർട്ടിഫിക്കറ്റ് റെക്കോർഡ് കാലഹരണപ്പെട്ട ശേഷം എന്താണ് തിരികെ നൽകുന്നതെന്നും നിർവചിക്കുന്നു. ഇത് സ്റ്റാൻഡേർഡ് ലൈബ്രറിയെ മാത്രം ആശ്രയിക്കുന്നതിനാൽ, ഡാറ്റാബേസ്, Redis, S3 അല്ലെങ്കിൽ ACME അഡാപ്റ്ററുകൾക്ക് TLS സ്റ്റാക്കോ hio റൺടൈമോ ഉൾപ്പെടുത്താതെ ഈ കരാർ നടപ്പിലാക്കാം.

## തരങ്ങൾ

- `CertBundle` എൻകോഡ് ചെയ്ത സർട്ടിഫിക്കറ്റ് ചെയിനും സ്വകാര്യ കീയും വഹിക്കുന്നു; PEM ടെക്സ്റ്റോ ഓരോന്നും ഒരു DER സർട്ടിഫിക്കറ്റായി ഉപയോഗിച്ചോ ഇത് നിർമിക്കാം; `with_scope` സർട്ടിഫിക്കറ്റ് ഉൾക്കൊള്ളുന്ന ഹോസ്റ്റ്നാമുകൾ പ്രഖ്യാപിക്കുന്നു.
- `CertScope`-ലെ `Exact` അഭ്യർഥിച്ച കൃത്യമായ ഹോസ്റ്റിനെ സൂചിപ്പിക്കുന്നു, `Wildcard` അഭ്യർഥനയിൽനിന്ന് നിർണയിക്കുന്ന വൈൽഡ്‌കാർഡ് ഡൊമെയ്നിലെ എല്ലാ ഒറ്റ-ലെവൽ സബ്‌ഡൊമെയ്നുകളെയും സൂചിപ്പിക്കുന്നു, `Default` ഏത് ഹോസ്റ്റിനെയും സൂചിപ്പിക്കുന്നു, SNI അയച്ചിട്ടില്ലാത്ത ക്ലയന്റുകളും അതിൽ ഉൾപ്പെടും.
- `ExpiredCert` കാലഹരണപ്പെട്ട സർട്ടിഫിക്കറ്റ് ലോഡ് ചെയ്ത ഹോസ്റ്റും `not_after` സമയവും ലീഫ് സർട്ടിഫിക്കറ്റ് DER-ന്റെ SHA-256 ഡൈജസ്റ്റും തിരികെ നൽകുന്നു; സ്റ്റോറേജ് ഇതിന്റെ അടിസ്ഥാനത്തിൽ കണ്ടിഷനൽ ഡിലീറ്റ് ചെയ്യാം, മറ്റൊരു കോറിൽ പുതുക്കിയ പുതിയ സർട്ടിഫിക്കറ്റ് തെറ്റിദ്ധരിച്ച് ഡിലീറ്റ് ചെയ്യപ്പെടില്ല.
- `CertLoader` തിരഞ്ഞെടുക്കാവുന്ന ഹോസ്റ്റിനനുസരിച്ച് സർട്ടിഫിക്കറ്റുകൾ ലോഡ് ചെയ്യുകയും കാലഹരണപ്പെട്ട സർട്ടിഫിക്കറ്റുകൾ ഡിലീറ്റ് ചെയ്യുകയും ചെയ്യുന്നു; രണ്ട് മെത്തഡുകളും `Send` നിയന്ത്രണമില്ലാത്ത നേറ്റീവ് future-കളാണ് തിരികെ നൽകുന്നത്, ഓരോ കോറിലെയും റൺടൈമുമായി പൊരുത്തപ്പെടുന്നു.

ശൂന്യ ഫലം വ്യക്തമായ നിഷേധ ഉത്തരമാണ്, അത് ചെറിയ സമയത്തേക്ക് കാഷ് ചെയ്യും; പിശകുകൾ തൽക്കാലിക പരാജയങ്ങളായതിനാൽ നേരത്തേ പുനഃപ്രയത്നിക്കും.

## ഉപയോഗം

താഴെയുള്ള ഉദാഹരണം `examples/file_loader.rs`-നോട് അനുരൂപമാണ്.

```rust
//! ഹോസ്റ്റ്നാമുകൾകൊണ്ട് പേരിട്ട ഡയറക്ടറികളിൽനിന്ന് ഒരു സർട്ടിഫിക്കറ്റും സ്വകാര്യ കീയും ലോഡ് ചെയ്യുന്നു.
//!
//! അഡാപ്റ്റർ സ്റ്റോറേജ് നടപ്പിലാക്കേണ്ട രണ്ട് കോളുകൾ പ്രദർശിപ്പിക്കുന്നു: കാഷ് മിസ്സ് സംഭവിക്കുമ്പോൾ `<host>.crt`-ഉം
//! `<host>.key`-ഉം വായിക്കുക; കാഷ് ചെയ്ത സർട്ടിഫിക്കറ്റ് കാലഹരണപ്പെടുമ്പോൾ ഈ രണ്ട് ഫയലുകളും ഡിലീറ്റ് ചെയ്യുക. ഇവിടെയുള്ള future-കൾക്ക്
//! പൂർത്തിയാകാൻ റൺടൈം ആവശ്യമില്ല; ഉദാഹരണത്തിൽ അവയെ പ്രവർത്തിപ്പിക്കാൻ ഒരു ന്യൂനതമ പോളിംഗ് ലൂപ്പാണ് ഉപയോഗിക്കുന്നത്.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ഹോസ്റ്റ്നാമിനെ കീയായി ഉപയോഗിക്കുന്ന ഡയറക്ടറി സർട്ടിഫിക്കറ്റ് സ്റ്റോറേജ്.
struct FileLoader {
  /// PEM ഫയലുകൾ സൂക്ഷിക്കുന്ന റൂട്ട് ഡയറക്ടറി.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` സർട്ടിഫിക്കറ്റ് റൂട്ട് ഡയറക്ടറിയായി ഉപയോഗിക്കുന്നു.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` എന്ന ഹോസ്റ്റും വിപുലീകരണവും അനുരൂപമായ ഫയൽ പാത.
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
    // ഫയൽ ഇല്ലാതായാൽ ഡിലീറ്റ് പൂർത്തിയായതായി കണക്കാക്കും; മറ്റ് പിശകുകൾ കാഷ് കൈകാര്യം ചെയ്യും.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ഫയൽ ഇല്ലാതായാൽ ഡിലീറ്റ് പൂർത്തിയായതായി കണക്കാക്കും.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// ഉടൻ തന്നെ തയ്യാറാകുന്ന ഒരു future പൂർത്തിയാകുന്നതുവരെ പ്രവർത്തിപ്പിക്കുന്നു.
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
  // ഡയറക്ടറിയിൽ ആ ഹോസ്റ്റ് ഇല്ലെങ്കിൽ, ലോഡ് `Ok(None)` തിരികെ നൽകും.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // കാലഹരണപ്പെട്ടതായി റിപ്പോർട്ട് ചെയ്യുമ്പോൾ, ആ ഹോസ്റ്റിനായി കാഷ് ചെയ്ത സർട്ടിഫിക്കറ്റും സ്വകാര്യ കീയും ഡിലീറ്റ് ചെയ്യും.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
