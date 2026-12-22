[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inggris](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Mandarin Sederhana](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Cache sertifikat dinamis single-core hio.

Listener TLS atau endpoint QUIC meminta konfigurasi server ke cache berdasarkan hostname. Hostname dingin hanya memicu satu kali pemuatan, yang diselesaikan melalui `CertLoader` dari [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); permintaan konkuren untuk hostname yang sama berbagi pemuatan ini, sedangkan sertifikat domain wildcard menimpa semua subdomain tingkat pertamanya dengan satu salinan.

Cache tidak memegang primitif lintas-core: status disimpan dalam `Rc`, `RefCell`, dan `Cell`. Hanya konfigurasi bersama yang diperlukan oleh konstruktor rustls yang menggunakan `Arc`.

## Fitur utama

- Pemuatan SNI sesuai permintaan: dimuat melalui kontrak `CertLoader` asinkron dari `hio_cert_trait`. Sertifikat hanya diurai sekali, kunci pribadi dicocokkan dengan sertifikat daun oleh penyedia graviola, dan setiap entri menyimpan konfigurasi server untuk TCP maupun QUIC.
- Proteksi dari lonjakan serentak: untuk nama host yang sama, banyak cache miss secara serentak hanya memicu satu proses pemuatan. Setiap host memiliki satu `Notify` untuk membangunkan semua penunggu; tabel pemuatan yang sedang berjalan memiliki batas maksimum, dan saat slot dilepaskan, semua permintaan yang antre akan dibangunkan; setiap proses pemuatan juga memiliki batas waktu.
- Cache negatif terpisah: entri tanpa sertifikat dan entri yang "sudah kedaluwarsa saat dimuat" disimpan selama satu menit; kesalahan sesaat pemuat menggunakan backoff yang lebih singkat, dan `remove` tidak pernah dipanggil.
- Evasi S3-FIFO default: entri baru masuk ke antrean kecil, entri yang digunakan kembali dipromosikan ke antrean utama, dan pemindaian murni tidak mengotori antrean utama; LRU juga dapat dipilih, dengan `max_cert_cnt` membatasi jumlah entri hostname.
- Ada dua jalur untuk kedaluwarsa: saat entri yang sudah lewat `not_after` diakses, entri tersebut dihapus, pemuat diberitahu, dan pemuatan ulang dilakukan; jika pemuatan ulang masih menghasilkan sertifikat kedaluwarsa, pemberitahuan diberikan kembali dan entri ditulis ke cache negatif. Setiap core memiliki satu coroutine pemindai yang bertanggung jawab menghapus entri yang akan kedaluwarsa dalam satu hari, melaporkan sertifikat yang sudah kedaluwarsa, serta membersihkan entri tidak aktif dan cache negatif.
- Sertifikat domain wildcard mencakup semua subdomain tingkat pertama, sedangkan domain tingkat atas diurai secara terpisah; sertifikat dengan cakupan default merespons hostname apa pun, termasuk klien yang tidak mengirimkan SNI.
- `resolve_tcp` dan `resolve_quic` berbagi entri yang sama, tetapi masing-masing mengembalikan konfigurasi dengan daftar ALPN-nya sendiri; sebelum core lain menerbitkan sertifikat perpanjangan, entri host tersebut, jawaban negatifnya, dan entri default yang dibagikan dapat dibuang menggunakan `invalidate`. Entri default melayani semua host, sehingga host lain yang bergantung padanya juga akan memuat ulang saat resolusi berikutnya.
- Masa berlaku sertifikat daun diurai oleh pembaca DER murni Rust yang mendukung `UTCTime` dan `GeneralizedTime` dari RFC 5280; fingerprint sertifikat daun menggunakan SHA-256 dari graviola.
- Melalui `ExecClock`, baca langsung jam dinding bergranularitas kasar yang di-cache oleh eksekutor `hio` saat ini (jika tidak ada runtime, gunakan jam sistem sebagai fallback), untuk menghindari pemanggilan sistem yang sering pada jalur handshake dan pemindaian.
- Ekspos modul anak `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) dan `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) untuk digunakan kembali oleh modul hilir dalam analisis sertifikat, konfigurasi server kTLS, serta verifikasi kepercayaan klien `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurasi

Kebijakan awal `CertStoreCfg::new`:

- Secara default menggunakan `EvictPolicy::S3Fifo`.
- Entri domain presisi dan wildcard memiliki batas jumlah; masa hidup entri tidak aktif secara default tidak diaktifkan.
- Pemuatan yang sedang berlangsung memiliki batas jumlah, dan setiap pemuatan memiliki batas waktu.
- Jawaban negatif memiliki masa hidup; kegagalan sesaat menggunakan masa hidup yang lebih singkat, dan keduanya masing-masing memiliki batas jumlah.
- Seberapa awal pemindai menghapus entri sebelum kedaluwarsa, serta interval pemindaian latar belakang.
- Daftar ALPN untuk TCP dan QUIC secara default kosong dan perlu diatur secara eksplisit.

## Penggunaan

Contoh berikut sesuai dengan `examples/static_cert.rs`.

```rust
//! Menyediakan sertifikat fixture yang sama untuk TCP dan QUIC melalui cache.
//!
//! Dengan cakupan default, ia merespons hostname bernama maupun klien yang tidak mengirimkan SNI,
//! dan cache membangun konfigurasi server TCP serta QUIC dengan daftar ALPN masing-masing melalui satu kali pemuatan.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]

use std::error::Error;

use hio::rt::Runtime;
use hio_cert::{CertStore, CertStoreCfg, StaticCert, SystemClock};
use hio_cert_trait::{CertBundle, CertScope};

fn main() -> Result<(), Box<dyn Error>> {
  let bundle = CertBundle::der(
    vec![hio_fixture::LOCALHOST_CERT_DER.to_vec().into_boxed_slice()],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  )
  .with_scope(CertScope::Default);
  let store = CertStore::new(
    StaticCert::new(bundle),
    SystemClock,
    CertStoreCfg::new()
      .with_alpn_tcp(vec![b"h2".to_vec(), b"http/1.1".to_vec()])
      .with_alpn_quic(vec![b"h3".to_vec()]),
  );

  Runtime::new()?.block_on(async {
    let tcp = store
      .resolve_tcp(Some("localhost"))
      .await
      .expect("tcp configuration");
    let quic = store.resolve_quic(None).await.expect("quic configuration");
    println!(
      "tcp ALPN {:?}, quic ALPN {:?}",
      tcp.alpn_protocols, quic.alpn_protocols
    );
  });
  Ok(())
}
```
