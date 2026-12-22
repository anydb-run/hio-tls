[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![İngilizce](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Basitleştirilmiş Çince](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Dinamik sertifika önbelleği ile alt katman depolama arasındaki sertifika yükleme sözleşmesi.

Bu crate, önbelleğin depolamadan ne talep ettiğini ve sertifika kayıtları süresi dolduktan sonra neyin geri bildirildiğini tanımlar. Yalnızca standart kütüphaneye bağımlıdır; veritabanı, Redis, S3 veya ACME adaptörleri bu sözleşmeyi TLS yığını veya hio çalışma zamanı gerektirmeden uygulayabilir.

## Türler

- `CertBundle`, kodlanmış sertifika zincirini ve özel anahtarı taşır; PEM metni veya her biri bir DER sertifikası olacak şekilde oluşturulabilir; `with_scope` ise sertifikanın kapsadığı ana makine adını belirtir.
- `CertScope`'un `Exact` değeri istenen tam ana makineyi, `Wildcard` değeri istekten türetilen joker alan adı altındaki tüm tek seviyeli alt alan adlarını, `Default` değeri ise SNI göndermeyen istemciler de dahil herhangi bir ana makineyi ifade eder.
- `ExpiredCert`, süresi dolmuş sertifikanın yüklendiği ana makineyi, `not_after` zaman damgasını ve uç sertifika DER'ının SHA-256 özetini geri bildirir; depolama buna koşullu olarak silme yapabilir ve başka bir çekirdeğin yeni yenilediği sertifikayı yanlışlıkla silmez.
- `CertLoader`, isteğe bağlı ana makineye göre sertifika yükler ve süresi dolmuş sertifikaları siler; her iki yöntem de `Send` kısıtlaması olmayan yerel bir future döndürür, bu da çekirdek başına thread çalışma zamanıyla uyumludur.

Boş sonuç açık bir olumsuz yanıt anlamına gelir ve kısa süreliğine önbelleğe alınır; hatalar anlık başarısızlık olarak kabul edilir ve daha erken yeniden denenebilir.

## Kullanım

Aşağıdaki örnek `examples/file_loader.rs` dosyasına karşılık gelir.

```rust
//! Ana makine adıyla adlandırılmış bir dizinden bir sertifika ve özel anahtar yükler.
//!
//! Adaptör, depolamanın uygulaması gereken iki çağrıyı gösterir: önbellek isabeti olmadığında `<host>.crt` ve
//! `<host>.key` dosyalarını okur; önbellekteki sertifika süresi dolduğunda bu iki dosyayı siler. Buradaki future'lar çalışma zamanı gerektirmeden
//! tamamlanabilir; örnek, bunları en basit sorgulama döngüsüyle çalıştırır.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Ana makine adını anahtar olarak kullanan dizin tabanlı sertifika depolaması.
struct FileLoader {
  /// PEM dosyalarının saklandığı kök dizin.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` parametresi sertifika kök dizini olarak kullanılır.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` ana makinesi ve uzantıya karşılık gelen dosya yolu.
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
    // Dosya artık mevcut değilse silme işlemi tamamlanmış sayılır; diğer hatalar önbelleğe devredilir.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Dosya artık mevcut değilse silme işlemi tamamlanmış sayılır.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Hemen hazır olan bir future'ı tamamlanana kadar çalıştırır.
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
  // Dizinde bu ana makineye ait dosya bulunmadığında yükleme `Ok(None)` döndürür.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Süresi dolmuş sertifika bildirimi, bu ana makine için önbelleğe alınan sertifika ve özel anahtarı siler.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
