[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Cina Ringkas](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Kontrak pemuatan sijil antara cache sijil dinamik dan storan lapisan bawah.

Crate ini mentakrifkan apa yang diminta oleh cache daripada storan, dan apa yang dilaporkan selepas rekod sijil tamat tempoh. Ia hanya bergantung pada pustaka standard; penyesuai pangkalan data, Redis, S3 atau ACME boleh melaksanakan kontrak ini tanpa perlu memperkenalkan timbunan TLS atau masa jalan hio.

## Jenis

- `CertBundle` membawa rantaian sijil yang telah ditukar kod dan kunci peribadi, dan boleh dibina daripada teks PEM atau sijil DER satu per satu; `with_scope` mengisytiharkan nama hos yang diliputi oleh sijil.
- `Exact` dalam `CertScope` menandakan hos yang diminta secara tepat, `Wildcard` menandakan semua subdomain satu peringkat di bawah domain generik yang disimpulkan daripada permintaan, manakala `Default` menandakan sebarang hos, termasuk klien yang tidak menghantar SNI.
- `ExpiredCert` melaporkan hos yang memuatkan sijil yang tamat tempoh, masa `not_after`, dan ringkasan SHA-256 sijil daun dalam bentuk DER. Storan boleh memadamkannya berdasarkan maklumat ini tanpa tersilap memadam sijil baharu yang baru disambung tempohnya oleh teras lain.
- `CertLoader` memuatkan sijil mengikut hos pilihan dan memadam sijil yang tamat tempoh. Kedua-dua kaedah ini mengembalikan future asli tanpa kekangan `Send`, selaras dengan masa jalan setiap teras bebenang.

Keputusan kosong ialah jawapan penafian yang jelas dan akan disimpan dalam cache untuk sementara waktu; ralat pula merupakan kegagalan sementara dan akan dicuba semula lebih awal.

## Penggunaan

Contoh berikut sepadan dengan `examples/file_loader.rs`.

```rust
//! Muat satu sijil dan kunci peribadi daripada direktori yang dinamakan mengikut nama hos.
//!
//! Penyesuai ini menunjukkan dua panggilan yang perlu dilaksanakan oleh storan: apabila cache gagal, baca `<host>.crt` dan
//! `<host>.key`; apabila sijil dalam cache tamat tempoh, padam kedua-dua fail ini. Future di sini tidak memerlukan masa jalan untuk
//! diselesaikan; contoh ini menggunakan gelung soal siasat minimum untuk menjalankannya.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Storan sijil dalam direktori yang menggunakan nama hos sebagai kunci.
struct FileLoader {
  /// Direktori akar yang menyimpan fail PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Gunakan `dir` sebagai direktori akar sijil.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Laluan fail yang sepadan dengan hos `host` dan sambungan fail.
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
    // Jika fail sudah tidak wujud, ia dianggap telah selesai dipadam; ralat lain diserahkan kepada cache untuk diuruskan.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Jika fail sudah tidak wujud, ia dianggap telah selesai dipadam.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Jalankan future yang sedia serta-merta sehingga selesai.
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
  // Apabila hos tersebut tiada dalam direktori, pemuatan mengembalikan `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Laporan tamat tempoh akan memadam sijil dan kunci peribadi yang dimuatkan untuk hos tersebut dalam cache.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
