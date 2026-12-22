[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ඉංග්‍රීසි](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![සරල චීන](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ගතික සහතික කැෂ් සහ පහළ මට්ටමේ ගබඩාව අතර සහතික ආයාතන ගිවිසුම.

මෙම crate විසින් කැෂ් එක ගබඩාවෙන් ඉල්ලාගන්නා දේ සහ සහතික පටිපටියේ කල්පැවැත්මේ කාලය අවසන් වූ පසු වාර්තා කරන දේ නිර්වචනය කරයි. එය ප්‍රමිත පුස්තකාලය මත පමණක් රඳා පවතින බැවින්, දත්ත සමුදා, Redis, S3 හෝ ACME ඇඩැප්ටර් TLS ස්ටැක් හෝ hio රන්ටයිම් ආනයනය නොකර මෙම ගිවිසුම ක්‍රියාත්මක කළ හැකිය.

## වර්ග

- `CertBundle` විසින් කේතනය කළ සහතික දාමය සහ පෞද්ගලික යතුර රැගෙන යයි; එය PEM පෙළෙන් හෝ එක් එක් අයිතමයක DER සහතිකයක් සමඟින් ගොඩනඟා ගත හැකිය; `with_scope` මඟින් සහතිකය විස්තර කරන ප්‍රධාන නාමය නිවේදනය කරයි.
- `CertScope` හි `Exact` යනු ඉල්ලීමේ නිශ්චිත ප්‍රධාන නාමය නියෝජනය කරයි, `Wildcard` යනු ඉල්ලීමෙන් ව්‍යුත්පන්න වූ වයිල්ඩ්කාඩ් ඩොමේනය යටතේ සියලුම එක්-මට්ටම් උපඩොමේන් නියෝජනය කරයි, `Default` යනු SNI නොපැමිණිය හැකි ප්‍රයෝගිකයන් ඇතුළුව ඕනෑම ප්‍රධාන නාමයක් නියෝජනය කරයි.
- `ExpiredCert` විසින් කල්පැවැත්මේ කාලය අවසන් වූ සහතිකය ආයාතනය කරන ලද ප්‍රධාන නාමය, `not_after` මොහොත සහ මුල් සහතිකයේ DER SHA-256 සාරාංශය වාර්තා කරයි. ගබඩාවට මෙම කොන්දේසිය අනුව ඒවා තත්ත්වයෙන් මකා දැමිය හැකි අතර, වෙනත් කෝරයක් මඟින් මෑතකදී නැවත නිකුත් කරන ලද නව සහතිකයක් වැරදීමෙන් මකා දැමීම වළක්වයි.
- `CertLoader` විකල්ප හෝස්ට් අනුව සහතික පූරණය කර කල් ඉකුත් වූ සහතික ඉවත් කරයි; ක්‍රම දෙකම `Send` සීමාවක් නොමැති native future එකක් ආපසු ලබා දෙන අතර, එය thread-per-core runtime එකට අනුරූප වේ.

හිස් ප්‍රතිඵලය පැහැදිලි ප්‍රතික්ෂේපී පිළිතුරක් වන අතර, කෙටි කාලයකට cache කරනු ලැබේ; දෝෂ තාවකාලික අසාර්ථකත්වයක් ලෙස සැලකෙන බැවින් වඩා ඉක්මනින් retry කරනු ලැබේ.

## භාවිතය

පහත නිදර්ශනය `examples/file_loader.rs` ට අදාළ වේ.

```rust
//! හෝස්ට් නමෙන් හැඳින්වෙන directory එකකින් සහතිකයක් සහ private key එකක් පූරණය කරයි.
//!
//! adapter එක storage එකේ ප්‍රයුක්ත කළ යුතු කැඳවීම් දෙකක් පෙන්වයි: cache miss වූ විට `<host>.crt` කියවීම සහ
//! `<host>.key` කියවීම; cache වූ සහතිකය කල් ඉකුත් වූ විට මෙම ගොනු දෙකම ඉවත් කිරීම. මෙහි future එකට runtime එකක් අවශ්‍ය නොවේ.
//! සම්පූර්ණ කර ගත හැකි අතර, නිදර්ශනයේ ඒවා ප්‍රයෝජනය කිරීමට අවම polling loop එකක් භාවිතා කරයි.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// හෝස්ට් නම key ලෙස භාවිත කරන directory-මුල් සහතික storage එක.
struct FileLoader {
  /// PEM ගොනු තබා ඇති root directory එක.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` සහතික root directory ලෙස භාවිතා කරයි.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` හෝස්ට් සහ extension එකට අදාළ ගොනු පථය.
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
    // ගොනුව දැන් නොමැති නම් ඉවත් කිරීම සම්පූර්ණ වූ බව සැලකේ; අනෙකුත් දෝෂ cache එකට භාර දේ.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ගොනුව දැන් නොමැති නම් ඉවත් කිරීම සම්පූර්ණ වූ බව සැලකේ.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// වහාම සූදානම් future එකක් සම්පූර්ණ වන තෙක් drive කරයි.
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
  // directory එකේ එම හෝස්ට් නොමැති විට, load කරන විට `Ok(None)` ආපසු ලබා දේ.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // කල් ඉකුත් වූ දැනුම්දීම මගින් එම හෝස්ට් සඳහා cache කර තිබූ සහතිකය සහ private key ඉවත් කරයි.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
