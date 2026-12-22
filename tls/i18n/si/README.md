# hio_tls

hio හි TLS ස්ථරය. එය [rustls](https://docs.rs/rustls) හි බෆර් රහිත ස්ටේට් මැෂිනය කෙළින්ම පද්ධති-චලනය කරන අතර, ඕනෑම `AsyncReadRentVec + AsyncWriteRentVec` ස්ට්‍රීම් එකක් මත ක්‍රියා කරයි, සෑම සම්බන්ධතාවයකටම 16 KB ආදාන-ප්‍රතිදාන බෆර් ස්ථිරව රැස් කරන අවශ්‍යතාවය තවදුරටත් නොපවතී.

ප්‍රායෝගික ලියවුමක් බෆර් ඛාවාදය කොටසකට කියවූ පසු එතැනින්ම rustls ට සඟවා දේ; විග්‍රහ කළ සාමාන්‍ය ලිපිය ක්‍රියාකරුවාගේ බෆරයට සෘජුව ලියයි; කොටසක් භාවිතයෙන් අවසන් වූ විත්තියෙන්ම ඛාවාදයට පරක්කු කරයි. නිවෙන හඳින ලිපි සම්බන්ධතාවයන් ඕනෑම බෆර් කොටසක් නොගන්නා අතර, භාවිතාකරු-ස්ථිතිය ස්ථිති යන්ත්‍රය සඟුරු 1.2 KB කි.

මෙම විශේෂාංගය පෙරනිමියෙන් සක්‍රිය නොවේ. Linux හි `ktls` සක්‍රිය කළ පසු, හැන්ඩ්ෂේක් එක සම්පූර්ණ වූ සැණින් ආදාන-ප්‍රතිදාන යතුරු කර්නලයට භාර දේ: රෙකෝර්ඩ් ආරක්ෂාව සොකට් එකට මාරු වන අතර, යූසර්-ස්පේස් TLS මතකය 0 දක්වා පහත වැටේ, `send_file` වැනි ශූන්‍ය-පිටපත් යවන්නන්ට ක්‍රිප්ටෝ කළ සම්බන්ධතාවය කෙළින්ම භාවිත කළ හැක. `ktls_compiled()` කර්නලය පරීක්ෂා නොකර, වර්තමාන build එකට මෙම හැකියාව ඇත්දැයි නිර්මාණ-කාලීනව වාර්තා කරයි.

## කාර්යසාධන ඇගයීම

${ ./bench.md }

## ප්‍රධාන විශේෂාංග

- බෆර් රහිත ස්ථිති යන්ත්‍රය: සම්බන්ධතාවය rustls ආන්තරික ඒකකය සහ යතුරු වගුව පමණක් තබා ගනී, වර්ධනය විය හැකි රේකා ද්වි-බෆර් නැත.
- නිවෙන ශූන්‍ය භාවිතය: ප්‍රායෝගික ලියවුම් ඉවුසම (`rx_buf`) සහ තාවකාලික සාමාන්‍ය ලිපිය (`PlainBuf`) ස්වායත්ත ඉල්ලුම්-පද්ධතියෙන් ලබන කොටස් දෙකකි, ඒවා හිස් වූ විට හෝ නිවෙන විට අපහරාරුවෙන්ම `BufPool` ට පරක්කු කරයි, `live_block_cnt` 0 ට හැරෙයි; ප්‍රායෝගික ලියවුම් ඉවුසම 4 KB ක් සිට ඉල්ලුම්-පද්ධතියෙන් වර්ධනය වේ.
- රෙකෝර්ඩ් මට්ටමේ ස්ට්‍රීම් ආකාරයේ කියවීම සහ ලිවීම: එක් වරක් කියවීමේදී එක් රෙකෝර්ඩයක් පමණක් සැකසේ; විශාල බફර්වලින් ලිවීමේදී එය ස්වයංක්‍රීයව රෙකෝර්ඩ් කිහිපයකට බෙදා, එක් කැල් එකක් ඇතුළත උපරිමයෙන් 64 KB දක්වා සමූහගතව යවයි. සමූහගත සංකේතිත දත්ත එක් පූල් බ්ලොක් එකක් ලෙස එක් `write_all` කැල් එකකින් ලිවෙන අතර, කුඩා බફර්වල ඉතිරි වූ අසංකේතිත දත්ත ඊළඟ කියවීම දක්වා තාවකාලිකව ගබඩා කෙරේ; තාවකාලික ගබඩා කවුළුවද පිරුණු විට, rustls තුළ දැනටමත් විසංකේතනය කර ඇති රෙකෝර්ඩ් ද ඊළඟ කියවීම දක්වාම රඳවාගන්නා අතර, සම්ප්‍රේෂණය සඳහා බලා නොසිටී.
- පැහැදිලි අර්ධ-වසන: භාවිතාකරු-ස්ථිතිය මාර්ගයේ `shutdown` ට ප්‍රථමයෙන් `close_notify` ප්‍රේෂණය කර ඊළඟට පහත-ස්තර ලිවීම දිශාව වසයි; සමාලෝචක අන්තය වසා ගත් පසු කියවීම 0 ආපසු ලබා දේ, ඉරුම් කිරීමේදී `UnexpectedEof` දැනුම් දේ.
- කර්නල් offload: `ktls` විශේෂාංගය යටතේ ස්ථානාන්තරණයේ `AsKtlsFd` විසින් `ktls_supported()` සහ raw descriptor වාර්තා කරයි; හැන්ඩ්ෂේක් සම්පූර්ණ වී ඉතිරි දත්ත නොමැති විට යතුරු driver එකේ `install_ktls` වෙත භාර දී, driver මඟින් kTLS ස්ථාපනය කරයි. ස්ථානාන්තරණය හෝ කර්නලය සහාය නොදක්වන්නේ නම්, යූසර්-ස්පේස් තුළ සුමටව පවතී. මෙම crate `hio_linux_sys` මත කෙළින්ම රඳා නොපවතී.
- pass-through සහ ශූන්‍ය coupling: `TlsStream` විසින් `AsDriverSock` පුරෝගාමී කරන අතර, `hio_fs::send_file` කෙළින්ම TLS ස්ට්‍රීම් එකකට ලිවිය හැක; මෙම crate නිෂ්ක්‍රිය batch listen විශේෂාංගයට කෙළින්ම coupled නොවන අතර, කැඳවුම්කරුට නිෂ්ක්‍රිය වූ විට `into_parts` / `from_parts` මඟින් යටත් `TcpStream` සහ `TlsState` ආපසු ලබාගෙන `hio_tcp::idle::IdleTcpSet` වෙත පරිපාලනයට භාර දිය හැක.
- ALPN සාකච්ඡාව: `alpn_protocol` හැන්ඩ්ෂේකයේ තෝරාගත් application protocol ආපසු ලබා දේ; අකුරු 16ක compact storage එක common protocols සහ අකුරු 14 ඉක්මවන්නාට නොවන custom protocols අන්තර්ගත කරයි, ඊට දිගු protocols ස්වයංක්‍රීයව thin-box storage වෙත ආපසු යයි, `TlsStream`, `TlsSplit` සහ `TlsState` කර්නල් offload ට පසුව ද සම්පූර්ණයෙන්ම පවතී.
- දෝෂ නිරවද්‍යතාව: `TlsError::Io` කෙළින්ම `hio_trait::IoError` රැගෙන යයි; යටත් දෝෂ වර්ග සහ original codes `io::Error` වෙත map කිරීමේදී අහිමි නොවන අතර, පරිවර්තනයේදී allocation එකක් සිදු නොවේ.
- full-duplex split: `into_split_with` කැඳවුම්කරු සපයන closure අනුව සම්බන්ධතාවය `TlsReadHalf` සහ `TlsWriteHalf` බවට බෙදයි; දෙකම `TlsSplit<R, W>` වෙත dereference වන අතර එකම TLS තත්ත්වය බෙදාගනී, සෑම දිශාවකටම single-core lock එකක්, read සහ write එකවර ඉදිරියට යා හැක. `TlsSplit` විසින් `is_ktls_offloaded`, `user_tls_size` සහ `alpn_protocol` සපයයි.

## කර්නල් වෙන් කිරීමෙන් පසු අර්ථ දැක්වීම

රේකා ආරක්ෂණය කර්නලයට සම්ප්‍රේෂණය කළ පසු, භාවිතාකරු-ස්ථිතිය ඕනෑම TLS රේකාවක් විග්‍රහ කර නොයන අතර, එමඟින් වෙනසු තුනක් ඇති වේ:

- Linux kTLS මාර්ගය byte 2ක TLS `close_notify` alert හඳුනාගෙන consume කරයි; ප්‍රතිවාදියාගේ සාමාන්‍ය close එකෙන් ඇති වන `EIO` EOF `Ok(0)` බවට පැහැදිලිව resolve කරන අතර අනෙකුත් සැබෑ `EIO` රඳවා ගනී; සැකසුම් නොකළ අනෙකුත් control records (TLS 1.3 හි `NewSessionTicket` වැනි) තවමත් `EIO` මඟින් expose වේ, offload ට පසු server එකකට ප්‍රතිවාදියා සාමාන්‍ය `recv`/`read` මඟින් කියවන්නේ නම් `send_tls13_tickets = 0` ලෙස සකස් කළ යුතුය.
- කර්නල් සක්‍රීයව `close_notify` ප්‍රේෂණය කළ නොහැක, වෙන් කිරීමෙන් පසු `shutdown` TCP අර්ධ-වසන පමණක් සිදු කරයි.
- KeyUpdate සහ session ticket cache යූසර්-ස්පේස් state machine සමඟ එකවර free වේ. කර්නලය records decrypt කරන බැවින් KeyUpdate, NewSessionTicket යූසර්-ස්පේස් වෙත ආපසු නොඑන අතර, kTLS තුළ නව යතුරු ස්ථාපනය කිරීමේ interface එකක් ද නැත; එබැවින් offload ට පසු සම්බන්ධතාව KeyUpdate අනුගමනය නොකරන අතර, cipher suite රහස්‍යතා උපරිමය ද නිරීක්ෂණය නොකරයි; දිගුකාලීන සම්බන්ධතා එම උපරිමයට ළඟා වීමට පෙර තමන්ම rebuild කර ගත යුතුය, නැතහොත් යූසර්-ස්පේස් TLS තුළම තබා ගත යුතුය.

## ගොනු සැකැස්ම

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` සහ `KtlsState`. වගකීම් අනුව `connector.rs` (client සහ server entries), `state.rs` (state machine සහ record window), `record/` (record encryption/decryption: `mod.rs` dispatch, `decrypt.rs` decryption, `encrypt.rs` encryption), `drive.rs` (transport driver), `rw.rs` (read/write transport), `handshake.rs` (handshake, refresh සහ close), `split.rs` (`TlsSplit` සහ read/write halves), `sni.rs` (incremental ClientHello SNI sniffing සහ slice parser), `ktls.rs` (kernel offload), `idle.rs` (`TlsState` සහ disassemble/assemble entries) ලෙස බෙදා ඇත.
- `src/ktls.rs`: traffic keys `KtlsKey` වෙත pure Rust transformation; offload detection සහ socket installation `AsKtlsFd` transport contract හි ආවර්ජනය, මෙම crate platform package එකකට නමක් නොදෙයි.
- `src/error.rs`: `TlsError` සහ `io::Error` වෙත mapping; `Io` variant `hio_trait::IoError` කිසිදු වෙනස්කමක් නොකර සුරකීය.
- `examples/tls_echo.rs`: handshake, echo සහ close පෙන්වන සම්පූර්ණ demo; `examples/sni_resolver.rs`: SNI resolve callback මඟින් configuration සපයන handshake එකක් පෙන්වයි.

## භාවිතය සහ interface

client සඳහා `TlsConnector::connect`, server සඳහා `TlsAcceptor::accept` භාවිත කරයි. දෙකටම `TlsIo` implement කරන ඕනෑම stream එකක් පිළිගනී, දෙකම clone කළ හැක; construction විට සපයන `Rc<BufPool>` සෑම stream එකකටම window සපයන අතර, core buffers සමඟ එකම 1 Hz reclaim cycle බෙදාගනී.

`TlsIo` සාමාන්‍ය build එකකදී `AsyncReadRentVec + AsyncWriteRentVec` සමඟ equivalent වේ; Linux හි `ktls` සක්‍රිය කර ඇත්නම් `AsKtlsFd` ද අවශ්‍ය වේ. `TlsStream::get_ref` යටත් transport එක borrow කරයි.

සහතික SNI අනුව වෙනස් වන විට `TlsAcceptor::accept_with_resolver` භාවිතා කරන්න. එය පළමු ClientHello කියවා පූල්-බ්ලොක් එකකට ගෙන යයි, පාරිභෝගිකයා සපයන හෝස්ට් නාමයෙන් විභේදන ඡලකය බලා සිටී, ඉන්පසු එම බ්ලොක් එකම හැන්ඩ්ෂේක් සඳහා භාර දෙයි; එබැවින් සංකේතිත දත්ත නැවත කියවීමක් සිදු නොවේ. ඡලකය `None` ආපසු ලබා දෙන විට සම්බන්ධතාව `TlsError::NoCertificate` මඟින් අවසන් කෙරේ.

පහත නිදර්ශනය `examples/sni_resolver.rs` ට අනුරූප වේ:

```rust
//! අනුකරණය කළ TLS සම්බන්ධතාවක SNI වෙතින් සේවාදායක වින්යාසය විභේදනය කරයි.
//!
//! සහතිකය ක්‍රියාවලිය තුළ ජනනය කෙරෙන අතර, විභේදන ඡලකයට පාරිභෝගිකයා සපයන හෝස්ට් නාමය දැකගත හැකිය; සේවාදායකය පාර්ශ්වයක් කියවා
//! සම්බන්ධතාව වසයි. මුළු ක්‍රියාවලියම නියත මතක පසුබිමක සිදු වේ.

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

/// ස්වයං-අත්සන් කළ සහතිකයේ අඩංගු සේවාදායක නාමය.
const SERVER_NAME: &str = "tenant.example.com";

/// පාරිභෝගිකයා යවන බයිට්.
const PAYLOAD: &[u8] = b"ping";

/// එකම ස්වයං-අත්සන් කළ සහතිකය සඳහා පාරිභෝගික සහ සේවාදායක වින්යාස ගොඩනඟයි.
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

`parse_client_hello_sni` විසින් එකම ස්ලයිස් විභේදකය හෙළි කරන අතර, එය QUIC හි `CRYPTO` ප්‍රවාහය නැවත භාවිතා කළ හැකිය: ClientHello හැන්ඩ්ෂේක් ශරීරය (එක් බයිට් වර්ගය සහ තුන් බයිට් දිග ඇතුළත් නොවන) ඇතුළත් කර, පළමු DNS නාමය කියවාගනී.

කැෂ් උපායමාර්ගය කැඳවුම්කරුගේ වගකීම වන අතර, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) මෙම හූක් එක මත එක-කෝර් සහතික කැෂ් එකක් සපයයි.

කර්නල් වෙන් කිරීම ආරම්භ කිරීමට, ප්‍රථමයෙන් යතුරු ඉවත් කිරීම විවෘත කර, ඊළඟට Linux ගොඩවැඩීමේදී `ktls` විශේෂතාවය ආරම්භ කරන්න:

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

## කර්නල් අවුන්ලෝඩ් තත්ත්වය

`TlsStream::ktls_state()` මඟින් මෙම සම්බන්ධතාව කුමන අදියරකට ළඟා වී ඇත්ද යනු දක්වයි; `is_ktls_offloaded()` යනු `ktls_state() == KtlsState::Offloaded` ට සමාන වේ:

- `Unsupported`: වර්තමානයේ තවමත් පරිශීලක-අවස්ථා TLS එකකි—නිර්මාණයේ `ktls` නැත, ප්‍රවාහයට නිරාවරණය-කළ විස්තරකයක් ලැබී නැත, කර්නලයේ `tls` මොඩියුලය නැත, හෝ පරිශීලක-අවස්ථා යාන්ත්‍රණය තවමත් ඉවත් නොකළ පටුන් තබාගෙන සිටී;
- `CipherUnsupported`: සම්මත වූ සිපර් සුට් එකට කර්නල් පටුන් ආකෘතියක් නැත; කර්නලයට වෙනත් සුට් අවුන්ලෝඩ් කළ හැකි වුවත්, පරිශීලක-අවස්ථාවේම රඳී;
- `Offloaded`: කර්නලය පටුන් ආරක්ෂාව භාරගෙන ඇති අතර පරිශීලක-අවස්ථා යාන්ත්‍රණය මුදාහැර ඇත;
- `Failed`: යතුරු හුවමාරුව පරිශීලක-අවස්ථා යාන්ත්‍රණය භාරගෙන ඇති නමුත් ස්ථාපනය අසාර්ථක වී ඇත; මෙයින් පසු සම්බන්ධතාව `ConnectionAborted` දෝෂයක් ලෙස වාර්තා වේ.

`hio_trait::Cap::ktls` විසින් "සංකලන-කාලීන සහ අනාවරණ-කාලීන භාවිතා කළ හැකි බව" විස්තර කරන අතර, `KtlsState` විසින් "මෙම ප්‍රවාහය සැබවින්ම ළඟා වී ඇති අදියර" විස්තර කරයි; මේ දෙක එකට භාවිතා නොකරන්න. `USER_TLS_SIZE` යනු පරිශීලක-අවස්ථා සම්බන්ධතා යාන්ත්‍රණයක බයිට් උපරිමය වන අතර, `user_tls_size` මඟින් එම ප්‍රවාහයේ වර්තමාන භාවිතය ආපසු ලබා දෙයි; අවුන්ලෝඩ් කළ පසු එය 0 වේ.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` සහ `ktls_key_of_raw` යනු rustls සංස්කරණය, සිපර් සුට් සහ ට්‍රැෆික් යතුරු kTLS නිරූපණයට පරිවර්තනය කිරීම හෙළි කරයි; ඒවා භාවිතා කරන්නේ ධාවක පැත්තේ ස්ථාපන පරාමිති සකස් කරන විට පමණි.

rustls සැකසුමේ `alpn_protocols` සැකසූ පසු, අත් අමුණීම අවසන් වූ විට ප්‍රතික්ෂේපණ ප්‍රතිචයතා විභාග කළ හැක:

```rust
let proto = tls.alpn_protocol();
```

## කියවීම/ලිවීම ඉරුම්

අත් අමුණීම සම්පූර්ණ වූ පසු `TlsStream` ඉරුම් දෙකකට බෙදිය හැක, කියවීම සහ ලිවීම වෙන වෙනම ඉදිරියට යැවීමට:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` එක් `FnOnce(S) -> (R, W)` පමණක් ලැබ ගනී, එමඟින් TLS තට්ටුව නිශ්චිත සොකට් පැයමට අවහම නොවේ, සම්ප්‍රේෂණය ඉරුම් කළ හැකි ඕනෑම සංවෘත ශ්‍රිතයක් භාවිතා කළ හැක.

ඉරුම් දෙකම TLS ආන්තරික ඒකකය සහ දිශා දෙකේ එක-කේරූ ගේට් බෙදාගනී: ප්‍රායෝගික ලියවුම් කියවීම කියවුම් ගේටය පමණක් භාවිතා කරයි, රේකා ප්‍රේෂණය ලිවුම් ගේටය පමණක් භාවිතා කරයි, එක් අන්තයක් ජාලයෙන් රැරීමේදී අනිත් අන්තය සෙන්ඩ් කළ හැක. ඉරුම් එක එකකට `is_ktls_offloaded`, `user_tls_size` සහ `alpn_protocol` ලබා දේ. ඉරුම් කිරීමෙන් පසු ALPN එක් බයිට තොගගත මගින් ප්‍රතිචාර දක්වයි, `h2`, `http/1.1` වෙනත් ප්‍රථම වේදිකා ඉරුම් කිරීමට පෙර `TlsStream` පමණක් වාර්තා කරයි.

පහත සම්පූර්ණ ක්‍රියාත්මක විය හැකි ඉදිරිපත් කිරීම `examples/tls_echo.rs` සමඟ අනුරූපයි:

```rust
//! TLS ශ්‍රවකයෙකු සහ TLS පාරිභෝගිකයෙකු මඟින් පාර්ශ්වයක් ප්‍රතිචාරයෙන් ආපසු යවයි.
//!
//! වැඩසටහන නියත මතක පසුබිමක ක්‍රියා කරයි: සහතිකය ක්‍රියාවලිය තුළ ජනනය කෙරෙන අතර, දෙපැත්තේම හැන්ඩ්ෂේක් එක එක-කෝර් ක්‍රියාකරුවකු
//! විසින් පරීක්ෂා කරමින් ඉදිරියට ගෙන යනු ලැබේ; එබැවින් මුද්‍රණය කරන පාර්ශ්වයේ දිග සෑම වේදිකාවකම ස්ථිර වේ.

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

/// ස්වයං-අත්සන් කළ සහතිකයේ අඩංගු සේවාදායක නාමය.
const SERVER_NAME: &str = "localhost";

/// පාරිභෝගිකයා යවා ප්‍රතිචාරයෙන් ආපසු ලැබීමට අපේක්ෂා කරන බයිට් සංඛ්‍යාව.
const PAYLOAD_LEN: usize = 64 * 1024;

/// එකම ස්වයං-අත්සන් කළ සහතිකය සඳහා පාරිභෝගික සහ සේවාදායක වින්යාස ගොඩනඟයි.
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
    // සේවාදායකය සම්බන්ධතාවක් පිළිගෙන, පාර්ශ්වයක් කියවා එය එලෙසම ආපසු යවයි.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // පාරිභෝගිකයා පළමුව වසයි; ඊට පෙර ප්‍රතිචාර දත්ත තවමත් කියවාගත හැකිය.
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

    // පාරිභෝගිකයාගේ වැසීමේ දැනුම්දීම සේවාදායකයේ කියවීම අවසන් කරයි; සේවාදායකය ප්‍රවාහය වැසීමට පෙර
    // තමන්ගේම වැසීමේ දැනුම්දීම යවයි.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## කාර්යසාධන ඇගයීම් විස්තර

${ ./bench/detail.md }
