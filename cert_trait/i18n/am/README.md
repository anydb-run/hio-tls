[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![እንግሊዝኛ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ቀላል ቻይንኛ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

በዳይናሚክ የስርዓተ መለያ ማከማቻ እና በታችኛው የማከማቻ መካከል ያለው የስርዓተ መለያ ጭነት ውል።

ይህ crate ማከማቻው ከማከማቻው ምን እንደሚጠይቅ እና የስርዓተ መለያ መዝገቡ ከተሟላ በኋላ ምን እንደሚመልስ ይወስናል። የመደበኛ ላይብረሪን ብቻ ስለሚመረኮዝ፣ የዳታቤዝ፣ Redis፣ S3 ወይም ACME አዳፕተሮች ይህንን ውል ለመተግበር TLS ስታክ ወይም hio ራንታይም መያዝ አያስፈልጋቸውም።

## ዓይነቶች

- `CertBundle` የተመዘገበ የስርዓተ መለያ ሰንሰለትን እና የግል ቁልፍን ይይዛል፤ በPEM ጽሑፍ ወይም በእያንዳንዱ DER ስርዓተ መለያ ሊገነባ ይችላል፤ `with_scope` የስርዓተ መለያው የሚሸፍነውን ዋና የሆስት ስም ይገልጻል።
- `CertScope` ውስጥ `Exact` የተጠየቀውን ትክክለኛ ሆስት ያመለክታል፣ `Wildcard` በጥያቄው ከተደረደረው ሰፊ ዶሜይን ሥር ያሉትን ሁሉንም አንድ-ደረጃ ንዑስ ዶሜይኖች ያመለክታል፣ `Default` ደግሞ SNI ያልላኩ ክላይንቶችን ጨምሮ ማንኛውንም ሆስት ያመለክታል።
- `ExpiredCert` የተሟሉትን ምስክር ወረቀቶች የሚያስተላልፉትን ማስተናገጃ፣ የ`not_after` ጊዜን እና የወለል ምስክር ወረቀቱን DER SHA-256 ማጠቃለያ ይመልሳል፤ መደብሩ በዚህ መስፈርት መሠረት ሊያስወግድ ይችላል፣ ሌላ ኮር አሁን የራቀውን አዲስ ምስክር ወረቀት ግን በስህተት አያስወግድም።
- `CertLoader` በምርጫ ማስተናገጃ ላይ ምስክር ወረቀቶችን ያስገባል እና የተሟሉትን ምስክር ወረቀቶች ያስወግዳል፤ ሁለቱም ዘዴዎች `Send` ገደብ የሌለውን ተፈጥሯዊ future ይመልሳሉ፣ ይህም በእያንዳንዱ ኮር ላይ ከሚሰራው የጥቅስ ጥራት ጋር ይስማማል።

ባዶ ውጤት ግልጽ አሉታዊ መልስ ሲሆን ለአጭር ጊዜ ይቀመራል፤ ስህተት ግን የወቅቱ ጫፋት ስለሆነ በቅሳይ ጊዜ እንደገና ይሞከራል።

## አጠቃቀም

የሚከተለው ምሳሌ ከ`examples/file_loader.rs` ጋር ይዛመዳል።

```rust
//! ከማስተናገጃ ስም ተሰምቶ የተፈጠረ መሐል አንድ ምስክር ወረቀት እና የግል ቁልፍ ይጫን።
//!
//! አዳፕተሩ መደብሩ ሊያከናውናቸው የሚገቡትን ሁለት ጥሪዎች ያሳያል፦ ካሽ ሲያልቅ `<host>.crt`ን ማንበብ እና
//! `<host>.key`ን፤ የተቀመሬው ምስክር ወረቀት ሲሟላ ሁለቱንም ፋይሎች ያስወግዳል። እዚህ ያሉት futures ጥራት ሳይኖርም
//! ሊጠናቀቅ ይችላል፤ ምሳሌው አንድ አነስተኛ የመመርመሪያ ዑደት በመጠቀም እነሆን ያንቀሳቅሳል።

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// በማስተናገጃ ስም ላይ የተመሠረተ የምስክር ወረቀት መደብር።
struct FileLoader {
  /// PEM ፋይሎችን ለማስቀመጥ የሚያገለግል ሥር መሐል።
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`ን እንደ ምስክር ወረቀት ሥር መሐል ይጠቀማል።
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ለማስተናገጃ `host` እና ለተስፋፋይ ስም የሚዛመደው የፋይል መንገድ።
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
    // ፋይሉ ከሌለ መሰላቱ ተጠናቋል ተብሎ ይቆጠራል፤ ሌሎች ስህተቶች ለካሽ ይተዋሉ።
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ፋይሉ ከሌለ መሰላቱ ተጠናቋል ተብሎ ይቆጠራል።
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// ወዲያውኑ ዝግጁ የሆነ futureን እስኪጠናቀቅ ድረስ ያንቀሳቅሳል።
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
  // መሐሉ ውስጥ ማስተናገጃው ከሌለ፣ ጭነቱ `Ok(None)` ይመልሳል።
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // የመሟላኝ ማሳወቂያ ለዚያ ማስተናገጃ ከካሽ የተጫኑትን ምስክር ወረቀት እና የግል ቁልፍ ያስወግዳል።
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
