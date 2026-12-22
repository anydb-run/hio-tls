# hio_tls

hio نىڭ TLS قەۋىتى. ئۇ [rustls](https://docs.rs/rustls) نىڭ بوفېرسىز ھالەت ماشىنىسىنى بىۋاسىتە ھەرىكەتلەندۈرۈپ، ھەر قانداق `AsyncReadRentVec + AsyncWriteRentVec` ئېقىمى ئۈستىدە ئىجرا قىلىنىدۇ؛ ھەر بىر ئۇلىنىش ئۈچۈن دائىم 16 KB لىق كىرگۈزۈش-چىقىرىش بوفېرى ساقلاپ تۇرۇشقا ئەمدى ھاجەت يوق.

شىفىرلانغان سانلىق مەلۇمات بىر بوفېر توپى بۆلىكىگە ئوقۇپ چۈشكەندىن كېيىن شۇ يەردىلا rustls غا تاپشۇرۇپ بىر تەرەپ قىلىنىدۇ؛ شىفىرى ئېچىلغان ئوچۇق سانلىق مەلۇمات بىۋاسىتە چاقىرغۇچىنىڭ بوفېرىغا يېزىلىدۇ. بۆلەك ئىشلىتىلىپ تۈگىگەن ھامان بوفېر توپىغا قايتۇرۇلىدۇ. بوش تۇرغان جانلىق ساقلاپ تۇرۇلغان ئۇلىنىشلار ھېچقانداق بوفېر بۆلىكىنى ئىگىلىمەيدۇ، ئىشلەتكۈچى ھالىتىدىكى ھالەت ماشىنىسى تەخمىنەن 1.2 KB كېلىدۇ.

كۆڭۈلدىكىدە ئالاھىدىلىك قوزغىتىلمىغان. Linux تا `ktls` قوزغىتىلغاندىن كېيىن، قول پۇختىلاش پۈتكەن ھامان كىرگۈزۈش-چىقىرىش ئاچقۇچلىرى يادروغا تاپشۇرۇلىدۇ: خاتىرە قوغدىلىشى سوكتىغا كۆچۈرۈلۈپ، ئىشلەتكۈچى ھالىتىدىكى TLS ئىچكى ساقلىغۇچى 0 غا چۈشىدۇ؛ `send_file` قاتارلىق نۆل كۆچۈرۈش يوللاش قوراللارى شىفىرلانغان ئۇلىنىشقا بىۋاسىتە تەسىر كۆرسىتەلەيدۇ. `ktls_compiled()` يادرونى سىناپ باقماي، سىناق ۋاقتىدا مەۋجۇت قۇرۇلۇشنىڭ بۇ ئىقتىدارغا ئىگە ياكى ئەمەسلىكىنى بىلدۈرىدۇ.

## ئىقتىدار باھالاش

${ ./bench.md }

## ئاساسىي ئالاھىدىلىكلەر

- بۇفرسىز ھالىت ماسى: ئۇلىنىش پەقەت rustls نىڭ ھالىتى بىلەن ئاچقۇچ جەدۋىلىنى ساقلاپ، ئۆسۈشچان خاتىرە قوش بۇفرى قالدۇرمايدۇ.
- بوشتىن نۆل ئىگىلەش: شىفىرلەنگەن كۆزنەك (`rx_buf`) ۋە ۋاقتىنچە ساقلانغان ئاق مەتن (`PlainBuf`) مۇستەقىل ئېھتىياجىغا ئاساسەن تەلەپ قىلىنغان ئىككى بلىك بولۇپ، ھەر بىرى بوشىتىپ تىكلەنگەندە ياكى بوش ھالەتتە تۇرغاندا فور `BufPool` غا قايتۇرۇلۇپ، `live_block_cnt` 0 گە قايتىدۇ؛ شىفىرلەنگەن كۆزنەك 4 KB دىن باشلاپ ئېھتىياجقا ئاساسەن ئۆسىدۇ.
- خاتىرە دەرىجىلىك ئېقىملىق ئوقۇش-يېزىش: بىر قېتىملىق ئوقۇش بىرلا خاتىرىنى بىر تەرەپ قىلىدۇ؛ چوڭ بوفېر بىلەن يېزىش ئاپتوماتىك ھالدا بىر قانچە خاتىرىگە بۆلۈنىدۇ ھەمدە بىر قېتىملىق چاقىرىش ئىچىدە ئەڭ كۆپ 64 KB لىق توپلام بىلەن بىرگە يوللىنىدۇ. توپلانغان شىفىرلانغان مەلۇمات بىر ئامبار بۆلىكى سۈپىتىدە بىر قېتىم `write_all` ئارقىلىق يېزىلىدۇ، كىچىك بوفېردا قالغان ئوچۇق مەلۇمات كېيىنكى ئوقۇش ۋاقتىغا ۋاقىتلىق ساقلىنىدۇ؛ ۋاقىتلىق ساقلاش كۆزنىكىمۇ تولغاندا، rustls ئىچىدە ئالدىنقى قېتىمدا شىفىرى ئېچىلغان خاتىرىلەرمۇ كېيىنكى ئوقۇشقا ساقلىنىپ قالىدۇ، يەتكۈزۈشنى كۈتۈشكە ئۆتمەيدۇ.
- ساپ يېرىم تاقاش: ئىشلەتكۈچى ھالىتىدىكى `shutdown` ئالدى بىلەن `close_notify` نى تارقىتىپ، ئاندىن تۆۋەن قەۋەتتىكى يېزىش يۆنىلىشىنى تاقايدۇ؛ قارشى تەرەپ تاقالغاندىن كېيىن ئوقۇش 0 نى قايتۇرىدۇ، قىسقارتىلسا `UnexpectedEof` خاتالىقى دوكلات قىلىنىدۇ.
- يادروغا يۈكلەش: `ktls` ئالاھىدىلىكىدە يوللىغۇچى `AsKtlsFd` ئارقىلىق `ktls_supported()` ۋە يالىڭاچ دېسكرىپتورنى بىلدۈرىدۇ؛ قول پۇختىلاش پۈتكەپ قالدىق سانلىق مەلۇمات بولمىغاندا ئاچقۇچ يوللىغۇچنىڭ `install_ktls` ئۇسۇلىغا تاپشۇرۇلۇپ، kTLS يوللىغۇچ تەرىپىدىن ئورنىتىلىدۇ. يوللاش ياكى يادرو قوللىمىسا، ئىشلەتكۈچى ھالىتىگە سۈزۈك ھالدا قايتىپ قالىدۇ. بۇ crate بىۋاسىتە `hio_linux_sys` غا تايانمايدۇ.
- شەپەرەڭ يەتكۈزۈش ۋە نۆل باغلىنىش: `TlsStream`، `AsDriverSock` نى يەتكۈزۈپ بېرىدۇ؛ `hio_fs::send_file` بىۋاسىتە TLS ئېقىمىغا يازالايدۇ. بۇ crate بوش تۇرغاندا توپلاپ كۈزىتىش ئالاھىدىلىكىگە بىۋاسىتە باغلانمايدۇ؛ چاقىرغۇچى بوش تۇرغاندا `into_parts` / `from_parts` ئارقىلىق ئاستىدىكى `TcpStream` ۋە `TlsState` نى ئېلىپ چىقىپ، `hio_tcp::idle::IdleTcpSet` غا تاپشۇرۇپ باشقۇرتالايدۇ.
- ALPN مۇزاكىرىسى: `alpn_protocol` قول پۇختىلاشتا تاللانغان قوللىنىشچان پروتوكولنى قايتۇرىدۇ؛ 16 بايتلىق سىخ ساقلىغۇچتا ئادەتتىكى ۋە 14 بايتتىن ئاشمايدىغان ئۆزگەرتىلگەن پروتوكوللار سىزىق ئۈستى ساقلىنىدۇ، ئۇزۇن پروتوكوللار ئاپتوماتىك ھالدا يۇپۇق ساقلىغۇچقا قايتۇرۇلىدۇ. يادروغا يۈكلەنگەندىن كېيىنمۇ `TlsStream`، `TlsSplit` ۋە `TlsState` پۈتۈنلەي ساقلىنىپ قالىدۇ.
- خاتالىقنىڭ ئەسلىيلىكىنى ساقلاش: `TlsError::Io` بىۋاسىتە `hio_trait::IoError` نى ئۆز ئىچىگە ئالىدۇ؛ ئاستىدىكى خاتالىق تۈرى ۋە ئەسلىي كودى `io::Error` غا ئايلاندۇرۇلغاندا يوقالمايدۇ، ئايلاندۇرۇش جەريانىدا ھېچقانداق ئورۇن ئاجرىتىلمىيدۇ.
- تولۇق قوش يۆنىلىشلىك بۆلۈش: `into_split_with` چاقىرغۇچى تەمىنلىگەن يېپىق ئىپادە بويىچە ئۇلىنىشنى `TlsReadHalf` ۋە `TlsWriteHalf` غا بۆلىدۇ؛ ھەر ئىككىسى بىر خىل TLS ھالىتىنى ئورتاق ئىشلىتىدىغان `TlsSplit<R, W>` غا دېرىرىۋېلىنىدۇ، ھەر بىر يۆنىلىش ئۈچۈن بىر يادرولۇق قۇلۇپ بار بولغاچقا، ئوقۇش بىلەن يېزىشنى بىرلا ۋاقىتتا ئالغا سۈرۈشكە بولىدۇ. `TlsSplit`، `is_ktls_offloaded`، `user_tls_size` ۋە `alpn_protocol` نى تەمىنلەيدۇ.

## كېرنېلغا يۆتكەلگەندىن كېيىنكى سېمىتىكا

خاتىرە مۇداپىئەسى كېرنېلغا يۆتكەلگەندىن كېيىن، ئىشلەتكۈچى ھالىتى ھېچ قانداق TLS خاتىرىسىنى تەھلىل قىلمايدىغان بولۇپ، بۇنىڭ بىلەن ئۈچ جايدا پەرق بارلىققا كېلىدۇ:

- Linux kTLS يولى 2 بايتلىق TLS `close_notify` ئاگاھلاندۇرۇشىنى تونۇپ ئىشلىتىدۇ؛ قارشى تەرەپنىڭ نورمال يېپىلىشىدىن كېلىپ چىققان `EIO` نى سۈزۈك ھالدا EOF بولغان `Ok(0)` قا يىغىنچاقلايدۇ، قالغان ھەقىقىي `EIO` لارنى ساقلاپ قالىدۇ. بىر تەرەپ قىلىنمىغان باشقا كونترول خاتىرىلىرى (مەسىلەن TLS 1.3 نىڭ `NewSessionTicket` ى) يەنىلا `EIO` ئارقىلىق ئاشكارىلىنىدۇ. يادروغا يۈكلەنگەندىن كېيىنكى مۇلازىمەتچى تەرەپتە قارشى تەرەپ ئادەتتىكى `recv`/`read` ئارقىلىق ئوقۇسا، `send_tls13_tickets = 0` دەپ تەڭشەش كېرەك.
- كېرنېل `close_notify` نى تەشەببۇسكارلىق بىلەن تارقىتىپ بېرەلمەيدىغان بولۇپ، يۆتكەلگەندىن كېيىنكى `shutdown` پەقەت TCP يېرىم تاقاشنىلا ئىجرا قىلىدۇ.
- `KeyUpdate` ۋە سېزىم بېلەتلىرىنىڭ بوفېرى ئىشلەتكۈچى ھالىتىدىكى ھالەت ماشىنىسى بىلەن بىللە تازىلىنىدۇ. يادرو خاتىرىلەرنى شىفىرى ئېچىدۇ؛ `KeyUpdate`، `NewSessionTicket` ئىشلەتكۈچى ھالىتىگە قايتمايدۇ، kTLS نىڭمۇ يېڭى ئاچقۇچ ئورنىتىش ئۇسۇلى يوق. شۇڭا يادروغا يۈكلەنگەن ئۇلىنىش `KeyUpdate` نى ئەگەشمەيدۇ ۋە شىفىرلاش توپلىمىنىڭ مەخپىيەتلىك چەكلىمىسىنىمۇ كۆزەتمەيدۇ؛ ئۇزاق داۋاملاشقان ئۇلىنىشلار بۇ چەككە يېتىشتىن بۇرۇن ئۆزلىكىدىن قايتا قۇرۇلۇشى ياكى ئىشلەتكۈچى ھالىتىدىكى TLS دا ساقلىنىشى كېرەك.

## ھۆججەت قۇرۇلمىسى

- `src/stream/`: `TlsConnector`، `TlsAcceptor`، `TlsStream`، `TlsReadHalf`، `TlsWriteHalf`، `TlsIo`، `SecretExtract` ۋە `KtlsState`. ئىقتىدارى بويىچە `connector.rs` (مۇشېرى ۋە مۇلازىمەتچى تەرەپ كىرىش نۇقتىلىرى)، `state.rs` (ھالەت ماشىنىسى ۋە خاتىرە دېرىزىسى)، `record/` (خاتىرە شىفىرلاش-شىفىرى ئېچىش: `mod.rs` تارقاتىدۇ، `decrypt.rs` شىفىرى ئېچىدۇ، `encrypt.rs` شىفىرلايدۇ)، `drive.rs` (يوللاش يوللىغۇچىسى)، `rw.rs` (ئوقۇش-يېزىش يوللىنىشى)، `handshake.rs` (قول پۇختىلاش، يېڭىلاش ۋە يېپىش)، `split.rs` (`TlsSplit` ۋە ئوقۇش-يېزىش يېرىملىرى)، `sni.rs` (ئېشىپ بېرىدىغان ClientHello SNI نى كۆزىتىش ۋە پارچىلاپ تەھلىل قىلىش)، `ktls.rs` (يادروغا يۈكلەش)، `idle.rs` (`TlsState` ۋە قۇرۇش-بۆسۈش كىرىش نۇقتىلىرى) قىسىملىرىغا ئايرىلغان.
- `src/ktls.rs`: سانلىق مەلۇمات ئاچقۇچىنى `KtlsKey` غا ئايلاندۇرۇشنى پۈتۈنلەي Rust دا ئەمەلگە ئاشۇرىدۇ؛ يادروغا يۈكلەشنى ئىزدەش ۋە سوكتىغا ئورنىتىش `AsKtlsFd` يوللاش توختامىغا تەۋە، بۇ crate پلاتفورما باكىغا نام بەرمەيدۇ.
- `src/error.rs`: `TlsError` ۋە ئۇنىڭ `io::Error` غا ئايلاندۇرۇلۇشى؛ `Io` تۈرى `hio_trait::IoError` نى ئەسلى ھالىتىدە ساقلايدۇ.
- `examples/tls_echo.rs`: قول پۇختىلاش، قايتۇرۇپ يوللاش ۋە يېپىشنى تولۇق نامايان قىلىدۇ؛ `examples/sni_resolver.rs` SNI ئارقىلىق تەھلىل قىلىش قايتۇرۇش ئۇسۇلى بىلەن تەڭشەك تەمىنلەيدىغان قول پۇختىلاشنى نامايان قىلىدۇ.

## ئىشلىتىش ۋە ئارايۈز

مۇشېرى تەرەپ `TlsConnector::connect` نى، مۇلازىمەتچى تەرەپ `TlsAcceptor::accept` نى ئىشلىتىدۇ. ھەر ئىككىسى `TlsIo` نى ئەمەلگە ئاشۇرغان ھەر قانداق ئېقىمنى قوبۇل قىلىدۇ ۋە كۆپەيتىلىدۇ؛ قۇرۇلغاندا تەمىنلەنگەن `Rc<BufPool>` ھەر بىر ئېقىمنىڭ دېرىزىسىنى تەمىنلەيدۇ ۋە ئاساسىي بوفېر بىلەن بىر خىل 1 Hz قايتۇرۇش مېخانىزمىنى ئورتاق ئىشلىتىدۇ.

ئادەتتىكى قۇرۇلۇشتا `TlsIo`، `AsyncReadRentVec + AsyncWriteRentVec` بىلەن تەڭ قىممەت؛ Linux تا ۋە `ktls` قوزغىتىلغاندا، يەنە `AsKtlsFd` نىمۇ تەلەپ قىلىدۇ. `TlsStream::get_ref` ئاستىدىكى يوللاش قورالىنى قەرز ئالىدۇ.

گۇۋاھنامە SNI بىلەن ئۆزگەرگەندە `TlsAcceptor::accept_with_resolver` نى ئىشلىتىڭ. ئۇ تۇنجى ClientHello نى بۆلەكلەنگەن بوشلۇققا ئوقۇپ، خېرىدار تەمىنلەگەن ئاساس نامى بويىچە تەھلىل قىلىش قايتۇرۇشىنى كۈتىدۇ، ئاندىن ئوخشاش بوشلۇقنى قولىلىشىشقا تاپشۇرىدۇ؛ شۇڭا شىفر مەتىنىنى قايتا ئوقۇمايدۇ. قايتۇرۇش `None` قايتۇرسا، ئۇلىنىش `TlsError::NoCertificate` بىلەن تۈگەيتىلىدۇ.

تۆۋەندىكى مىسال `examples/sni_resolver.rs` غا ماس كېلىدۇ:

```rust
//! ! بىر تال تەقلىدىي TLS ئۇلىنىشىدىكى SNI ئارقىلىق مۇلازىمەتچى تەڭشەكلىرىنى تەھلىل قىلىش.
//!
//! ! گۇۋاھنامە جەريان ئىچىدە ھاسىل قىلىنىدۇ، تەھلىل قىلىش قايتۇرۇشى خېرىدار تەمىنلەگەن ئاساس نامىنى كۆرەلەيدۇ، مۇلازىمەتچى بىر قېتىم يۈك ئوقۇغاندىن كېيىن
//! ! ئۇلىنىشنى تۈگەتتىدۇ. پۈتكۈل جەريان بەلگىلىك خاراكتېرلىك ئىچكى ساقلىغۇچ ئارقا سۇپىسىدا يۈرگۈزۈلىدۇ.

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

/// ئۆز-ئۆزىگە ئىمزالانغان گۇۋاھنامىدە كۆرسىتىلگەن مۇلازىمەتچى نامى.
const SERVER_NAME: &str = "tenant.example.com";

/// خېرىدار ئەۋەتكەن بايتلار.
const PAYLOAD: &[u8] = b"ping";

/// ئوخشاش ئۆز-ئۆزىگە ئىمزالانغان گۇۋاھنامىنى ھاسىل قىلىدىغان خېرىدار ۋە مۇلازىمەتچى تەڭشەكلىرى.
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

`parse_client_hello_sni` بىرلا بۆلەك تەھلىللىگۈچىنى ئاشكارىلاپ، QUIC نىڭ `CRYPTO` ئېقىمى تەرىپىدىن قايتا ئىشلىتىلىدۇ: ClientHello نىڭ قولىلىشىش بەدىنى (بىر بايتلىق تىپ ۋە ئۈچ بايتلىق ئۇزۇنلۇقنى ھېسابقا ئالمىغاندا) كىرگۈزۈلۈپ، تۇنجى DNS نامى ئوقۇلىدۇ.

ئېسىلدە ساقلاش ئىستراتېگىيەسىگە چاقىرغۇچى مەسئۇل؛ [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) بۇ قىلىپ ئارقىلىق بىر يادرولۇق گۇۋاھنامە ئېسىلدە ساقلاشنى تەمىنلەيدۇ.

كېرنېلغا يۆتكەشنى قوزغاش ئۈچۈن، ئالدى بىلەن ئاچقۇچ ئېلىشنى ئېچىپ، ئاندىن Linux قۇرۇلۇشىدا `ktls` ئالاھىدىلىكىنى قوزغىتىش كېرەك:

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

## يادرو يۈك تاشلاش ھالىتى

`TlsStream::ktls_state()` بۇ ئۇلىنىشنىڭ قايسى باسقۇچقا يەتكەنلىكىنى بىلدۈرىدۇ، `is_ktls_offloaded()` بولسا `ktls_state() == KtlsState::Offloaded` بىلەن باراۋەر:

- `Unsupported`: ھازىرچە يەنىلا ئىشلەتكۈچى ھالىتىدىكى TLS؛ قۇراشتۇرۇشقا `ktls` كىرتمىگەن، يەتكۈزۈش يالىڭاچ دېسكرىپتورنى ئالالمىغان، يادرودا `tls` مودۇلى يوق ياكى ئىشلەتكۈچى ھالىتىدىكى ھالەت ماشىنىسى تېخى بوشاتىلمىغان خاتىرىلەرنى بېسىپ تۇرغان بولۇشى مۇمكىن؛
- `CipherUnsupported`: كېلىشىلگەن شىفىرلاش توپلىمىنىڭ يادرو خاتىرە فورماتى يوق؛ يادرو باشقا توپلاملارنى يۈك تاشلىيالىسىمۇ، بۇ ئۇلىنىش ئىشلەتكۈچى ھالىتىدە قالىدۇ؛
- `Offloaded`: يادرو خاتىرە مۇداپىئەسىنى قولىغا ئالدى، ئىشلەتكۈچى ھالىتىدىكى ھالەت ماشىنىسى ئاللىقاچان بوشاتىلدى؛
- `Failed`: ئاچقۇچ يەتكۈزۈش ئىشلەتكۈچى ھالىتىدىكى ھالەت ماشىنىسىنى ئېلىۋالغان، ئەمما ئورنىتىش مەغلۇپ بولدى؛ بۇ ئۇلىنىش بۇنىڭدىن كېيىن `ConnectionAborted` خاتالىقىنى كۆرسىتىدۇ.

`hio_trait::Cap::ktls` «قۇراشتۇرۇش ۋە بايقاش باسقۇچلىرىدا مەۋجۇتلۇق»نى تەسۋىرلەيدۇ، `KtlsState` بولسا «بۇ ئېقىمنىڭ ئەمەلىيەتتە قايسى باسقۇچقا يەتكەنلىكى»نى تەسۋىرلەيدۇ؛ ئىككىسىنى ئارىلاشتۇرۇپ ئىشلەتمەڭ. `USER_TLS_SIZE` بىر ئىشلەتكۈچى ھالىتىدىكى ئۇلىنىش ھالەت ماشىنىسىنىڭ بايت چەكى، `user_tls_size` بولسا بۇ ئېقىمنىڭ ھازىر ئىشلىتىۋاتقان مىقدارىنى قايتۇرىدۇ، يۈك تاشلانغاندىن كېيىن 0 بولىدۇ.

`ktls_version`، `ktls_cipher`، `ktls_key_of_secret` ۋە `ktls_key_of_raw` rustls نۇسخىسى، شىفىرلاش توپلىمى ۋە قاتناشما ئاچقۇچلىرىنىڭ kTLS ئىپادىسىگە ئايلاندۇرۇلۇشىنى ئاشكارىلايدۇ؛ ئۇلار پەقەت قۇرۇلما يان تەرەپتىكى ئورنىتىش پارامېتىرلىرىنى ھاسىل قىلىشقا ئىشلىتىلىدۇ.

rustls سەپلىمىسىگە `alpn_protocols` نى بەلگىلەگەندىن كېيىن، قول بەشىش تاماملانغاندا ماسلىشىش نەتىجىسىنى سورىغىلى بولىدۇ:

```rust
let proto = tls.alpn_protocol();
```

## ئوقۇش-يېزىشنى بۆلۈش

قول بەشىش تاماملانغاندىن كېيىن `TlsStream` نى ئىككى يېرىمغا بۆلۈپ، ئوقۇش ۋە يېزىشنى ئايرىم ئىلگىرىلەتكىلى بولىدۇ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` پەقەت بىر `FnOnce(S) -> (R, W)` نى قوبۇل قىلىدىغان بولغاچقا، TLS قەۋىتى مۇلۇم سوكتى تىپىغا تايانمايدۇ، يەتكۈزۈشنى بۆلۈشكە بولىدىغان ھەر قانداق ئېمىس تۈپرىك نورمال ئىشلىتىلىدۇ.

ئىككى يېرىم TLS ھالىتى ۋە ئىككى يۆنىلىشتىكى يەككە يادرولۇق قۇلۇپنى ئورتاقلىشىدۇ: شىفىرلەنگەن مەتننى ئوقۇش پەقەت ئوقۇش قۇلۇپىنى، خاتىرە يەتكۈزۈش پەقەت يېزىش قۇلۇپىنى ئىگىلەيدۇ، بىر تەرەپ تورنى كۈتىۋاتقاندا قارشى تەرەپ يەنىلا يەتكۈزەلەيدۇ. ھەر بىر يېرىم `is_ktls_offloaded`، `user_tls_size` ۋە `alpn_protocol` نى تەمىنلەيدۇ. بۆلۈنگەندىن كېيىنكى ALPN بىر بېيت بۇفرى ئارقىلىق جاۋاب بېرىلىدۇ، `h2`، `http/1.1` دىن باشقا پروتوكوللار پەقەت بۆلۈشتىن بۇرۇن `TlsStream` تەرىپىدىن دوكلات قىلىنىدۇ.

تۆۋەندىكى تولۇق ئىجرا قىلىشقا بولىدىغان مىسال `examples/tls_echo.rs` غا ماس كېلىدۇ:

```rust
//! ! TLS ئاڭلىغۇچىسى ۋە TLS خېرىدارى ئارقىلىق بىر قېتىملىق يۈكنى قايتۇرۇش.
//!
//! ! پىروگرامما بەلگىلىك خاراكتېرلىك ئىچكى ساقلىغۇچ ئارقا سۇپىسىدا يۈرگۈزۈلىدۇ: گۇۋاھنامە جەريان ئىچىدە ھاسىل قىلىنىدۇ، ئىككى تەرەپنىڭ قولىلىشىشىنى بىر يادرولۇق ئىجراچى
//! ! سوراپ ئالغا سۈرىدۇ؛ شۇڭا چاپلانغان يۈك ئۇزۇنلۇقى ھەرقانداق سۇپىدا ئوخشاش بولىدۇ.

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

/// ئۆز-ئۆزىگە ئىمزالانغان گۇۋاھنامىدە كۆرسىتىلگەن مۇلازىمەتچى نامى.
const SERVER_NAME: &str = "localhost";

/// خېرىدار ئەۋەتكەن ۋە قايتۇرۇلۇشىنى كۈتكەن بايت سانى.
const PAYLOAD_LEN: usize = 64 * 1024;

/// ئوخشاش ئۆز-ئۆزىگە ئىمزالانغان گۇۋاھنامىنى ھاسىل قىلىدىغان خېرىدار ۋە مۇلازىمەتچى تەڭشەكلىرى.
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
    // مۇلازىمەتچى بىر ئۇلىنىشنى قوبۇل قىلىپ، بىر قېتىم يۈك ئوقۇيدۇ ۋە ئۇنى ئوخشاش ھالدا قايتۇرىدۇ.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // خېرىدار ئالدى بىلەن تۈگەتتىدۇ؛ بۇنىڭدىن بۇرۇن قايتۇرۇلغان سانلىق مەلۇمات يەنىلا ئوقۇلىدۇ.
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

    // خېرىدارنىڭ تۈگەتكۈچ ئۇقتۇرۇشى مۇلازىمەتچىنىڭ ئوقۇشىنى تۈگىتىدۇ، مۇلازىمەتچى يەتكۈزۈشنى تۈگەتكۈچتىن بۇرۇن
    // ئۆزىنىڭ تۈگەتكۈچ ئۇقتۇرۇشىنى چىقىرىدۇ.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## ئىقتىدار باھالاش تەپسىلاتلىرى

${ ./bench/detail.md }
