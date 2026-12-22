[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Անգլերեն](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Չինարեն (պարզեցված)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Դինամիկ հավաստագրի կաշվածքի և հիմնական պահոցի միջև հավաստագրի բեռնման պայմանագիր։

Այս crate-ը սահմանում է, թե կաշվածքը ինչ է պահանջում պահոցից և ինչ է հաղորդում հավաստագրի գրառման ժամկետը անցնելուց հետո։ Այն կախված է միայն ստանդարտ գրադարանից. տվյալների բազայի, Redis, S3 կամ ACME ադապտերները կարող են իրականացնել այս պայմանագիրը՝ առանց TLS փաթեթի կամ hio ռունտայմի ներմուծելու։

## Տիպեր

- `CertBundle`-ը կրում է կոդավորված հավաստագրերի շղթան և անձնական բանալին. կարող է կառուցվել PEM տեքստից կամ յուրաքանչյուր տարրի համար մեկական DER հավաստագրից. `with_scope`-ը հայտարարում է հավաստագրի ընկալած հոստի անունը։
- `CertScope`-ի `Exact`-ը նշանակում է խնդրված հստակ հոստը, `Wildcard`-ը՝ խնդրանքից արտածված լայնածավալ տիրույթի բոլոր մեկ մակարդակի ենթատիրույթները, `Default`-ը՝ ցանկացած հոստ, այդ թվում՝ SNI չուղարկող հաճախորդները։
- `ExpiredCert`-ը հաղորդում է ժամկետանց հավաստագրի բեռնման հոստը, `not_after` պահը և թելային հավաստագրի DER ֆորմատի SHA-256 ժամադրությունը. պահոցը կարող է դրանց հիման վրա պայմանավորված ջնջել՝ առանց այլ միջուկում հենց նոր թարմացված նոր հավաստագիրը սխալմամբ ջնջելու։
- `CertLoader`-ը բեռնում է հավաստագրերը՝ ըստ պարտադիր չէ նշված հոստի, և ջնջում ժամկետանց հավաստագրերը. երկու մեթոդներն էլ վերադարձնում են առանց `Send` սահմանափակման բնիկ future-ներ՝ համապատասխանելով յուրաքանչյուր միջուկին նվիրված ռունտայմին։

Դատարկ արդյունքը հստակ բացասական պատասխան է և կարճ ժամանակով կաշվածքվում է. սխալները պահանջվող անհապաղ ձախողումներ են և ավելի շուտ կրկնփորձվում են։

## Օգտագործում

Ստորև բերված օրինակը համապատասխանում է `examples/file_loader.rs` ֆայլին։

```rust
//! Բեռնել մեկ հավաստագիր և անձնական բանալի՝ հոստի անունով անվանված պահոցից։
//!
//! Ադապտերը ցուցադրում է պահոցի կողմից իրականացվելիք երկու կանչ. կաշվածքի չհամընկնելիս կարդալ `<host>.crt` և
//! `<host>.key` ֆայլերը, իսկ կաշվածքի հավաստագրի ժամկետն անցնելիս ջնջել այդ երկու ֆայլերը։ Այստեղի future-ը կարող է
//! ավարտվել առանց ռունտայմի, և օրինակում դրանք գործարկվում են նվազագույն փուլային ցիկլով։

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Հոստի անունով բանալիներով պահոցային հավաստագրերի պահոց։
struct FileLoader {
  /// PEM ֆայլերի պահման արմատային պահոց։
  dir: PathBuf,
}

impl FileLoader {
  /// Դիտարկել `dir`-ը որպես հավաստագրերի արմատային պահոց։
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Հոստի `host` և ընդլայնման համապատասխան ֆայլի ուղին։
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
    // Եթե ֆայլն այլևս չկա, դա համարվում է ջնջման ավարտ. մյուս սխալները թողնվում են կաշվածքին։
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Եթե ֆայլն այլևս չկա, դա համարվում է ջնջման ավարտ։
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Գործարկել անմիջապես պատրաստ future-ը մինչև ավարտ։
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
  // Եթե պահոցում այդ հոստը չկա, բեռնումը վերադարձնում է `Ok(None)`։
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ժամկետանցման հաղորդագրությունը ջնջում է կաշվածքում այդ հոստի համար բեռնված հավաստագիրն ու անձնական բանալին։
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
