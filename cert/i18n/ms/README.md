[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inggeris](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Cina Ringkas](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Pemcache sijil dinamik satu teras untuk hio.

Penyadap TLS atau titik akhir QUIC meminta konfigurasi pelayan daripada pemcache mengikut nama hos. Nama hos sejuk hanya mencetuskan satu pemuatan, yang diselesaikan melalui `CertLoader` dalam [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); permintaan serentak untuk nama hos yang sama berkongsi pemuatan ini, manakala sijil domain generik menggunakan satu salinan untuk meliputi semua subdomain satu peringkatnya.

Pemcache tidak memegang primitif rentas teras: keadaan disimpan dalam `Rc`, `RefCell` dan `Cell`. Hanya konfigurasi kongsi yang diperlukan oleh pembina rustls menggunakan `Arc`.

## Ciri-ciri teras

- Pemuatan SNI mengikut permintaan: dimuatkan melalui kontrak asinkron `CertLoader` daripada `hio_cert_trait`. Sijil hanya dihurai sekali, kunci peribadi dipadankan dengan sijil daun oleh penyedia graviola, dan setiap entri menyimpan kedua-dua konfigurasi pelayan TCP dan QUIC.
- Perlindungan kejatuhan serentak: Kegagalan hit serentak untuk nama hos yang sama hanya melaksanakan satu pemuatan. Setiap hos mempunyai satu `Notify` untuk membangunkan semua yang menunggu; jadual pemuatan dalam proses mempunyai had, dan apabila slot dilepaskan, semua permintaan beratur akan dibangunkan; setiap pemuatan mempunyai had masa tamat.
- Pemcache negatif yang berasingan: sijil yang tiada dan sijil yang "sudah luput sebaik sahaja dimuatkan" disimpan selama satu minit; ralat serta-masa daripada pemuat menggunakan tempoh berundur yang lebih pendek, dan `remove` tidak pernah dipanggil.
- Pengusiran S3-FIFO secara lalai: entri baharu masuk ke dalam barisan kecil, entri yang digunakan semula dinaikkan ke barisan utama; imbasan semata-mata tidak mencemarkan barisan utama. LRU juga boleh dipilih, dengan `max_cert_cnt` mengehadkan bilangan entri hos.
- Terdapat dua laluan untuk luput: apabila entri yang telah melepasi `not_after` ditemui, ia dialih keluar, pemuat dimaklumkan dan dimuatkan semula; jika pemuatan semula masih menghasilkan sijil yang luput, ia dimaklumkan sekali lagi dan ditulis ke dalam pemcache negatif. Satu goroutine imbasan bagi setiap teras bertanggungjawab membuang entri yang akan luput dalam tempoh sehari, memaklumkan sijil yang telah luput, serta membersihkan entri terbiar dan pemcache negatif.
- Sijil domain generik meliputi semua subdomain satu peringkat, manakala domain peringkat atasan dihurai secara berasingan; sijil skop lalai menjawab sebarang hos, termasuk klien yang tidak menghantar SNI.
- `resolve_tcp` dan `resolve_quic` berkongsi entri yang sama, tetapi mengembalikan konfigurasi senarai ALPN masing-masing; sebelum teras lain mengeluarkan sijil yang diperbaharui, `invalidate` boleh digunakan untuk membuang hos tersebut, jawapan negatifnya, serta entri lalai yang dikongsi. Entri lalai berkhidmat untuk semua hos, jadi hos lain yang bergantung padanya juga akan memuat semula semasa resolusi seterusnya.
- Tempoh sah sijil daun dihurai oleh pembaca DER Rust tulen yang menyokong `UTCTime` dan `GeneralizedTime` dalam RFC 5280; cap jari sijil daun menggunakan SHA-256 daripada graviola.
- Melalui `ExecClock`, baca secara langsung jam dinding kasar yang dikumpulkan dalam cache oleh pelaksana `hio` semasa (jika tiada runtime, gunakan jam sistem sebagai sandaran), bagi mengelakkan panggilan sistem yang kerap pada laluan jabat tangan dan imbasan.
- Terbitkan submodul `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`）dan `client`（`ClientVerifyMode`、`client_config_builder`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`），untuk kegunaan semula hiliran bagi penghuraian sijil, konfigurasi pelayan kTLS, serta pengesahan kepercayaan klien `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurasi

Dasar awal bagi `CertStoreCfg::new`:

- Secara lalai menggunakan `EvictPolicy::S3Fifo`.
- Entri domain tepat dan generik mempunyai had bilangan; hayat terbiar tidak diaktifkan secara lalai.
- Pemuatan dalam proses mempunyai had bilangan, dan setiap pemuatan mempunyai masa tamat.
- Jawapan negatif mempunyai hayat; kegagalan serta-masa menggunakan hayat yang lebih pendek, dan kedua-duanya mempunyai had bilangan masing-masing.
- Berapa lama sebelum luput entri dibuang oleh imbasan, serta selang imbasan latar belakang.
- Senarai ALPN untuk TCP dan QUIC adalah kosong secara lalai dan perlu ditetapkan secara eksplisit.

## Penggunaan

Contoh berikut sepadan dengan `examples/static_cert.rs`.

```rust
//! Menyediakan sijil pengapit yang sama untuk TCP dan QUIC melalui pemcache.
//!
//! Skop lalai menjawab hos bernama dan juga klien yang tidak menghantar SNI,
//! Pemcache membina konfigurasi pelayan TCP dan QUIC yang masing-masing mempunyai senarai ALPN melalui satu pemuatan.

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
