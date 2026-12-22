# hio_tls

Lapisan TLS hio. Ia memacu secara langsung mesin keadaan tanpa penimbas [rustls](https://docs.rs/rustls), berjalan di atas sebarang aliran `AsyncReadRentVec + AsyncWriteRentVec`, dan tidak lagi mengekalkan penimbas penghantaran-penerimaan 16 KB secara kekal bagi setiap sambungan.

Mesej terenkripsi dibaca ke dalam blok kolam penimban kemudian dihantar ke rustls untuk diproses di tempat; teks biasa yang dinyahenkripsi ditulis terus ke penimban pemanggil; blok yang kehabisan kapasiti terus dikembalikan ke kolam. Sambungan kekangan langsung yang menganggung tidak menggunakan sebarang blok penimban, mesin keadaan ruang pengguna kira-kira 1.2 KB.

Ciri ini tidak diaktifkan secara lalai. Di Linux, selepas `ktls` diaktifkan, kunci penghantaran-penerimaan diserahkan ke teras sebaik sahaja genggaman selesai: perlindungan rekod dipindahkan ke soket, memori TLS ruang pengguna turun kepada 0, pengirim sifar salinan seperti `send_file` boleh bertindak terus pada sambungan yang telah disulitkan. `ktls_compiled()` melaporkan pada waktu pengkomilan sama ada pembinaan semasa mempunyai keupayaan ini, tanpa mengesan teras.

## Penilaian Prestasi

${ ./bench.md }

## Ciri-ciri teras

- Mesin keadaan tanpa penimban: sambungan hanya mengekalkan keadaan dan jadual kunci rustls, tiada penimban dwi-aras rekod yang boleh dikembangkan.
- Penggunaan sifar apabila menganggung: tetingkap terenkripsi (`rx_buf`) dan teks biasa sementara (`PlainBuf`) ialah dua blok permohonan berdasarkan permintaan yang berbeza, masing-masing dikembalikan terus ke `BufPool` apabila kosong atau menganggung, `live_block_cnt` kembali ke 0; tetingkap terenkripsi berkembang dari 4 KB berdasarkan permintaan.
- Bacaan dan penulisan penstriman peringkat rekod: setiap kali bacaan memproses satu rekod; penulisan dengan penimbal besar secara automatik membahagikannya kepada beberapa rekod dan menghantarnya secara berkelompok dalam satu panggilan dengan had maksimum 64 KB. Teks sifer yang digabungkan ditulis sebagai satu blok kumpulan melalui satu panggilan `write_all`, manakala baki teks biasa daripada penimbal kecil disimpan sementara untuk bacaan seterusnya; apabila tetingkap simpanan sementara juga penuh, rekod yang telah dinyahsulit dalam rustls turut ditangguhkan ke bacaan seterusnya dan tidak akan menunggu penghantaran.
- Tutup separa yang kemas: `shutdown` laluan ruang pengguna menghantar `close_notify` terlebih dahulu sebelum menutup arah tulis lapisan asas; selepas pihak lawan menutup, bacaan mengembalikan 0, pemotongan pula melaporkan `UnexpectedEof`.
- Pelepasan teras: bawah ciri `ktls`, penghantar `AsKtlsFd` melaporkan `ktls_supported()` dan penerang kasar; apabila genggaman selesai dan tiada data baki, kunci diserahkan kepada `install_ktls` pendorong, dan pendorong memasang kTLS. Jika penghantar atau teras tidak menyokong, ia kekal mulus di ruang pengguna. Crate ini tidak bergantung terus kepada `hio_linux_sys`.
- Luluran dan sifar gandingan: `TlsStream` meneruskan `AsDriverSock`, `hio_fs::send_file` boleh menulis terus ke atas aliran TLS; crate ini tidak digandingkan terus dengan ciri pemantauan uruhan rehat, pemanggil boleh mengambil balik `TcpStream` dan `TlsState` tapak melalui `into_parts` / `from_parts` apabila rehat dan menyerahkannya kepada `hio_tcp::idle::IdleTcpSet` untuk diuruskan.
- Rundingan ALPN: `alpn_protocol` mengembalikan protokol aplikasi yang dipilih semasa genggaman; penyimpanan ringkas 16 bait memendam protokol biasa dan suai yang tidak melebihi 14 bait, protokol terlalu panjang secara automatik kembali kepada penyimpanan kotak ramping, `TlsStream`, `TlsSplit` dan `TlsState` kekal lengkap selepas pelepasan teras.
- Ketepatan ralat: `TlsError::Io` membawa terus `hio_trait::IoError`, jenis ralat tapak dan kod asal tidak hilang semasa pemetaan ke `io::Error`, pengubahsuaian tidak mengagihkan memori.
- Pemisahan dwihala penuh: `into_split_with` memisahkan sambungan kepada `TlsReadHalf` dan `TlsWriteHalf` mengikut penutupan yang disediakan oleh pemanggil; kedua-duanya merujuk ke `TlsSplit<R, W>`, berkongsi keadaan TLS yang sama, satu gerbang teras tunggal bagi setiap arah, baca dan tulis boleh bergerak serentak. `TlsSplit` menyediakan `is_ktls_offloaded`, `user_tls_size` dan `alpn_protocol`.

## Semantik selepas pelepasan ke teras

Selepas perlindungan rekod diserahkan ke teras, ruang pengguna tidak lagi menganalisa sebarang rekod TLS, menghasilkan tiga perbezaan:

- Laluan Linux kTLS mengiktiraf dan menggunakan penggera TLS `close_notify` 2 bait, mengumpul `EIO` daripada penutupan pihak lawan secara normal menjadi EOF `Ok(0)` dengan kemas dan mengekalkan `EIO` sebenar yang lain; rekod kawalan lain yang tidak diproses (seperti `NewSessionTicket` TLS 1.3) masih didedahkan melalui `EIO`, perkhidmatan selepas pelepasan jika pihak lawan membaca menggunakan `recv`/`read` biasa, patut menetapkan `send_tls13_tickets = 0`.
- Teras tidak boleh menghantar `close_notify` secara proaktif, `shutdown` selepas pelepasan hanya melakukan tutup separa TCP.
- Proses `KeyUpdate` dan keizinan tiket sesi dibebaskan bersama mesin keadaan ruang pengguna. Teras menyahsulitkan rekod, `KeyUpdate` dan `NewSessionTicket` tidak kembali ke ruang pengguna, dan kTLS juga tiada antara muka untuk memasang kunci baharu, oleh itu sambungan selepas pelepasan tidak mengikut `KeyUpdate`, dan tidak menjejak had kerahsiaan suite kriptografi; sambungan jangka panjang perlu membina semula sendiri sebelum mencapai had, atau kekal di TLS ruang pengguna.

## Susunan Fail

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` dan `KtlsState`. Dipotong mengikut tanggungjawab kepada `connector.rs` (laluan masuk klien dan perkhidmat), `state.rs` (mesin keadaan dan tetingkap rekod), `record/` (penyulitan-nyahepulan rekod: `mod.rs` penghantaran, `decrypt.rs` nyahsulit, `encrypt.rs` sulitkan), `drive.rs` (penghantaran pendorong), `rw.rs` (baca-tulis penghantaran), `handshake.rs` (genggaman, pembaharuan dan penutupan), `split.rs` (`TlsSplit` dan separuh baca-tulis), `sni.rs` (penciuman SNI ClientHello berincrement dan peresap tetingkap), `ktls.rs` (pelepasan teras), `idle.rs` (`TlsState` dan laluan masuk-pelepasan).
- `src/ktls.rs`: Penukaran Rust tulen daripada kunci trafik kepada `KtlsKey`; pengesanan pelepasan dan pemasangan soket adalah sebahagian daripada kontrak penghantaran `AsKtlsFd`, crate ini tidak menamakan pakej platform.
- `src/error.rs`: `TlsError` dan pemetaan ke `io::Error`; variasi `Io` menyimpan `hio_trait::IoError` seperti asalnya.
- `examples/tls_echo.rs`: Demonstrasi penuh genggaman, gema dan penutupan; `examples/sni_resolver.rs` menunjukkan genggaman dengan konfigurasi yang disediakan melalui balikan peresap SNI.

## Penggunaan dan Antara Muka

Klien menggunakan `TlsConnector::connect`, perkhidmat menggunakan `TlsAcceptor::accept`. Kedua-duanya menerima sebarang aliran yang melaksanakan `TlsIo`, dan boleh diklon; `Rc<BufPool>` yang dimasukkan semasa pembinaan menyediakan tetingkap bagi setiap aliran, berkongsi satu set kitaran 1 Hz yang sama dengan penimbas teras.

`TlsIo` dalam pembinaan biasa setara dengan `AsyncReadRentVec + AsyncWriteRentVec`; di Linux dengan `ktls` diaktifkan, `AsKtlsFd` juga diperlukan. `TlsStream::get_ref` meminjam penghantaran tapak.

Apabila sijil berubah mengikut SNI, gunakan `TlsAcceptor::accept_with_resolver`. Ia membaca ClientHello pertama ke dalam blok yang dipulihkan semula, menunggu panggilan balik resolusi menggunakan nama hos yang diberikan oleh klien, kemudian menyerahkan blok yang sama kepada jabat tangan, justeru tidak perlu membaca teks sifer berulang kali. Apabila panggilan balik mengembalikan `None`, sambungan ditamatkan dengan `TlsError::NoCertificate`.

Contoh berikut sepadan dengan `examples/sni_resolver.rs`：

```rust
//! Menyahkonfigurasi pelayan daripada SNI bagi satu sambungan TLS simulasi.
//!
//! Sijil dijana dalam proses, dan panggilan balik nyahkonfigurasi dapat melihat nama hos yang diberikan oleh klien; selepas pelayan membaca satu muatan,
//! ia menamatkan sambungan. Keseluruhan proses dijalankan pada bahagian belakang memori deterministik.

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

/// Nama pelayan yang dibawa oleh sijil tandatangan sendiri.
const SERVER_NAME: &str = "tenant.example.com";

/// Bait yang dihantar oleh klien.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurasi klien dan pelayan yang membina sijil tandatangan sendiri yang sama.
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

`parse_client_hello_sni` mendedahkan penyematan hirisan yang sama untuk digunakan semula oleh aliran `CRYPTO` QUIC: ia menerima badan jabat tangan ClientHello (tanpa satu bait jenis dan tiga bait panjang) dan membaca nama DNS pertama.

Strategi penimbalan diuruskan oleh pemanggil; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) menyediakan penimbal sijil satu teras berdasarkan cangkuk ini.

Untuk mendayakan pelepasan ke teras, dayakan dahulu pengekstrakan kunci, kemudian dayakan ciri `ktls` dalam binaan Linux:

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

## Status nyahbeban kernel

`TlsStream::ktls_state()` menunjukkan sejauh mana sambungan ini telah maju, manakala `is_ktls_offloaded()` adalah setara dengan `ktls_state() == KtlsState::Offloaded`：

- `Unsupported`: TLS masih berada dalam mod pengguna—binaan tidak mengandungi `ktls`, penghantaran tidak dapat memperoleh deskriptor mentah, kernel tidak mempunyai modul `tls`, atau mesin keadaan mod pengguna masih mempunyai rekod yang belum dikosongkan;
- `CipherUnsupported`: set sifer yang dirundingkan tidak mempunyai format rekod kernel; walaupun kernel boleh menyahbeban set sifer lain, ia tetap kekal dalam mod pengguna;
- `Offloaded`: kernel mengambil alih perlindungan rekod, dan mesin keadaan mod pengguna telah dilepaskan;
- `Failed`: penyerahan kunci telah mengambil alih mesin keadaan mod pengguna tetapi pemasangannya gagal; sambungan ini kemudiannya melaporkan ralat `ConnectionAborted`.

`hio_trait::Cap::ktls` menerangkan "ketersediaan semasa kompilasi dan pengesanan", manakala `KtlsState` menerangkan "langkah sebenar yang telah dicapai oleh aliran ini"; kedua-duanya tidak boleh dicampuradukkan. `USER_TLS_SIZE` ialah had bait bagi mesin keadaan sambungan mod pengguna, manakala `user_tls_size` mengembalikan penggunaan semasa aliran tersebut, iaitu 0 selepas nyahbeban.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` dan `ktls_key_of_raw` mendedahkan penukaran antara versi rustls, set sifer dan kunci trafik kepada perwakilan kTLS; ia hanya digunakan semasa membina parameter pemasangan di bahagian pemacu.

Setelah menetapkan `alpn_protocols` dalam konfigurasi rustls, hasil rundingan boleh disemak sebaik pertukaran kunci berakhir:

```rust
let proto = tls.alpn_protocol();
```

## Pemisahan baca-tulis

Selepas pertukaran kunci selesai, `TlsStream` boleh dipecah kepada dua bahagian, membolehkan baca dan tulis bergerak secara berasingan:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` hanya menerima satu `FnOnce(S) -> (R, W)`, maka lapisan TLS tidak bergantung kepada jenis soket tertentu, mana-mana fungsi penutup yang mampu membahagikan penghantaran boleh digunakan.

Kedua-dua bahagian berkongsi keadaan TLS dan kunci seteras untuk dua arah: bacaan terenkripsi hanya menduduki kunci baca, penghantaran rekod hanya menduduki kunci tulis, apabila satu hujung menanti rangkaian, hujung yang lain masih boleh menghantar. Setiap bahagian menyediakan `is_ktls_offloaded`, `user_tls_size` dan `alpn_protocol`. ALPN selepas pemisahan dijawab oleh kalendar satu bait, protokol selain `h2` dan `http/1.1` hanya dilaporkan oleh `TlsStream` sebelum pemisahan.

Contoh lengkap boleh laksana di bawah sepadan dengan `examples/tls_echo.rs`:

```rust
//! Memancarkan semula satu muatan melalui pendengar TLS dan klien TLS.
//!
//! Program ini dijalankan pada bahagian belakang memori deterministik: sijil dijana dalam proses, dan jabat tangan di kedua-dua belah pihak dipajukan oleh pengeksekusi satu teras
//! melalui pengundian, justeru panjang muatan yang dicetak adalah konsisten di mana-mana platform.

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

/// Nama pelayan yang dibawa oleh sijil tandatangan sendiri.
const SERVER_NAME: &str = "localhost";

/// Bilangan bait yang dihantar oleh klien dan dijangka diterima semula.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurasi klien dan pelayan yang membina sijil tandatangan sendiri yang sama.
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
    // Pelayan menerima satu sambungan, membaca satu muatan dan memancarkannya semula seadanya.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klien menamatkan sambungan terlebih dahulu; sebelum itu, data yang dipancarkan semula masih boleh dibaca.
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

    // Notifikasi penutupan klien menamatkan pembacaan pelayan, dan pelayan
    // menghantar notifikasi penutupannya sendiri sebelum penghantaran ditamatkan.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Butiran penilaian prestasi

${ ./bench/detail.md }
