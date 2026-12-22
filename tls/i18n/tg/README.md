# hio_tls

Қабати TLS-и hio. Он мустақиман машинаи ҳолати бебуферии [rustls](https://docs.rs/rustls)-ро идора мекунад ва дар болои ҳар гуна ҷараёни `AsyncReadRentVec + AsyncWriteRentVec` кор мекунад; дигар барои ҳар пайвастшавӣ буфери

Матни шифоршуда ба як блоки пули буфферҳо мебарояд ва дар ҷой ба rustls супорда мешавад; матни равшани декодшуда бевосита ба буффери даъномаанда навишта мешавад; блок, баъди истифодаи пурра, фавран ба пул бармегардад. Пайвастҳои ором бо нигоҳдошт ҳеҷ блоки буфферро ишғол намекунанд; ҳаҷми ҳолати машинаи фазои корбар тақрибан 1.2 KB аст.

Ин имконият дар ҳолати пешфарз фаъол нест. Пас аз фаъол кардани `ktls` дар Linux, ҳамин ки дастдиҳӣ анҷом ёфт, калидҳои қабул ва фиристодан ба ҳаста супурда мешаванд: муҳофизати сабтҳо ба сокет интиқол дода мешавад, хотираи TLS дар ҳолати корбарӣ ба 0 коҳиш меёбад ва фиристогарони бекопия, аз қабили `send_file`, метавонанд мустақиман ба пайвастагии шифршуда амал кунанд. `ktls_compiled()` дар давраи компилатсия хабар медиҳад, ки сохтори кунунӣ ин қобилиятро дорад ё не, ва ҳастаро санҷиш намекунад.

## Арзёбии иҷро

${ ./bench.md }

## Хусусиятҳои асосӣ

- Машинаи ҳолати бебуферӣ: пайваст танҳо ҳолат ва ҷадвали калидҳои rustls-ро нигоҳ медорад ва ду буффери сабдҳои васеъшаванда надорад.
- Ишғоли сифрӣ дар ҳолати ором: растроки матни шифоршуда (`rx_buf`) ва матни равшани муваққатӣ (`PlainBuf`) ду блоки мустақили талаботӣ мебошанд; ҳар яке, ҳангози холӣ ё озод шудан, фавран ба `BufPool` бармегардад ва `live_block_cnt` ба 0 бармегардад; растроки матни шифоршуда аз 4 KB вобаста ба талабот афзуда меравад.
- Хондану навишти ҷараёнии сатҳи сабт: ҳар дафъа як сабт хонда ва коркард мешавад; навишт бо буфери калон худкор ба чанд сабт ҷудо шуда, дар дохили як дафъаи такрорӣ ба таври гурӯҳӣ бо ҳаҷми ҳадди аксар 64 KB фиристода мешавад. Матни махфии гурӯҳшуда ҳамчун як блоки захирашаванда бо як дафъаи `write_all` навишта мешавад; матни оддии боқимонда аз буфери хурд то хондани навбатӣ нигоҳ дошта мешавад. Вақте ки тирезаи нигоҳдорӣ низ пур мешавад, сабтҳои аллакай decryption-шуда дар дохили rustls низ то хондани навбатӣ нигоҳ дошта мешаванд ва ба интизориҳои интиқол гузаронда намешаванд.
- Нимвастабудани тоза: `shutdown`-и роҳи фазои корбар аввал `close_notify` мефиравонад, сипас ҷонири навиштани заминаиро мебандад; баъди пӯшидани тарафи дигар қироат 0-ро бармегардонад, қатъшавӣ бо `UnexpectedEof` иттилоъ дода мешавад.
- Бардоштани бор аз ҳаста: дар доираи имконияти `ktls`, `AsKtlsFd`-и интиқоли ҳодиса `ktls_supported()` ва дескриптори одиро хабар медиҳад; пас аз анҷоми дастдиҳӣ ва набудани маълумоти боқимонда, калид ба `install_ktls`-и драйвер супурда шуда, kTLS тавассути драйвер насб мешавад. Агар интиқол ё ҳаста дастгирӣ накунад, пайвастагӣ бе ихтилол дар ҳолати корбарӣ мемонад. Ин crate мустақиман ба `hio_linux_sys` вобаста нест.
- Интиқоли шаффоф ва вобастагии сифрӣ: `TlsStream` `AsDriverSock`-ро мегузаронад, `hio_fs::send_file` метавонад мустақиман ба ҷараёни TLS нависад; ин crate ба имконияти назорати гурӯҳбандии ҳолати бефаъолия мустақиман вобаста нест, даъваткунанда метавонад ҳангоми бефаъолия тавассути `into_parts` / `from_parts` `TcpStream` ва `TlsState`-и поёниро барқарор карда, ба `hio_tcp::idle::IdleTcpSet` супорад.
- Мувофиқасозии ALPN: `alpn_protocol` протоколи татбиқии дар давраи дастдиҳӣ интихобшударо бармегардонад; захираи зичи 16-байта протоколҳои маъмул ва муайянкунидаи то 14 байтро дар дохили худ ҷойгир мекунад, протоколҳои аз ҳад тӯлонӣ худкор ба захираи сабук интиқол меёбанд; `TlsStream`, `TlsSplit` ва `TlsState` пас аз бардоштани бор аз ҳаста низ пурра нигоҳ дошта мешаванд.
- Сафедии хатоҳо: `TlsError::Io` мустақиман `hio_trait::IoError`-ро дар бар мегирад; навъи хатои поёнӣ ва коди аслӣ ҳангоми мувофиқасозӣ ба `io::Error` гум намешаванд, табдил захира ҷудо намекунад.
- Тақсимоти дуҷониба: `into_split_with` пайвастагиро мутобиқи функсияи бастаи аз ҷониби даъваткунанда пешниҳодшуда ба `TlsReadHalf` ва `TlsWriteHalf` тақсим мекунад; ҳарду ба `TlsSplit<R, W>` ишора мекунанд, як ҳолати TLS-ро ба иштирок мегиранд, барои ҳар самт як дарвозаи якядрӣ доранд, бинобар ин хондан ва навиштан метавонанд ҳамзамон пеш рафт кунанд. `TlsSplit` `is_ktls_offloaded`, `user_tls_size` ва `alpn_protocol`-ро пешниҳод мекунад.

## Маъно пас аз гузарондан ба ядро

Пас аз супоридани ҳимояи сабдҳо ба ядро, фазои корбар дигар ҳеҷ сабди TLS-ро таҳлил намекунад; аз ин се фарқ пайдо мешавад:

- Роҳи Linux kTLS огоҳии 2-байтаи TLS `close_notify`-ро мешиносад ва коркард мекунад; `EIO`-и ба вуҷудомада аз пӯшидани муқаррарии тарафи дигарро то EOF `Ok(0)` тоза табдил медиҳад ва дигар `EIO`-ҳои воқеиро нигоҳ медорад; сабтҳои идоракунандаи дигари коркарднашуда (масалан, `NewSessionTicket` дар TLS 1.3) ҳанӯз ҳам тавассути `EIO` ошкор карда мешаванд; агар дар сервери бораш бардошташуда тарафи дигар барои хондан `recv`/`read`-и одиро истифода барад, бояд `send_tls13_tickets = 0` муқаррар карда шавад.
- Ядро наметавонад `close_notify`-ро фаъол фиравонад; `shutdown` пас аз гузарондан танҳо нимвастабудани TCP-ро иҷро мекунад.
- `KeyUpdate` ва кэши тикетҳои нишаста ҳамроҳи машинаи ҳолатии ҳолати корбарӣ озод карда мешаванд. Ҳаста сабтҳоро мешиканад, `KeyUpdate` ва `NewSessionTicket` ба ҳолати корбарӣ барнамегарданд ва kTLS интерфейси насби калиди нав надорад, бинобар ин пайвастагии пас аз бардоштани бор `KeyUpdate`-ро пайгирӣ намекунад ва ҳадди махфияти маҷмӯаи шифрнигаро низ назорат намекунад; пайвастагиҳои дарозмуддат бояд пеш аз расидан ба ин ҳад худашон аз нав сохта шаванд ё дар TLS-и ҳолати корбарӣ нигоҳ дошта шаванд.

## Тартиби файлҳо

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ва `KtlsState`. Мувофиқи вазифаҳо ба `connector.rs` (даромадгоҳҳои муштарӣ ва серверӣ), `state.rs` (машинаи ҳолат ва тирезаи сабтҳо), `record/` (шифру шиканӣи сабтҳо: `mod.rs` тақсим мекунад, `decrypt.rs` мешиканад, `encrypt.rs` шифр мекунад), `drive.rs` (драйвери интиқол), `rw.rs` (интиқоли хондану навиштан), `handshake.rs` (дастдиҳӣ, навсозӣ ва пӯшидан), `split.rs` (`TlsSplit` ва нимҷараёнҳои хондану навиштан), `sni.rs` (мушоҳидаи иловагии ClientHello SNI ва таҳлилгари порчаҳо), `ktls.rs` (бардоштани бор аз ҳаста) ва `idle.rs` (даромадгоҳҳои `TlsState` ва ҷудокунии он) ҷудо шудаанд.
- `src/ktls.rs`: табдили софи Rust аз калиди трафик ба `KtlsKey`; санҷиши бардоштани бор ва насб кардани сокет ба шартномаи интиқоли `AsKtlsFd` тааллуқ дорад, ин crate барои бастаи платформа номгузорӣ намекунад.
- `src/error.rs`: `TlsError` ва мувофиқасозӣ ба `io::Error`; варианти `Io` `hio_trait::IoError`-ро бе тағйир нигоҳ медорад.
- `examples/tls_echo.rs`: намоиши пурраи дастдиҳӣ, бозпасдиҳӣ ва пӯшидан; `examples/sni_resolver.rs`: намоиши дастдиҳие, ки конфигуратсияро тавассути пахши баргардонандаи таҳлили SNI таъмин мекунад.

## Истифода ва интерфейсҳо

Муштарӣ аз `TlsConnector::connect` ва сервер аз `TlsAcceptor::accept` истифода мекунад. Ҳарду ҳар гуна ҷараёни татбиқкунандаи `TlsIo`-ро қабул карда, клон карданашон мумкин аст; `Rc<BufPool>`-и ҳангоми сохтан супурдашуда барои ҳар ҷараён тиреза фароҳам меорад ва бо буфери асосӣ як маҷмӯаи истирдоди 1 Hz-ро ба иштирок мегирад.

`TlsIo` дар сохтори одӣ ба `AsyncReadRentVec + AsyncWriteRentVec` баробар аст; дар Linux ҳангоми фаъол будани `ktls` инчунин `AsKtlsFd` талаб мешавад. `TlsStream::get_ref` интиқоли поёниро ба истифода мегирад.

Ҳангоми тағйир ёфтани сертификат мувофиқи SNI аз `TlsAcceptor::accept_with_resolver` истифода шудан мумкин аст. Он аввалин ClientHello-ро ба блоки пулӣ мехонад, бо номи ҳосте, ки муштарӣ пешниҳод кардааст, ба ҷавоби таҷзия интизорӣ мекунад, баъдан ҳамон блокро ба дастдод мебахшад, бинобар ин маълумоти шифршуда дубора хонда намешавад. Агар ҷавоб `None` баргардонад, пайваст бо `TlsError::NoCertificate` қатъ карда мешавад.

Намунаи зер ба `examples/sni_resolver.rs` мувофиқат мекунад:

```rust
//! Таҷзияи SNI аз як пайвастии TLS-и тақлидшуда барои муайян кардани танзимоти сервер.
//!
//! Сертификат дар дохили раванд тавлид мешавад, ҷавоби таҷзия номи ҳостеро, ки муштарӣ пешниҳод кардааст, мебинад, сервер пас аз хондани як порчаи маълумот
//! пайвастиро мебандад. Ҳамаи раванд дар бэкэнди детерминатсионии хотира иҷро мешавад.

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

/// Номи сервере, ки сертификати худимзадор дорад.
const SERVER_NAME: &str = "tenant.example.com";

/// Байтҳое, ки муштарӣ мефиристад.
const PAYLOAD: &[u8] = b"ping";

/// Танзимоти муштарӣ ва сервер барои тавлиди як сертификати худимзадор.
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

`parse_client_hello_sni` таҷзиягари якхелаи слайсро барои истифодаи такрорӣ аз ҷониби ҷараёни `CRYPTO`-и QUIC ошкор мекунад: ба он бадани дастдоди ClientHello (бе як байти навъ ва се байти дарозӣ) дода шуда, аввалин номи DNS хонда мешавад.

Стратегияи кэширо тарафи даъваткунанда ба уҳда дорад; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) дар болои ин ҷойгоҳ кэши сертификати якмеҳвариро пешниҳод мекунад.

Барои фаъол кардани гузарондан ба ядро, аввал истихроҷи калидро кушоед, сипас дар сохтори Linux хусусияти `ktls`-ро фаъол кунед:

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

## Ҳолати боргузории карна

`TlsStream::ktls_state()` нишон медиҳад, ки пайвастӣ то кадом марҳила расидааст; `is_ktls_offloaded()` ба `ktls_state() == KtlsState::Offloaded` баробар аст:

- `Unsupported`: ҳоло ҳам TLS дар сатҳи корбарӣ аст — дар сохтмон `ktls` вуҷуд надорад, интиқол дескриптори холисро гирифта наметавонад, карна модули `tls` надорад ё механикаи сатҳи корбарӣ ҳанӯз сабтҳои холӣнашударо нигоҳ медорад;
- `CipherUnsupported`: маҷмӯаи шифрбандии мувофиқашуда формати сабти карнаро надорад; ҳатто агар карна маҷмӯаҳои дигарро боргузорӣ карда тавонад ҳам, пайвастӣ дар сатҳи корбарӣ мемонад;
- `Offloaded`: карна муҳофизати сабтҳоро ба уҳда гирифтааст ва механикаи сатҳи корбарӣ аллакай озод шудааст;
- `Failed`: интиқоли калид механикаи сатҳи корбариро гирифтааст, аммо насб ноком шудааст; аз ин лаҳза пайвастӣ бо хатои `ConnectionAborted` анҷом меёбад.

`hio_trait::Cap::ktls` «дастрасии дар давоми таркиб ва кашф»-ро тавсиф мекунад, дар ҳоле ки `KtlsState` «марҳилаи воқеии ҷараён»-ро нишон медиҳад; ин дуро омехта накунед. `USER_TLS_SIZE` ҳадди болоии байти механикаи ҳолати пайвастии сатҳи корбарӣ аст; `user_tls_size` ҳаҷми ишғолкардаи ҷараёни ҷориро бармегардонад, ки пас аз боргузорӣ ба 0 баробар мешавад.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ва `ktls_key_of_raw` табдили версияи rustls, маҷмӯаи шифрбандӣ ва калидҳои трафикро ба намуди kTLS ошкор мекунанд; онҳо танҳо ҳангоми ташкил кардани параметрҳои насб дар тарафи драйвер истифода мешаванд.

Пас аз танзими `alpn_protocols` дар конфигуратсияи rustls, баъди охир расидани дастдоштан натиҷаи музокиратро пурсидан мумкин аст:

```rust
let proto = tls.alpn_protocol();
```

## Ҷудосозии хондан ва нависдан

Пас аз охир расидани дастдоштан `TlsStream`-ро метавон ба ду ним ҷудо кард, то хондан ва нависдан мустақилона пеш раванд:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` танҳо як `FnOnce(S) -> (R, W)` қабул мекунад, бинобар ин қабати TLS ба намуди мушаххоси сокет вобаста нест; ҳар пӯшиш-функцияе, ки интиқолро ҷудо кунад, мувофиқ аст.

Ҳар ду ним аз ҳолати TLS ва дарвозаҳои ядроянок барои ҳар ду самт баҳра мебаранд: хондани матни шифоршуда танҳо дарвозаи хонданро ишғол мекунад, фиравонидани сабд танҳо дарвозаи нависданро; ҳангоми интизории шабака аз як тараф, тарафи дигар ҳанӯз ҳам фиравонидан метавонад. Ҳар ним `is_ktls_offloaded`, `user_tls_size` ва `alpn_protocol`-ро пешниҳод мекунад. ALPN пас аз ҷудосозӣ бо як байти захира ҷавоб дода мешавад; протоколҳо ба ғайр аз `h2` ва `http/1.1` танҳо пеш аз ҷудосозӣ тавассути `TlsStream` иттилоъ дода мешаванд.

Намунаи пурра ва иҷроти зерин ба `examples/tls_echo.rs` мувофиқ аст:

```rust
//! Бо истифода аз гӯшкунандаи TLS ва муштарии TLS як порчаи маълумотро бармегардонанд.
//!
//! Барнома дар бэкэнди детерминатсионии хотира иҷро мешавад: сертификат дар дохили раванд тавлид мешавад ва дастдоди ҳар ду тарафро иҷрокунандаи якмеҳварӣ
//! бо тартиби пайваста пеш мебарад; аз ин рӯ, дарозии порчаи чопшуда дар ҳар як платформа яксон аст.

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

/// Номи сервере, ки сертификати худимзадор дорад.
const SERVER_NAME: &str = "localhost";

/// Шумораи байтҳое, ки муштарӣ мефиристад ва интизори баргардондани он аст.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Танзимоти муштарӣ ва сервер барои тавлиди як сертификати худимзадор.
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
    // Сервер як пайвастиро қабул карда, як порчаи маълумотро мехонад ва онро ба ҳамон шакл бармегардонад.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Муштарӣ аввал пайвастиро мебандад; то он лаҳза маълумоти баргардонидашуда ҳанӯз хонданӣ аст.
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

    // Иттилои бастани муштарӣ хондани серверро ба поён мерасонад ва сервер пеш аз бастани интиқол
    // иттилои бастани худро мефиристад.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Тафсилоти арзёбии самаранокӣ

${ ./bench/detail.md }
