# hio_tls

لاپەڕەی TLSی hio. ڕاستەوخۆ ڕووماوەی باری بەبێ بوفەرەوەی [rustls](https://docs.rs/rustls) بەکاردەهێنێت، لەسەر هەر زەنجیرەیەکی `AsyncReadRentVec + AsyncWriteRentVec` دادەگەڕێت، و دیاڕە بوفەری وەرگرتن/ناردنی 16 KBی بەردەوام بۆ هەر پەیوەندییەک نەماوە.

گۆڕاوە دوای وەرگرتن بۆ بەشێک لە دەستەی بۆفر، بە ڕاستی دەنێردرێتە rustls بۆ پڕۆسێسکردن؛ دەقە ڕوونەکان بە ڕاستی نووسدراون بۆ بۆفری بانگهێڵکەر؛ بەمەنەوە بەشەکە تێچوو، بەخێرایی بۆ دەستە بگەڕێنرێتەوە. پەیوەندییەکانی keep-alive کاتێک بەردەستن هیچ بەشێکی بۆفر نییە، ماشینەی دۆخی دۆخی بارەمەند نەزیکەی 1.2 KB-ە.

بەڕەچاوەیی تایبەتمەندی چالاک ناکرێت. لە Linuxدا، دوای چالاککردنی `ktls`، هەر کاتێک دەستخوێندنەوە تەواو بوو، ئاغری وەرگرتن/ناردن دەخرێتە کێرنێل: پاراستنی تۆمار دەبەسترێتە سۆکێت، بیرکەوتنەوەی TLS لە شوێنی بەکارهێنەر دەکەوێتەوە بۆ 0، و ناردنە کۆپی-نیگەکانی وەک `send_file` ڕاستەوخۆ دەکەونە سەر پەیوەندییە شفرکراوەکان. `ktls_compiled()` لە قۆناغی کۆدناسکردن ڕاپۆرت دەکات کە ئایا ئەم دروستکراوەیە ئەم توانایەی هەیە یان نەخێر، بەڵام کێرنێل ڕاوێژ ناکات.

## ڕاپرسیکردنی کارایی

${ ./bench.md }

## تایبەتمەندی سەرەکی

- ماشینەی دۆخی بێ بۆفر: پەیوەندی تەنها دۆخ و خەڵاتی کلیلی rustls هەڵدەگرێت، هیچ بۆفر دوو لایەنی تۆمارە کە گەشە بکات نییە.
- بەردەستیی بێ ئاوەدانی: پەنجەرەی گۆڕاو (`rx_buf`) و دەقە ڕوونەکەی گۆڕاوە (`PlainBuf`) دوو بەشی سەربەخۆن بە درەختی پێویست، کاتێک هەریەکە بەتاڵ بێت یان بەردەست بێت، بەخێرایی بۆ `BufPool` بگەڕێنرێنەوە، `live_block_cnt` دەگەڕێتەوە بۆ 0؛ پەنجەرەی گۆڕاو لە 4 KBەوە بە پێی پێویست گەشە دەکات.
- خوێندنەوە و نووسینی چڕی لە ئاستی تۆماری: خوێندنەوەی یەکجارەوا تەنیا یەک تۆماری چارەسەر دەکات؛ نووسینی بۆفەری گەورە بەخۆکار بە چەند تۆمارێکی هاوسەردەبەش دەکرێت و لە ناکاتی یەکجارەودا بە شێوەی گروپی گەورە هەتا ٦٤ KB دەگوازێتەوە؛ دەستەی شفرکراوی گروپکراو وەک یەک بلۆکی تێکیڵ بە یەک جار `write_all` دەرکەوت؛ مەتنی ڕوونی ماوەی بۆفەری بچووک بۆ خوێندنەوەی داهاتوو پاشگەڕان دەکرێت؛ کاتێک پەنجارەی پاشگەڕانیش پڕبوو، تۆمارەکانی شفری هەڵوەشێنراوی ناو rustls هەمان شت بۆ خوێندنەوەی داهاتوو دایبنێت، و گەڕنەوە بۆ چاوەڕوانی گواستنەوە ناکات.
- نیوەداخستنە ڕەوان: `shutdown` لە ڕێڕەوەی دۆخی بارەمەند سەرەتا `close_notify` دەنێرێت، پاشان ڕووی ناردن لە خوارەوە دادەخات؛ دوای داخستنی لایەنی تر، خوێندن 0 دەگەڕێنێتەوە، و کورتبوونەوە دەبێتە `UnexpectedEof`.
- هەڵگرتنی کێرنێل: لەژێر تایبەتمەندی `ktls`دا، `AsKtlsFd`ی گواستنەوە `ktls_supported()` و دێسکرێتۆری ڕوکار ڕاپۆرت دەکات؛ کاتێک دەستخوێندنەوە تەواو بوو و داتای مایانە نەما، ئاگر دەخرێتە `install_ktls`ی مەیدەر، کێرنێل کTLS دایەنێت. ئەگەر گواستنەوە یان کێرنێل پشتگیری نەکا، بە هێواشی لە شوێنی بەکارهێنەر مابێت. ئەم crateیە ڕاستەوخۆ پشت `hio_linux_sys` ناکات.
- ڕەوانکردن و بێچاوکردنی تەواو: `TlsStream` `AsDriverSock` ڕەوان دەکات، `hio_fs::send_file` ڕاستەوخۆ لەسەر زەنجیرەی TLS دەنووسێت؛ ئەم crateیە ڕاستەوخۆ بە تایبەتمەندی گوێگرتنی گروپی بەتاڵی ناپێوێت، بەکارهێنەر لەکاتی بەتاڵیدا دەتوانێت لە ڕێگەی `into_parts` / `from_parts` زەنجیرەی ڕووکاری `TcpStream` و `TlsState` بگەڕێنێتەوە و بیداتە دەست `hio_tcp::idle::IdleTcpSet`.
- ڕاوێژکاری ALPN: `alpn_protocol` ڕووکەرەوەی کاردەسەرەکی هەڵبژێردراو لە دەستخوێندنەوە دەگەڕێنێتەوە؛ تۆماری تەنی 16 بایتی تەنک ڕووکەرەوەیە ئاساییە و ئاڵۆزییە بە 14 بایت یان کەمترەوە بەناوێکەوە تۆمار دەکات، ڕووکەرەوەیە درەوان خۆکارانە دەگەڕێتەوە بۆ تۆماری پۆڵی لاواز، و `TlsStream`، `TlsSplit` و `TlsState` دوای هەڵگرتنی کێرنێل هەموو بە تەواوی ڕادەگرن.
- ڕاستگۆیای هەڵە: `TlsError::Io` ڕاستەوخۆ `hio_trait::IoError` هەڵدەگرێت، جۆری هەڵە ڕەسەنەکان و کۆدی ڕەسەنیان لە وەشاندن بۆ `io::Error` ناڵاندرێن، و گۆڕین بەبۆری ناکات.
- دابەشکردنی دوو-لایەنی: `into_split_with` پەیوەندییەکی بەپێی کلاوسویری دابینکردنی ڕاوێژکار دابەش دەکات بۆ `TlsReadHalf` و `TlsWriteHalf`؛ هەردووکیان بۆ `TlsSplit<R, W>` ڕەوت دەکەن، بارێکی TLSی هاوبەشیان هەیە، هەر ئارامێک یەک دەربازەیەکی یەک-کێرنێلی هەیە، خوێندنەوە و نووسین دەکرێن بە هەمان کاتدا بچنە پێش. `TlsSplit` `is_ktls_offloaded`، `user_tls_size` و `alpn_protocol` دابین دەکات.

## واتای هەڵبەشێنان بۆ ناوەڕاست

پاراستنی تۆمار کە ناوەڕاستی بۆ بڵێیەوە، دۆخی بارەمەند ئێدی هیچ تۆمارێکی TLS نەهەڵدەگرێتەوە، لەوانە سێ جیاوازی:

- ڕێڕەوی Linux کTLS ڕایانی 2 بایتی `close_notify`ی TLS ڕادەگات و دەخاتە بەکار، `EIO`ی دروستکراو لە ڕەوانکردنی ئاسایی لایەنی ڕەسوود ڕاستی بۆ `EIO`ی `Ok(0)`ی تەواو دەکات و هەموو `EIO`ی ڕاستییەکانی دیکە دەپارێزێت؛ تۆمارە ڕاستەوخۆییەکانی دیکەی بەتاڵ (وەک `NewSessionTicket`ی TLS 1.3) هێشتا بە `EIO` ڕادەگەڕێن، ئەگەر لایەنی ڕیپۆرت دوای هەڵگرتن لە ڕێگەی `recv`/`read`ی ئاسایی دەخوێنێتەوە، دەبێت `send_tls13_tickets = 0` دابنێت.
- ناوەڕاست ناتوانێت ڕاستەوخۆ `close_notify` بنێرێت، `shutdown` دوای هەڵبەشێنان تەنها نیوەداخستنی TCP دەکات.
- `KeyUpdate` و کەشێتەنی بەڵگەکانی سێشن لەگەڵ ڕووماوەی شوێنی بەکارهێنەر ڕادەمێنن. کێرنێل تۆمارە شفرکراوەکان وەڵام دەداتەوە، `KeyUpdate`، `NewSessionTicket` نایگەڕێنەوە شوێنی بەکارهێنەر، و کTLS ڕووکارێکی دایەنی ئاگری نوێ نییە، بۆیە پەیوەندییە هەڵگراوەکان بە `KeyUpdate` ڕاکەون و بە پەڕەپەڕی ڕووپەتەکە ڕاکەون؛ پەیوەندییە درێژخایەندەکان دەبێت خۆیان ڕاوەشێرن پێش گەیشتن بەسەرەوە، یان لە TLSی شوێنی بەکارهێنەر بمێننەوە.

## ڕێکخستنی فایل

- `src/stream/`: `TlsConnector`، `TlsAcceptor`، `TlsStream`، `TlsReadHalf`، `TlsWriteHalf`، `TlsIo`، `SecretExtract` و `KtlsState`. بەپێی ئەرک دابەشکراوە بۆ `connector.rs` (ڕەچاوەی کڵایەنت و ڕیپۆرت)، `state.rs` (ڕووماوەی بار و شەپەڵکەی تۆمار)، `record/` (شفرکردن/وەڵامدانی تۆمار: `mod.rs` دابەشکردن، `decrypt.rs` وەڵامدانی تۆمار، `encrypt.rs` شفرکردنی تۆمار)، `drive.rs` (ڕەوتی گواستنەوە)، `rw.rs` (گواستنەوەی خوێندنەوە/نووسین)، `handshake.rs` (دەستخوێندنەوە، نوێکردنەوە و داخستنەوە)، `split.rs` (`TlsSplit` و نیوەکانی خوێندنەوە/نووسین)، `sni.rs` (ڕاگرتنی SNIی ClientHelloی زیادە و ڕێکخوێنەری هەژمارکردن)، `ktls.rs` (هەڵگرتنی کێرنێل)، `idle.rs` (`TlsState` و ڕەچاوەی تەقینەوە/ڕاگرتنەوە).
- `src/ktls.rs`: گۆڕانی ڕاستەوخۆی Rust لە ئاغری گەڕان بۆ `KtlsKey`؛ ڕاوێژی هەڵگرتن و دایەنی سۆکێت ئاستی ڕەسمی گواستنەوەی `AsKtlsFd`ن، ئەم crateیە ناوی پیکێی پلاتفۆرم نەدەنێت.
- `src/error.rs`: `TlsError` و وەشاندنی بۆ `io::Error`؛ وەرەتی `Io` `hio_trait::IoError` ڕاستەوخۆ وەک ڕەسەن دەپارێزێت.
- `examples/tls_echo.rs`: نموونەی تەواو بۆ دەستخوێندنەوە، ڕەوانکردن و داخستنەوە؛ `examples/sni_resolver.rs` نموونەی دەستخوێندنەوەیە کە ڕێکخستنیان لە ڕێگەی ڕەوانکردنەوەی ڕاوێژی SNI بڵاودەکاتەوە.

## بەکارهێنان و ڕووکار

کڵایەنت لە ڕێگەی `TlsConnector::connect`، ڕیپۆرت لە ڕێگەی `TlsAcceptor::accept`. هەردووکیان هەر زەنجیرەیەکی پشتگیریکراوی `TlsIo` وەریدەگرن، و هەردووکیان دەکرێن کۆپی بکرێن؛ `Rc<BufPool>`ی دابینکراو لە کاتی دروستکردن شەپەڵکەی هەر زەنجیرەیەک دابین دەکات، و لەگەڵ بوفەری بنەڕەت ڕیکخستنی 1 Hzی هاوشێوەیان هەیە.

`TlsIo` لە دروستکردنی ئاساییدا `AsyncReadRentVec + AsyncWriteRentVec`ی یەکەوایە؛ لە Linuxدا کاتێک `ktls` چالاک بێت، هەروەها `AsKtlsFd` دەوێت. `TlsStream::get_ref` گواستنەوەی ژوور دەگرێت.

کاتێک سەرتیپیک بەپێی SNI دەگۆڕێت، `TlsAcceptor::accept_with_resolver` بەکاربهێنە. ئەمە یەکەم ClientHello بەخوێنرێتەوە بۆ بلۆکێکی پۆلکراو، بە ناوی خانەوەکەی کە کڕیار پێشکەشی کردووە چاوەڕوانی هەڵوەشاندنەوە بکات، پاشان هەمان بلۆک بدات بە پرۆسەی دەستپێکردن؛ بۆیە دەقە نهێنییەکە دووبارە نەخوێندرێتەوە. کاتێک وەڵامدانەوەکە `None` بگەڕێنێتەوە، پەیوەندییەکە بە `TlsError::NoCertificate` کۆتایی پێ دێت.

نموونەی خوارەوە هاوتای `examples/sni_resolver.rs` ـە:

```rust
//! لە ڕێگەی SNI ـی پەیوەندییەکی TLS ـی شبیه‌سازی‌کراوەوە ڕێکخستنی لای سێرڤەر هەڵدەوێژێت.
//!
//! سەرتیپیکەکە لە ناو پرۆسەکەدا دروست دەکرێت، وەڵامدانەوەی هەڵوەشاندنەوە دەتوانێت ناوی خانەوەکەی کە کڕیار پێشکەشی کردووە ببینێت، و لای سێرڤەر دوای خوێندنەوەی یەک باری بار
//! پەیوەندییەکە دادەخات. هەموو پرۆسەکە لەسەر پشتبنەمایەکی بیرگەیی دیاریکراو جێبەجێ دەکرێت.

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

/// ناوی لای سێرڤەر کە لەلایەن سەرتیپیکی خۆواژووکراوەوە هەڵدەگرت.
const SERVER_NAME: &str = "tenant.example.com";

/// بایتەکانی نێردراو لەلایەن کڕیارەوە.
const PAYLOAD: &[u8] = b"ping";

/// ڕێکخستنەکانی کڕیار و سێرڤەر بۆ دروستکردنی هەمان سەرتیپیکی خۆواژووکراو.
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

`parse_client_hello_sni` هەمان هەڵوەشێنەری سلیس ئاشکرا دەکات، تاکو ڕەوتی `CRYPTO` ـی QUIC بتوانێت دووبارە بەکاری بهێنێت: جەستەی دەستپێکردنی ClientHello ـی پێ بدرێت (بێ ئەو یەک بایتە جۆر و سێ بایتە درێژییە)، و یەکەم ناوی DNS بخوێندرێتەوە.

سیاسەتی کاشکردن بەرپرسیارێتیی لای بانگکەرەوەیە؛ [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) لەسەر بنەمای ئەم هۆکە کاشی سەرتیپیکی یەک‌ناوکەیی پێشکەش دەکات.

بۆ چالاککردنی هەڵبەشێنان بۆ ناوەڕاست، سەرەتا کێشکردنی کلیل بکە، پاشان لە دروستکردنی Linux-دا تایبەتمەندی `ktls` چالاک بکە:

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

## دۆخی بارکردنەدەرەوەی ناو ناوک

`TlsStream::ktls_state()` نیشان دەدات پەیوەندییەکە تا چ قۆناغێک پێشکەوتووە، و `is_ktls_offloaded()` هاوتای `ktls_state() == KtlsState::Offloaded` ـە:

- `Unsupported`: هێشتا TLS ـی ئاستی بەکارهێنەرە—لە دروستکردنەکەدا `ktls` نییە، گواستنەوە ناتوانێت دیسکریپتەری تەواو بەدەست بهێنێت، ناوک مۆدیولی `tls` ـی نییە، یان ماشێنی دۆخی ئاستی بەکارهێنەر هێشتا تۆمارە هەڵنەهەڵگیراوەکان هەڵگرتووە؛
- `CipherUnsupported`: کۆمەڵە کۆدە هەڵبژێردراوەکە شێوازی تۆمارکردنی ناوک نییە؛ تەنانەت ئەگەر ناوک بتوانێت کۆمەڵە کۆدەکانی دیکە بار بکاتە دەرەوە، هێشتا لە ئاستی بەکارهێنەر دەمێنێتەوە؛
- `Offloaded`: ناوک پاراستنی تۆمارەکان دەگرێتە ئەستۆ و ماشێنی دۆخی ئاستی بەکارهێنەر ئازاد کراوە؛
- `Failed`: گواستنەوەی کلیلەکان ماشێنی دۆخی ئاستی بەکارهێنەری بردووەتە خۆی، بەڵام دامەزراندنەکە شکستی هێناوە؛ لەمەوە پەیوەندییەکە بە هەڵەی `ConnectionAborted` کۆتایی دێت.

`hio_trait::Cap::ktls` باس لەوە دەکات کە «لە کاتی وەرگێڕان و دۆزینەوەدا بەردەستە»، بەڵام `KtlsState` باس لەوە دەکات کە «ئەم ڕەوتە بەڕاستی تا چ قۆناغێک پێشکەوتووە»؛ ئەم دووانە تێکەڵ مەکەن. `USER_TLS_SIZE` زۆرترین سنووری بایتی ماشێنی دۆخی پەیوەندییەکی ئاستی بەکارهێنەرە، و `user_tls_size` ئەو بڕە بایتە دەگەڕێنێتەوە کە ڕەوتەکە ئێستا داگیر کردووە؛ دوای بارکردنەدەرەوە بڕەکە دەبێتە 0.

`ktls_version`، `ktls_cipher`، `ktls_key_of_secret` و `ktls_key_of_raw` وەشانی rustls، کۆمەڵە کۆدەکە و کلیلەکانی هاتوچۆ ئاشکرا دەکەن و دەیانگۆڕن بۆ نوێنەرایەتیی kTLS؛ تەنها کاتێک بەکار دێن کە پارامەتەرەکانی دامەزراندنی لای لێخوڕین دروست دەکرێن.

دوای دابەزاندنی `alpn_protocols` لە ڕێکخستنی rustls، دوای تەواوبوونی هەڵپەردان دەکرێت ئەنجامی هاوکاڵی بپرسێن:

```rust
let proto = tls.alpn_protocol();
```

## جیاکردنەوەی خوێندن و نووسین

دوای تەواوبوونی هەڵپەردان، دەکرێت `TlsStream` بۆ دوو بەش جیا بکەنەوە، بۆ ئەوەی خوێندن و نووسین هەر یەک بە ڕێگەیی خۆی بڕوات:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` تەنها یەک `FnOnce(S) -> (R, W)` وەردەگرێت، بۆیە ڕووی TLS هیچ پەیوەندییەکی تایبەت بە جۆری سوکیس نییە، هەر ڕوویەک کە ڕاستەوخۆ ڕاستەوخۆ بکرێت دەکرێت.

هەردوو بەش دۆخی TLS و هەردوو ڕووی قافلی سەربەخۆ بە هاوبەشی دەکەن: خوێندنی گۆڕاوە تەنها قافلی خوێندن دەگرێت، ناردنی تۆمار تەنها قافلی نووسین دەگرێت، کاتێک یەکە لە خۆڕاوەی تۆڕەوە دەچێت، ئەوی تر دەکرێت بنێرێتەوە. هەر بەشەک `is_ktls_offloaded`، `user_tls_size` و `alpn_protocol` بەخۆی دەداتەوە. ALPN-ی دوای جیاکردنەوە بە کاشێی یەکبایت وەڵامی دەدۆتەوە، پرۆتۆکۆڵەکانی دەرەوەی `h2` و `http/1.1` تەنها پێش جیاکردنەوە لەلایەن `TlsStream`ەوە ڕاپۆرت دەکرێن.

نموونەی تەواوی ڕاکرانی خوارەوە دەبێتە `examples/tls_echo.rs`:

```rust
//! لە ڕێگەی گوێگرێکی TLS و کڕیارێکی TLS ـەوە باری بارێک دەگەڕێنێتەوە.
//!
//! پرۆگرامەکە لەسەر پشتبنەمایەکی بیرگەیی دیاریکراو کار دەکات: سەرتیپیکەکە لە ناو پرۆسەکەدا دروست دەکرێت و هەردوو لای پرۆسەی دەستپێکردن لەلایەن جێبەجێکەری یەک‌ناوکەوە
//! بە شێوەی پۆڵینگ پێش دەخرێن؛ بۆیە درێژیی باری بار کە چاپ دەکرێت لە هەر پلاتفۆرمێکدا یەکسانە.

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

/// ناوی لای سێرڤەر کە لەلایەن سەرتیپیکی خۆواژووکراوەوە هەڵدەگرت.
const SERVER_NAME: &str = "localhost";

/// ژمارەی بایتەکانی کڕیار ناردوویەتی و چاوەڕێی گەڕاندنەوەیان دەکات.
const PAYLOAD_LEN: usize = 64 * 1024;

/// ڕێکخستنەکانی کڕیار و سێرڤەر بۆ دروستکردنی هەمان سەرتیپیکی خۆواژووکراو.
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
    // لای سێرڤەر پەیوەندییەکی وەرگرتووە، یەک باری بار دەخوێنێتەوە و هەمان شێوە دەگەڕێنێتەوە.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // کڕیار پێشتر پەیوەندییەکە دادەخات؛ پێش ئەوەش داتای گەڕێندراوە هێشتا دەخوێندرێتەوە.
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

    // ئاگادارکردنەوەی داخستنی کڕیار خوێندنەوەی لای سێرڤەر کۆتایی پێ دێنێت، و لای سێرڤەر پێش داخستنی گواستنەوە
    // ئاگادارکردنەوەی داخستنی خۆی دەنێرێت.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## وردەکاریی هەڵسەنگاندنی کارایی

${ ./bench/detail.md }
