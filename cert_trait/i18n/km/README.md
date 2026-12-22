[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ចិនសាមញ្ញ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

កិច្ចព្រមព្រៀងផ្ទុកវិញ្ញាបនបត្ររវាងកាស្សវិញ្ញាបនបត្ររចនាសម្ព័ន្ធ និងកន្លែងទុកទិន្នន័យកម្រិតទាប។

crate នេះកំណត់ថា កាស្សស្នើសុំអ្វីពីកន្លែងទុក និងអ្វីត្រូវបានរាយការណ៍ត្រឡប់មកវិញបន្ទាប់ពីកំណត់ត្រាវិញ្ញាបនបត្រផុតកំណត់។ វាពឹងផ្អែកតែលើសៀវភៅស្តង់ដារប៉ុណ្ណោះ ដូច្នេះអាដាប់ទ័រសម្រាប់មូលដ្ឋានទិន្នន័យ Redis S3 ឬ ACME អាចអនុវត្តកិច្ចព្រមព្រៀងនេះដោយមិនចាំបាច់នាំចូលស្តេក TLS ឬពេលវេលាដំណើរការ hio ទេ។

## ប្រភេទ

- `CertBundle` ផ្ទុកខ្សែវិញ្ញាបនបត្រដែលបានកូដ និងសោឯកជន ដែលអាចបង្កើតពីអត្ថបទ PEM ឬវិញ្ញាបនបត្រ DER មួយសម្រាប់កំណត់នីមួយៗ; `with_scope` ប្រកាសឈ្មោះម៉ាស៊ីនដែលវិញ្ញាបនបត្រគ្របដណ្ដប់។
- `Exact` នៃ `CertScope` តំណាងឱ្យម៉ាស៊ីនជាក់លាក់ដែលបានស្នើសុំ `Wildcard` តំណាងឱ្យដែមែនអនុដែនកម្រិតមួយទាំងអស់ក្រោមដែមែនទូទៅដែលបានសន្និដ្ឋានពីសំណើសុំ ហើយ `Default` តំណាងឱ្យម៉ាស៊ីនណាមួយ រួមទាំងអតិថិជនដែលមិនបានផ្ញើ SNI ផងដែរ។
- `ExpiredCert` រាយការណ៍ត្រឡប់មកវិញនូវម៉ាស៊ីនដែលបានផ្ទុកវិញ្ញាបនបត្រផុតកំណត់ ពេលវេលា `not_after` និងសង្ខេប SHA-256 របស់ DER វិញ្ញាបនបត្រស្លឹក ដើម្បីឱ្យកន្លែងទុកអាចលុបវាតាមលក្ខខណ្ឌនេះ ដោយមិនលុបវិញ្ញាបនបត្រថ្មីដែលខ្លោងផ្សេងទៀតទើបតែត្រួសត្រាយដោយច្រឡំ។
- `CertLoader` ផ្ទុកវិញ្ញាបនបត្រតាមម៉ាស៊ីនដែលអាចជ្រើសរើស និងលុបវិញ្ញាបនបត្រផុតកំណត់ ដោយមេធូដទៃទាំងពីរត្រឡប់ future ដើមដែលមិនមានការរឹតត្បិត `Send` ដែលស្របនឹងពេលវេលាដំណើរការខ្លោងក្នុងមួយខ្លួន។

លទ្ធផលទទេគឺជាចម្លើយបដិសេធដោយច្បាស់លាស់ ហើយនឹងត្រូវបានកាស្សរក្សាទុកមួយរយៈខ្លី; កំហុសគឺជាបរាជ័យបណ្ដោះអាសន្ន ហើយនឹងត្រូវសាកល្បងឡើងវិញកាន់តែឆាប់។

## ការប្រើប្រាស់

ឧទាហរណ៍ខាងក្រោមត្រូវនឹង `examples/file_loader.rs`។

```rust
//! ផ្ទុកវិញ្ញាបនបត្រ និងសោឯកជនមួយចំណង់ពីដីរ៉ិចទ័រដែលដាក់ឈ្មោះតាមម៉ាស៊ីន។
//!
//! អាដាប់ទ័រនេះបង្ហាញការហៅពីរដែលកន្លែងទុកត្រូវអនុវត្ត៖ នៅពេលកាស្សមិនមានទិន្នន័យ វានឹងអាន `<host>.crt` ហើយ
//! `<host>.key` ហើយនៅពេលវិញ្ញាបនបត្រក្នុងកាស្សផុតកំណត់ វានឹងលុបឯកសារទាំងពីរនេះ។ future នៅទីនេះមិនចាំបាច់មាន
//! ពេលវេលាដំណើរការក៏អាចបញ្ចប់បាន ហើយឧទាហរណ៍នេះប្រើវដ្តស្ទង់មតិអប្បបរមាមួយដើម្បីបើកដំណើរការវា។

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// កន្លែងទុកវិញ្ញាបនបត្រក្នុងដីរ៉ិចទ័រដែលប្រើឈ្មោះម៉ាស៊ីនជាគន្លឹះ។
struct FileLoader {
  /// ដីរ៉ិចទ័រឫសដែលផ្ទុកឯកសារ PEM។
  dir: PathBuf,
}

impl FileLoader {
  /// ប្រើ `dir` ជាដីរ៉ិចទ័រឫសសម្រាប់វិញ្ញាបនបត្រ។
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ផ្លូវឯកសារដែលត្រូវនឹងម៉ាស៊ីន `host` និងការពន្លាតឯកសារ។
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
    // ប្រសិនបើឯកសារលែងមាន វានឹងត្រូវបានចាត់ទុកថាការលុបបានបញ្ចប់ហើយ; កំហុសផ្សេងទៀតនឹងត្រូវប្រគល់ឱ្យកាស្សដោះស្រាយ។
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ប្រសិនបើឯកសារលែងមាន វានឹងត្រូវបានចាត់ទុកថាការលុបបានបញ្ចប់ហើយ។
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// បើកដំណើរការ future ដែលត្រៀមរួចជាស្រេចភ្លាមៗរហូតដល់បញ្ចប់។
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
  // នៅពេលម៉ាស៊ីននោះមិនមានក្នុងដីរ៉ិចទ័រ ការផ្ទុកនឹងត្រឡប់ `Ok(None)`។
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ការរាយការណ៍ពេលផុតកំណត់នឹងលុបវិញ្ញាបនបត្រ និងសោឯកជនដែលបានផ្ទុកសម្រាប់ម៉ាស៊ីននោះក្នុងកាស្ស។
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
