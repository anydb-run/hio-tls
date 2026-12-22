[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Англи](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Хятад хэл (хялбар)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Динамик гэрчилгээний кэш болон доод түвшний хадгалалтын хоорондох гэрчилгээ ачаалах гэрээ.

Энэ crate нь кэш хадгалалтаас юуг хүсэж, гэрчилгээний бүртгэл хугацаа дуусахад юуг буцаахыг тодорхойлдог. Зөвхөн стандарт сангаас хамаардаг тул өгөгдлийн сан, Redis, S3 эсвэл ACME адаптерууд TLS багц эсвэл hio runtime-ийг оруулалгүйгээр энэ гэрээг хэрэгжүүлж болно.

## Төрлүүд

- `CertBundle` нь кодлосон гэрчилгээний гинж болон хувийн түлхүүрийг агуулдаг бөгөөд PEM текст эсвэл тус бүр нэг DER гэрчилгээ хэлбэрээр бүтээж болно; `with_scope` нь гэрчилгээний хамрах хостын нэрийг зарлана.
- `CertScope`-ийн `Exact` нь хүсэлтийн яг хостыг, `Wildcard` нь хүсэлтээс гаргасан wildcard домен доторх бүх нэг түвшний дэд доменийг, `Default` нь SNI илгээээгүй клиентийг оролцуулсан дурын хостыг илэрхийлнэ.
- `ExpiredCert` нь хугацаа дууссан гэрчилгээний ачаалсан хост, `not_after` цаг, эцсийн гэрчилгээний DER SHA-256 хураангуйг буцаана. Хадгалалт үүнийг үндэслэн нөхцөлтэй устгах бөгөөд өөр цөмийн шинэчилсэн сүүлийн гэрчилгээг буруу устгахгүй.
- `CertLoader` нь сонголтын дагуу хостын гэрчилгээг ачаалж, хугацаа дууссан гэрчилгээг устгана. Хоёр аргын аль аль нь `Send` хязгаарлалтгүй угаасаа future буцаадаг бөгөөд энэ нь цөм бүрийн нэг хөлөг runtime-тэй нийцнэ.

Хоосон үр дүн нь тодорхой үгүй хариу бөгөөд богино хугацаагаар кэшлэгдэнэ; алдаа нь түр зуурын бүтэлгүйтэл тул илүү эрт дахин оролдох болно.

## Хэрэглээ

Доорх жишээ нь `examples/file_loader.rs`-тэй харгалзана.

```rust
//! Хостын нэрээр нэрлэсэн директороос нэг гэрчилгээ болон хувийн түлхүүр ачаална.
//!
//! Адаптер нь хадгалалтын хэрэгжүүлэх шаардлагатай хоёр дуудлагыг харуулна: кэш таарахгүй үед `<host>.crt` болон
//! `<host>.key`-ийг унших, кэшлэсэн гэрчилгээ хугацаа дууссан үед эдгээр хоёр файлыг устгах. Энд future нь runtime шаардлагагүйгээр
//! дуусгаж болох тул жишээнд хамгийн бага polling cycle ашиглаж ажиллуулна.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Хостын нэрийг түлхүүр болгосон директор гэрчилгээний хадгалалт.
struct FileLoader {
  /// PEM файл хадгалах үндсэн директор.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`-ийг гэрчилгээний үндсэн директор болгон ашиглах.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` хост болон өргөтгөлөөс хамаарах файлын зам.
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
    // Файл аль хэдийн байхгүй бол устгал дууссан гэж үзнэ; бусад алдааг кэшд шилжүүлнэ.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Файл аль хэдийн байхгүй бол устгал дууссан гэж үзнэ.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Шууд бэлэн future-ийг дуусах хүртэл ажиллуулна.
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
  // Директорт тухайн хост байхгүй бол ачаалал `Ok(None)` буцаана.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Хугацаа дууссан гэрчилгээний мэдээлэл нь тухайн хостын кэшлэсэн гэрчилгээ болон хувийн түлхүүрийг устгана.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
