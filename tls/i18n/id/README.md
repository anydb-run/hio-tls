# hio_tls

Lapisan TLS hio. Secara langsung menggerakkan mesin status tanpa buffer dari [rustls](https://docs.rs/rustls), berjalan di atas aliran `AsyncReadRentVec + AsyncWriteRentVec` apa pun, tidak lagi mempertahankan buffer kirim-terima 16 KB untuk setiap koneksi.

Setelah ciphertext dibaca ke dalam blok pool buffer, langsung diserahkan ke rustls di tempat untuk diproses; plaintext hasil dekripsi ditulis langsung ke buffer pemanggil; begitu blok terpakai habis, segera dikembalikan ke pool. Koneksi keep-alive idle tidak memakai blok buffer apa pun, state machine user-space sekitar 1.2 KB.

Fitur ini tidak diaktifkan secara default. Setelah `ktls` diaktifkan di Linux, begitu jabat tangan selesai, kunci kirim-terima diserahkan ke kernel: perlindungan record dipindahkan ke soket, memori TLS ruang pengguna turun ke 0, dan pengirim tanpa salin seperti `send_file` dapat langsung bekerja pada koneksi yang sudah terenkripsi. `ktls_compiled()` melaporkan pada saat kompilasi apakah build saat ini mendukung kemampuan ini, tanpa mendeteksi kernel.

## Evaluasi performa

${ ./bench.md }

## Fitur Inti

- State machine tanpa buffer: koneksi hanya mempertahankan state dan tabel kunci rustls, tidak ada dual buffer record yang dapat berkembang.
- Nol okupansi saat idle: jendela ciphertext (`rx_buf`) dan plaintext sementara (`PlainBuf`) adalah dua blok independen yang dialokasikan sesuai kebutuhan, masing-masing langsung dikembalikan ke `BufPool` saat kosong atau idle, `live_block_cnt` kembali ke 0; jendela ciphertext tumbuh dari 4 KB sesuai kebutuhan.
- Baca/tulis streaming tingkat rekaman: satu kali baca memproses satu rekaman, penulisan buffer besar otomatis dipecah menjadi beberapa rekaman dan dikirim sebagai batch hingga 64 KB dalam satu panggilan, ciphertext hasil penggabungan ditulis sebagai satu blok pool melalui satu `write_all`, sisa plaintext dari buffer kecil ditahan hingga pembacaan berikutnya; ketika jendela penahan juga penuh, rekaman yang sudah di-dekripsi di dalam rustls pun ditahan untuk pembacaan berikutnya, tidak beralih ke menunggu transmisi.
- Half-close yang bersih: `shutdown` pada jalur user-space terlebih dahulu mengirim `close_notify` lalu menutup arah tulis bawah; setelah peer menutup, baca mengembalikan 0, pemotongan melaporkan `UnexpectedEof`.
- Offloading ke kernel: di bawah fitur `ktls`, `AsKtlsFd` milik transmisi melaporkan `ktls_supported()` dan deskriptor mentah; setelah jabat tangan selesai dan tidak ada data sisa, kunci diserahkan ke `install_ktls` driver untuk menginstal kTLS. Jika transmisi atau kernel tidak mendukung, proses tetap berjalan di ruang pengguna secara mulus. Crate ini tidak bergantung langsung pada `hio_linux_sys`.
- Transparansi dan kopling nol: `TlsStream` meneruskan `AsDriverSock`, sehingga `hio_fs::send_file` dapat langsung menulis ke aliran TLS; crate ini tidak terkopling langsung dengan fitur pemantauan batch saat idle, pemanggil dapat mengambil `TcpStream` dan `TlsState` tingkat bawah melalui `into_parts` / `from_parts` saat idle, lalu menyerahkannya ke `hio_tcp::idle::IdleTcpSet` untuk dikelola.
- Negosiasi ALPN: `alpn_protocol` mengembalikan protokol aplikasi yang dipilih saat jabat tangan; penyimpanan padat 16 byte menyimpan protokol umum dan protokol kustom yang tidak melebihi 14 byte secara inline, protokol yang lebih panjang otomatis beralih ke penyimpanan kotak ramping. `TlsStream`, `TlsSplit`, dan `TlsState` tetap utuh setelah offloading ke kernel.
- Keaslian kesalahan: `TlsError::Io` secara langsung membawa `hio_trait::IoError`, jenis kesalahan dan kode asli tingkat bawah tidak hilang saat dipetakan ke `io::Error`, konversi tidak mengalokasikan memori.
- Perpindahan full-duplex: `into_split_with` membagi koneksi menjadi `TlsReadHalf` dan `TlsWriteHalf` berdasarkan closure yang disediakan pemanggil; keduanya di-deref ke `TlsSplit<R, W>`, berbagi status TLS yang sama, satu gerbang per inti untuk setiap arah, baca dan tulis dapat berjalan bersamaan. `TlsSplit` menyediakan `is_ktls_offloaded`, `user_tls_size`, dan `alpn_protocol`.

## Semantik Setelah Offload Kernel

Setelah proteksi record diserahkan ke kernel, user-space tidak lagi mengurai record TLS apa pun, sehingga muncul tiga perbedaan:

- Jalur Linux kTLS mengenali dan mengonsumsi alarm TLS `close_notify` 2 byte, mengubah `EIO` akibat penutupan normal pihak lawan menjadi EOF `Ok(0)` secara bersih, sementara `EIO` nyata lainnya tetap dipertahankan; record kontrol lain yang tidak ditangani (seperti `NewSessionTicket` pada TLS 1.3) tetap diekspos melalui `EIO`. Jika server yang sudah di-offload dibaca pihak lawan dengan `recv`/`read` biasa, set `send_tls13_tickets = 0`.
- Kernel tidak dapat mengirim `close_notify` secara aktif, `shutdown` setelah offload hanya melakukan half-close TCP.
- Cache `KeyUpdate` dan tiket sesi dilepaskan bersama mesin status ruang pengguna. Kernel melakukan dekripsi record, `KeyUpdate` dan `NewSessionTicket` tidak kembali ke ruang pengguna, dan kTLS tidak menyediakan antarmuka untuk menginstal kunci baru, sehingga koneksi yang sudah di-offload tidak mengikuti `KeyUpdate` maupun melacak batas kerahasiaan suite kriptografi; koneksi jangka panjang harus membangun ulang sendiri sebelum mencapai batas, atau tetap menggunakan TLS ruang pengguna.

## Tata letak file

- `src/stream/`: berisi `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract`, dan `KtlsState`. Dikode berdasarkan tanggung jawab menjadi `connector.rs` (titik masuk klien dan server), `state.rs` (mesin status dan jendela record), `record/` (enkripsi-dekripsi record: `mod.rs` penyaluran, `decrypt.rs` dekripsi, `encrypt.rs` enkripsi), `drive.rs` (driver transmisi), `rw.rs` (transmisi baca-tulis), `handshake.rs` (jabat tangan, penyegaran, dan penutupan), `split.rs` (`TlsSplit` serta separuh baca-tulis), `sni.rs` (penginderaan ClientHello SNI inkremental dan parser irisan), `ktls.rs` (offloading ke kernel), `idle.rs` (titik masuk `TlsState` serta pemasangan-pembongkaran).
- `src/ktls.rs`: konversi murni Rust dari kunci lalu lintas ke `KtlsKey`; deteksi offloading dan pemasangan soket termasuk dalam kontrak transmisi `AsKtlsFd`, crate ini tidak menamai paket platform.
- `src/error.rs`: `TlsError` dan pemetaannya ke `io::Error`; varian `Io` menyimpan `hio_trait::IoError` apa adanya.
- `examples/tls_echo.rs`: demonstrasi lengkap jabat tangan, echo, dan penutupan; `examples/sni_resolver.rs`: demonstrasi jabat tangan yang konfigurasinya disediakan oleh callback resolusi SNI.

## Penggunaan dan antarmuka

Klien menggunakan `TlsConnector::connect`, server menggunakan `TlsAcceptor::accept`. Keduanya menerima aliran apa pun yang mengimplementasikan `TlsIo` dan dapat diklon; `Rc<BufPool>` yang diteruskan saat konstruksi menyediakan jendela untuk setiap aliran, berbagi mekanisme pemulihan 1 Hz yang sama dengan buffer inti.

`TlsIo` dalam build biasa setara dengan `AsyncReadRentVec + AsyncWriteRentVec`; di Linux dengan `ktls` yang diaktifkan, juga mensyaratkan `AsKtlsFd`. `TlsStream::get_ref` meminjam transmisi tingkat bawah.

Saat sertifikat berubah mengikuti SNI, gunakan `TlsAcceptor::accept_with_resolver`. Fungsi ini membaca ClientHello pertama ke dalam blok yang dipool, menunggu callback resolusi dengan nama host yang diberikan klien, lalu menyerahkan blok yang sama ke proses handshake, sehingga ciphertext tidak dibaca ulang. Jika callback mengembalikan `None`, koneksi ditutup dengan `TlsError::NoCertificate`.

Contoh berikut sesuai dengan `examples/sni_resolver.rs`:

```rust
//! Mengurai konfigurasi server dari SNI pada koneksi TLS simulasi.
//!
//! Sertifikat dibuat di dalam proses. Callback resolusi dapat melihat nama host yang diberikan klien, dan setelah server membaca satu payload,
//! koneksi ditutup. Seluruh proses berjalan di atas backend memori deterministik.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// Nama server yang dibawa oleh sertifikat self-signed.
const SERVER_NAME: &str = "tenant.example.com";

/// Byte yang dikirim oleh klien.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurasi klien dan server yang menggunakan sertifikat self-signed yang sama.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let client_pool = Rc::clone(&pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = TlsAcceptor::accept_with_resolver(&pool, stream, async |sni| {
        assert_eq!(sni, Some(SERVER_NAME), "the client presented a host name");
        Some(server_cfg.clone())
      })
      .await?;
      let (res, _payload) = tls.read_exact(vec![0u8; PAYLOAD.len()]).await;
      res?;
      println!("resolved {SERVER_NAME} from SNI");
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(())
    });

    let stream = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
      .connect(addr)
      .await?;
    let mut tls = TlsConnector::new(client_cfg, client_pool)
      .connect(SERVER_NAME, stream)
      .await?;
    let (res, _sent) = tls.write_all(PAYLOAD.to_vec()).await;
    res?;
    tls.shutdown().await?;
    server.await??;
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

`parse_client_hello_sni` mengekspos parser slice yang sama untuk digunakan kembali oleh aliran `CRYPTO` pada QUIC: fungsi ini menerima body handshake ClientHello (tanpa satu byte tipe dan tiga byte panjang) serta membaca nama DNS pertama.

Strategi caching menjadi tanggung jawab pemanggil. [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) menyediakan cache sertifikat single-core di atas hook ini.

Untuk mengaktifkan offload kernel, pertama aktifkan ekstraksi kunci, lalu aktifkan fitur `ktls` dalam build Linux:

```rust
use std::sync::Arc;

use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
  rustls_graviola_quic::default_provider(),
))
.with_safe_default_protocol_versions()
.expect("safe protocol versions")
.with_root_certificates(root_store)
.with_no_client_auth();
cfg.enable_secret_extraction();
```

## Status Unloading Kernel

`TlsStream::ktls_state()` menunjukkan sejauh mana koneksi ini telah berjalan. `is_ktls_offloaded()` setara dengan `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: masih menggunakan TLS user-space—build tidak menyertakan `ktls`, transport tidak dapat memperoleh descriptor mentah, kernel tidak memiliki modul `tls`, atau state machine user-space masih menahan record yang belum dikosongkan;
- `CipherUnsupported`: kumpulan cipher yang dinegosiasikan tidak memiliki format record di kernel. Meskipun kernel dapat melakukan unloading untuk kumpulan cipher lain, koneksi tetap berada di user-space;
- `Offloaded`: kernel telah mengambil alih perlindungan record, dan state machine user-space telah dilepaskan;
- `Failed`: penyerahan kunci telah mengambil state machine user-space tetapi instalasi gagal, sehingga koneksi sejak saat itu dilaporkan sebagai `ConnectionAborted`.

`hio_trait::Cap::ktls` menggambarkan "ketersediaan pada saat kompilasi dan deteksi", sedangkan `KtlsState` menggambarkan "langkah aktual yang telah dicapai aliran ini". Keduanya jangan dicampuradukkan. `USER_TLS_SIZE` adalah batas atas ukuran byte untuk state machine koneksi user-space. `user_tls_size` mengembalikan ukuran yang sedang digunakan oleh aliran tersebut; setelah unloading, nilainya menjadi 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret`, dan `ktls_key_of_raw` mengekspos konversi dari versi rustls, kumpulan cipher, dan kunci lalu lintas ke representasi kTLS; fungsi-fungsi ini hanya digunakan saat membangun parameter instalasi di sisi driver.

Setelah mengatur `alpn_protocols` dalam konfigurasi rustls, hasil negosiasi dapat dipertanyakan setelah handshake selesai:

```rust
let proto = tls.alpn_protocol();
```

## Pemisahan Baca-Tulis

Setelah handshake selesai, `TlsStream` dapat dipecah menjadi dua belahan agar baca dan tulis masing-masing maju:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` hanya menerima satu `FnOnce(S) -> (R, W)`, sehingga lapisan TLS tidak bergantung pada tipe socket spesifik, closure apa pun yang dapat memecah transport dapat digunakan.

Kedua belahan berbagi state TLS dan mutex single-core untuk dua arah: membaca ciphertext hanya mengunci mutex baca, mengirim record hanya mengunci mutex tulis, saat satu ujung menunggu jaringan, ujung lain tetap dapat mengirim. Setiap belahan menyediakan `is_ktls_offloaded`, `user_tls_size`, dan `alpn_protocol`. ALPN setelah pemisahan dijawab oleh cache satu byte; protokol di luar `h2` dan `http/1.1` hanya dilaporkan oleh `TlsStream` sebelum pemisahan.

Berikut contoh lengkap yang dapat dijalankan sesuai `examples/tls_echo.rs`:

```rust
//! Mengecho kembali satu payload melalui listener TLS dan klien TLS.
//!
//! Program ini berjalan di atas backend memori deterministik: sertifikat dibuat di dalam proses, dan handshake di kedua sisi dijalankan oleh executor
//! single-core yang dipolling secara bergiliran, sehingga panjang payload yang dicetak akan sama di semua platform.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// Nama server yang dibawa oleh sertifikat self-signed.
const SERVER_NAME: &str = "localhost";

/// Jumlah byte yang dikirim klien dan diharapkan diterima kembali.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurasi klien dan server yang menggunakan sertifikat self-signed yang sama.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let acceptor = TlsAcceptor::new(server_cfg, pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // Server menerima satu koneksi, membaca satu payload, dan mengecho kembali payload tersebut apa adanya.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klien menutup koneksi lebih dulu; sebelum itu, data yang di-echo masih dapat dibaca.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(PAYLOAD_LEN)
    });

    let bound = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true));
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // Notifikasi penutupan dari klien mengakhiri pembacaan di sisi server. Sebelum transport ditutup, server
    // mengirimkan notifikasi penutupannya sendiri.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detail Penilaian Kinerja

${ ./bench/detail.md }
