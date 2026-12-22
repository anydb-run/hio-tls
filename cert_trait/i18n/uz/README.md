[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Oddiy xitoy tili](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Dinamik sertifikat keshi va pastki qatlam saqlash tizimi orasidagi sertifikat yuklash shartnomasi.

Ushbu crate kesh saqlash tizimidan nimani so'rasligini va sertifikat yozuvi muddati tugagach nimani qaytarishini aniqlaydi. U faqat standart kutubxonaga tayanadi; ma'lumotlar bazasi, Redis, S3 yoki ACME adaptarlari ushbu shartnomani amalga oshirish uchun TLS stekini yoki hio ishga tushirish muhitini jalb qilishlari shart emas.

## Turlar

- `CertBundle` kodlangan sertifikatlar zanjiri va maxfiy kalitni o'z ichiga oladi; uni PEM matni yoki har bir sertifikat uchun alohida DER orqali tuzish mumkin; `with_scope` sertifikat qamrab oladigan xost nomini e'lon qiladi.
- `CertScope` turining `Exact` qiymati so'rovda aniq belgilangan xostni, `Wildcard` qiymati so'rordan kelib chiqqan vildkardli domen ostidagi barcha bir darajali pastki domenlarni, `Default` qiymati esa SNI yubormagan klientlarni ham qo'shib, istalgan xostni ifodalaydi.
- `ExpiredCert` muddati tugagan sertifikat yuklangan xostni, `not_after` vaqtini va barg sertifikat DER'ining SHA-256 xesh-qiyamatini qaytaradi; saqlash tizimi shu asosda uni shartli o'chirishi mumkin va boshqa yadroda endigina yangilangan yangi sertifikati ni adashtirib o'chirmaydi.
- `CertLoader` ixtiyoriy xostga qarab sertifikatlarini yuklaydi va muddati tugaganlarni o'chiradi; ikkala usul ham `Send` cheklovisiz asl future qaytaradi, bu har bir yadro uchun parmetrlangan ishga tushirish muhitiga mos keladi.

Bo'sh natija aniq rad javobini ifodalaydi va qisqa muddatga keshlanadi; xato esa vaqtinchalik muvaffaqiyatsizlik hisoblanadi va erta qayta urinishga sabab bo'ladi.

## Ishlatish

Quyidagi misol `examples/file_loader.rs` fayliga mos keladi.

```rust
//! Xost nomi bilan atalgan katalogdan bir sertifikat va maxfiy kalitni yuklash.
//!
//! Adaptar saqlash tizimi amalga oshirishi kerak bo'lgan ikkita chaqiruvni ko'rsatadi: keshda topilmaganda `<host>.crt` va
//! `<host>.key` fayllarini o'qish; keshlangan sertifikat muddati tugaganda esa ushbu ikki faylni o'chirish. Bu yerda future ishga tushirish muhitisiz ham
//! yakunlanishi mumkin; misolda ular minimal so'rash sikli orqali ishga tushiriladi.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Xost nomini kalit sifatida ishlatadigan katalog asosidagi sertifikatlar saqlash joyi.
struct FileLoader {
  /// PEM fayllari saqlanadigan ildiz katalog.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` ni sertifikatlar ildiz katalogi sifatida ishlatish.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` xosti va kengaytmaga mos fayl yo'li.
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
    // Fayl mavjud bo'lmasa, o'chirish amalga oshirilgan deb hisoblanadi; boshqa xatolar keshga topshiriladi.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Fayl mavjud bo'lmasa, o'chirish amalga oshirilgan deb hisoblanadi.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Darhol tayyorgar bo'lgan future'ni yakunlanungacha ishga tushirish.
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
  // Katalogda shu xost mavjud bo'lmasa, yuklash `Ok(None)` qaytaradi.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Muddati tugagani haqidagi xabar ushbu xost uchun keshlangan sertifikat va maxfiy kalitni o'chiradi.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
