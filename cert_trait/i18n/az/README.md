[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![İngiliscə](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Sadələşdirilmiş çincə](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Dinamik sertifikat keşinin alt səviyyəli yaddaşla sertifikat yükləmə müqaviləsi.

Bu crate keşin yaddaşdan nə tələb etdiyini və sertifikat qeydlərinin müddəti bitdikdən sonra nəyi geri qaytardığını müəyyən edir. O, yalnız standart kitabxanadan asılıdır; verilənlər bazası, Redis, S3 və ya ACME adapterləri bu müqaviləni TLS yığını və ya hio çalışma zamanı olmadan həyata keçirə bilərlər.

## Növlər

- `CertBundle` kodlaşdırılmış sertifikat zənciri və özəl açarı daşıyır; onu PEM mətni və ya hər biri bir DER sertifikatı olan elementlərdən qurmaq olar; `with_scope` sertifikatın əhatə etdiyi ana adını bildirir.
- `CertScope`-un `Exact` variantı soruşulan dəqiq ana adını, `Wildcard` variantı sorğudan çıxarılan ümumi domen altındakı bütün bir səviyyəli alt domenləri, `Default` variantı isə SNI göndərməyən müştərilər də daxil olmaqla istənilən ana adını ifadə edir.
- `ExpiredCert` müddəti bitmiş sertifikatın yükləndiyi ana adını, `not_after` anını və yarpaq sertifikatının DER formatındakı SHA-256 xülasəsini geri qaytarır; yaddaş bu məlumatlara əsasən silmə apara bilər və eyni nüvədə yenicə uzadılmış başqa bir sertifikatı səhvən silməz.
- `CertLoader` seçilmiş ana adına görə sertifikatları yükləyir və müddəti bitmiş sertifikatları silir; hər iki metod `Send` məhdudiyyəti olmayan nativ future qaytarır və bu, nüvə başına çalışma zamanı ilə uyğundur.

Boş nəticə qəti inkar deməkdir və qısa müddətə keşlənir; xəta isə anlıq uğursuzluq sayılır və daha tez təkrar cəhd edilir.

## İstifadə

Aşağıdakı nümunə `examples/file_loader.rs` faylına uyğundur.

```rust
//! Ana adına görə adlandırılmış kataloqdan bir sertifikat və özəl açar yükləyin.
//!
//! Adapter yaddaşın həyata keçirməli olduğu iki çağırışı nümayiş etdirir: keşdə məlumat olmadıqda `<host>.crt` və
//! `<host>.key` fayllarını oxuyur; keşlənmiş sertifikatın müddəti bitdikdə isə bu iki faylı silir. Buradakı future-lər çalışma zamanı olmadan
//! tamamlana bilər; nümunədə onları işə salmaq üçün minimal sorğu dövrü istifadə olunur.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Ana adlarını açar kimi istifadə edən kataloq sertifikat yaddaşı.
struct FileLoader {
  /// PEM fayllarının saxlandığı kök kataloq.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` sertifikatların kök kataloqu kimi istifadə olunur.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` ana adı və genişlənməyə uyğun fayl yolu.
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
    // Fayl artıq mövcud deyilsə, silmənin tamamlandığı qəbul edilir; digər xətalara keş cavabdehdir.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Fayl artıq mövcud deyilsə, silmənin tamamlandığı qəbul edilir.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Dərhal hazır olan future-i tamamlanana qədər işlədir.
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
  // Kataloqda həmin ana adı olmadıqda, yükləmə `Ok(None)` qaytarır.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Müddətin bitməsi barədə bildiriş keşdə həmin ana adına görə yüklənmiş sertifikatı və özəl açarı silir.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
