[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Bahasa Indonesia](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Kontrak pemuatan sertifikat antara cache sertifikat dinamis dan penyimpanan tingkat bawah.

Crate ini mendefinisikan apa yang diminta cache dari penyimpanan, serta apa yang dilaporkan setelah catatan sertifikat kedaluwarsa. Crate ini hanya bergantung pada pustaka standar; adaptor database, Redis, S3, atau ACME dapat mengimplementasikan kontrak ini tanpa perlu menyertakan tumpukan TLS atau runtime hio.

## Tipe

- `CertBundle` membawa rantai sertifikat dan kunci privat yang telah disandikan, yang dapat dibuat dari teks PEM atau satu sertifikat DER per entri; `with_scope` menyatakan nama host yang dicakup oleh sertifikat.
- `Exact` pada `CertScope` menandakan host yang diminta secara persis, `Wildcard` menandakan semua subdomain satu tingkat di bawah domain wildcard yang disimpulkan dari permintaan, sedangkan `Default` menandakan host apa pun, termasuk klien yang tidak mengirimkan SNI.
- `ExpiredCert` melaporkan host pemuatan sertifikat yang kedaluwarsa, waktu `not_after`, serta ringkasan SHA-256 dari DER sertifikat daun. Penyimpanan dapat menghapusnya secara bersyarat berdasarkan informasi ini tanpa risiko salah menghapus sertifikat baru yang baru saja diperpanjang oleh inti lain.
- `CertLoader` memuat sertifikat sesuai host opsional dan menghapus sertifikat yang kedaluwarsa. Kedua metode mengembalikan future asli tanpa batasan `Send`, sehingga sesuai dengan runtime per inti thread.

Hasil kosong merupakan jawaban penolakan yang eksplisit dan akan di-cache untuk sementara; kesalahan dianggap sebagai kegagalan sesaat dan akan dicoba kembali lebih awal.

## Penggunaan

Contoh berikut sesuai dengan `examples/file_loader.rs`.

```rust
//! Memuat satu sertifikat dan kunci privat dari direktori yang dinamai berdasarkan nama host.
//!
//! Adaptor ini menunjukkan dua pemanggilan yang perlu diimplementasikan oleh penyimpanan: saat cache tidak cocok, baca `<host>.crt` dan
//! `<host>.key`; saat sertifikat dalam cache kedaluwarsa, hapus kedua file tersebut. Future di sini dapat diselesaikan
//! tanpa runtime; contoh ini menjalankannya menggunakan siklus polling minimal.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Penyimpanan sertifikat per host dalam direktori.
struct FileLoader {
  /// Direktori root tempat file PEM disimpan.
  dir: PathBuf,
}

impl FileLoader {
  /// Menggunakan `dir` sebagai direktori root sertifikat.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Jalur file untuk host `host` dan ekstensi yang bersangkutan.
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
    // Jika file sudah tidak ada, dianggap penghapusan telah selesai; kesalahan lain diserahkan kepada cache untuk ditangani.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Jika file sudah tidak ada, dianggap penghapusan telah selesai.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Menjalankan future yang sudah siap segera hingga selesai.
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
  // Jika host tersebut tidak ada di direktori, pemuatan mengembalikan `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Laporan kedaluwarsa akan menghapus sertifikat dan kunci privat yang telah dimuat untuk host tersebut dari cache.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
