# hio_tls

TLS-слой hio. Ён непасрэдна кіруе бязбуйферным стэкам станавішчаў [rustls](https://docs.rs/rustls), працуе на аснове любога патоку `AsyncReadRentVec + AsyncWriteRentVec` і больш не трымае пастаянныя прыёмна-перадавальныя буферы памерам 16 КБ для кожнага злучэння.

Шыфраваныя даныя, прачытаных у блок пула буфераў, адразу на месцы перадаюцца rustls для апрацоўкі; расшыфраваны звычайны тэкст напрамую запісваецца ў буфер выклікальніка. Блок, як толькі вычарпаецца, імгненна вяртаецца ў пул. Ідучы злучэнне з keep-alive не займае ніводнага блока буфера, станавы аўтамат карыстальніцкага ўзроўню каля 1.2 KB.

Па змаўчанні гэтая магчымасць не ўключана. Пасля ўключэння `ktls` у Linux ключы прыёму і перадачы адразу пасля завяршэння ўзгаднення перадаюцца ядру: абарона запісаў пераносіцца ў сокет, аб'ём памяці TLS у карыстальніцкім рэжыме зніжаецца да 0, а метады перадачы без капіравання, такія як `send_file`, могуць непасрэдна працаваць з ужо шыфраваным злучэннем. `ktls_compiled()` на этапе кампіляцыі паведамляе, ці мае бягучая зборка гэтую магчымасць, без праверкі ядра.

## Ацэнка прадукцыйнасці

${ ./bench.md }

## Асноўныя асаблівасці

- Безбуферны станавы аўтамат: злучэнне захоўвае толькі стан і табліцу ключоў rustls, без расціўшых двайных буфераў запісаў.
- Нулявое занясенне ў спакоі: шифраваное акно (`rx_buf`) і часовы звычайны тэкст (`PlainBuf`) — два незалежныя блоки, якія запытваюцца па патрабаванні; кожны з іх, як толькі апражніцца або перайдзе ў спакой, неадкладна вяртаецца ў `BufPool`, `live_block_cnt` вяртаецца да 0; шифраваное акно расце з 4 KB па патрэбе.
- Запіс і чытанне паток на ўзроўні запісаў: за адзін раз чытаецца і апрацоўваецца адзін запіс; запісы з вялікага буфера аўтаматычна падзяляюцца на некалькі запісаў і за адзін выклік пакетна адпраўляюцца аб’ёмам да 64 КБ; спакетыраваны шыфраграм як адзін блок пула запісваецца адным выклікам `write_all`, а рэшташыфраграм з малога буфера часова захоўваецца да наступнага чытання; калі акно часовага захоўвання таксама запаўняецца, ужо расшифраваныя ўнутры rustls запісы таксама застаюцца да наступнага чытання і не чакаюць перадачы.
- Чыстае паўзакрыццё: `shutdown` на карыстальніцкім шляху спачатку адпраўляе `close_notify`, а потым закрывае ніжні пішучы кірунак; пасля закрыцця процібаку чытанне вяртае 0, абрэванне ж паведамляе `UnexpectedEof`.
- Разгрузка ядра: пры магчымасці `ktls` аб'ект `AsKtlsFd` перадачы паведамляе пра `ktls_supported()` і сыры дэскрыптар; пасля завяршэння ўзгаднення і адсутнасці рэшткавых даных ключы перадаюцца кіроўцу ў `install_ktls`, які ўсталёўвае kTLS. Калі перадача або ядро не падтрымліваюць гэтую магчымасць, выкананне бесперашкодна застаецца ў карыстальніцкім рэжыме. Гэты crate непасрэдна не залежыць ад `hio_linux_sys`.
- Прамы перанос і нулявая звязанасць: `TlsStream` перадае `AsDriverSock`, а `hio_fs::send_file` можа непасрэдна запісваць у TLS-паток. Гэты crate не звязаны непасрэдна з магчымасцю партыйнага назірання ў рэжыме спакою: у спакойны момант выклікальнік можа з дапамогай `into_parts` / `from_parts` атрымаць базавыя `TcpStream` і `TlsState` і перадаць іх на кіраванне `hio_tcp::idle::IdleTcpSet`.
- Узгадненне ALPN: `alpn_protocol` вяртае прыкладны пратакол, абраны падчас узгаднення; у кампактным убудаваным сховішчы на 16 байтаў могуць размясціцца распаўсюджаныя пратаколы і карыстальніцкія пратаколы даўжынёй не больш за 14 сімвалаў, а для занадта доўкіх пратаколаў аўтаматычна выкарыстоўваецца паменшаенае сховішча. Пасля разгрузкі ядра `TlsStream`, `TlsSplit` і `TlsState` застаюцца цалкам захаванымі.
- Дакладнасць перадачы памылак: `TlsError::Io` непасрэдна змяшчае `hio_trait::IoError`; пры пераўтварэнні ў `io::Error` тып і зыходны код памылкі ніжэйшага ўзроўню не губляюцца, а само пераўтварэнне не выконвае выдзялення памяці.
- Поўнадуплекснае падзяленне: `into_split_with` падзяляе злучэнне на `TlsReadHalf` і `TlsWriteHalf` згодна з замыкай, зададзенай выклікальнікам; абодва аб'екты праз дэсрэферэнс ператвараюцца ў `TlsSplit<R, W>`, якія дзеляць адно і тое ж стан TLS, прычым для кожнага напрамку выкарыстоўваецца асобны аднанакерны мютэкс, таму чытанне і запіс могуць адначасова працягвацца. `TlsSplit` прапануе `is_ktls_offloaded`, `user_tls_size` і `alpn_protocol`.

## Семantyка пасля перадачы ў ядро

Пасля перадачы аховы запісаў у ядро карыстальніцкі ўзровень больш не разбірае ніводны TLS-запіс, што дае тры адрозненні:

- Шлях Linux kTLS распазнае і спажывае 2-байтавае папярэджанне TLS `close_notify`, чыста зводзіць `EIO`, што ўзнікае пры нармальным закрыцці з боку партнёра, да EOF `Ok(0)` і захоўвае астатнія сапраўдныя `EIO`; астатнія неапрацаваныя кіруючыя запісы (напрыклад, TLS 1.3 `NewSessionTicket`) па-ранейшаму выяўляюцца праз `EIO`, а на серверы пасля выгрузкі, калі партнёр чытае яго звычайнымі `recv`/`read`, варта ўсталяваць `send_tls13_tickets = 0`.
- Ядро не можа актыўна адправіць `close_notify`, `shutdown` пасля перадачы ў ядро робіць толькі TCP-паўзакрыццё.
- KeyUpdate і кэш білетаў сесіі вызваляюцца разам са стан-машынай у прасторы карыстальніка. Ядро расшыфроўвае запісы; `KeyUpdate` і `NewSessionTicket` не вяртаюцца ў прастору карыстальніка, а kTLS таксама не мае інтэрфейсу для ўсталявання новых ключоў. Таму пасля offload злучэнне не сочыць за `KeyUpdate` і не адсочвае мяжу канфідэнцыяльнасці шыфрнабора; доўгатэрміновыя злучэнні трэба самастойна пераўсталёўваць да дасягнення гэтай мяжы або пакідаць у TLS прасторы карыстальніка.

## Размяшчэнне файлаў

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` і `KtlsState`. Разбіты паводле адказнасці на `connector.rs` (кропкі ўваходу кліента і сервера), `state.rs` (станавая машына і акно запісаў), `record/` (шыфраванне і дэшыфраванне запісаў: `mod.rs` — дыспетчарызацыя, `decrypt.rs` — дэшыфраванне, `encrypt.rs` — шыфраванне), `drive.rs` (транспартны драйвер), `rw.rs` (перадача чытання і запісу), `handshake.rs` (рукапатрасанне, скід і закрыццё), `split.rs` (`TlsSplit` і паловы чытання/запісу), `sni.rs` (інкрэментальны сніфер SNI ў ClientHello і парсэр фрагментаў), `ktls.rs` (афгрузка ў ядро), `idle.rs` (`TlsState` і кропкі ўваходу зборкі/разборкі).
- `src/ktls.rs`: чыстае пераўтварэнне ключа трафіку ў `KtlsKey` на Rust; выяўленне афгрузкі і ўсталёўка сокетаў належаць транспартнаму кантракту `AsKtlsFd`, а гэты crate не называе платформенны пакет.
- `src/error.rs`: `TlsError` і адлюстраванне ў `io::Error`; варыянт `Io` захоўвае `hio_trait::IoError` як ёсць.
- `examples/tls_echo.rs`: поўная дэманстрацыя рукапаціскання, рэха і закрыцця; `examples/sni_resolver.rs` дэманструе рукапацісканне, дзе канфігурацыя прадстаўляецца праз зваротны выклік разбору SNI.

## Выкарыстанне і інтэрфейсы

Кліент выкарыстоўвае `TlsConnector::connect`, а сервер — `TlsAcceptor::accept`. Абодва прымаюць любы паток, які рэалізуе `TlsIo`, і абодва можна кланаваць; `Rc<BufPool>`, перададзены пры стварэнні, забяспечвае акно для кожнага патоку і разам з асноўным буферам выкарыстоўвае тую ж сістэму перапрацоўкі з частатой 1 Hz.

У звычайнай зборцы `TlsIo` эквівалентны `AsyncReadRentVec + AsyncWriteRentVec`; у Linux пры ўключаным `ktls` дадаткова патрабуецца `AsKtlsFd`. `TlsStream::get_ref` запазычвае базавы транспарт.

Калі сертыфікат змяняецца разам з SNI, выкарыстоўвайце `TlsAcceptor::accept_with_resolver`. Ён чытае першы ClientHello ў пулаваны блок, чакае разбору імя хоста, пазначанага кліентам, а затым перадае той самы блок у працэс ўзаемадзеяння, таму шыфратэкст не чытаецца паўторна. Калі зваротны выклік вяртае `None`, злучэнне завершаецца памылкай `TlsError::NoCertificate`.

Наступны прыклад адпавядае файлу `examples/sni_resolver.rs`:

```rust
//! Разбор сервернай канфігурацыі паводле SNI з эмуляванага TLS-злучэння.
//!
//! Сертыфікат ствараецца ўнутры працэсу; зваротны выклік разбору бачыць імя хоста, пазначанае кліентам, сервер чытае адну нагрузку,
//! а потым закрывае злучэнне. Увесь працэс выконваецца на дэтэрмінаваным мэморным бэкендзе.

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

/// Імя сервера, якое нясе самападпісаны сертыфікат.
const SERVER_NAME: &str = "tenant.example.com";

/// Байты, адпраўленыя кліентам.
const PAYLOAD: &[u8] = b"ping";

/// Канфігурацыі кліента і сервера для аднаго і таго ж самападпісанага сертыфіката.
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

`parse_client_hello_sni` дае доступ да таго ж парсера на аснове зрэзу, каб яго можна было выкарыстоўваць у патоку `CRYPTO` пратакола QUIC: у яго перадаецца цела ўзаемадзеяння ClientHello (без аднабайтовага пазначальніка тыпу і трохбайтовай даўжыні), і ён чытае першае DNS-імя.

Стратэгію кэшавання вызначае выклікальнік; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) на аснове гэтага хука забяспечвае кэш сертыфікатаў для аднаго ядра.

Каб уключыць перадачу ў ядро, спачатку ўключыце выцягванне ключоў, потым ужыце функцыянальнасць `ktls` у зборцы для Linux:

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

## Стан адгрузкі ў ядро

`TlsStream::ktls_state()` паказвае, на якім этапе знаходзіцца гэтае злучэнне, а `is_ktls_offloaded()` эквівалентна `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: пакуль што выкарыстоўваецца TLS у карыстальніцкім рэжыме — у зборцы няма `ktls`, транспарт не можа атрымаць сыры дэскрыптар, у ядры адсутнічае модуль `tls`, або машына стану ў карыстальніцкім рэжыме ўсё яшчэ трымае неапрацаваныя запісы;
- `CipherUnsupported`: для пагаднёнага набору шыфраў няма адпаведнага фармату запісаў у ядры, таму нават калі ядро можа адгружаць іншыя наборы, злучэнне застаецца ў карыстальніцкім рэжыме;
- `Offloaded`: ядро пераняло абарону запісаў, машына стану ў карыстальніцкім рэжыме вызвалена;
- `Failed`: перадача ключоў ужо забрала машыну стану ў карыстальніцкім рэжыме, але ўсталяванне не ўдалося; ад гэтага моманту злучэнне паведамляе пра памылку `ConnectionAborted`.

`hio_trait::Cap::ktls` апісвае «даступнасць на этапе кампіляцыі і выяўлення», а `KtlsState` — «на якім этапе фактычна знаходзіцца гэты паток»; іх не варта блытаць. `USER_TLS_SIZE` — гэта максімальны памер у байтах машыны стану злучэння ў карыстальніцкім рэжыме, а `user_tls_size` вяртае бягучы памер гэтага патоку; пасля адгрузкі ён роўны 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` і `ktls_key_of_raw` даюць доступ да пераўтварэнняў версіі rustls, набору шыфраў і ключоў трафіку ў прадстаўленне kTLS; яны выкарыстоўваюцца толькі пры фарміраванні параметраў усталявання на кіруючым баку.

Пасля задавання `alpn_protocols` у канфігурацыі rustls па завяршэнні рукавітаня можна даведацца вынік пагаднення:

```rust
let proto = tls.alpn_protocol();
```

## Раздзяленне чытання і запісу

Пасля завяршэння рукавітаня можна раздзяліць `TlsStream` на дзве паловы, каб чытанне і запіс ішлі асобна:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` прымае толькі адно `FnOnce(S) -> (R, W)`, таму TLS-слой не залежыць ад канкрэтнага тыпу сокета — пасуе любое замыканне, якое ўмее раздзяліць перадачу.

Дзве паловы раздзяляюць TLS-стан і аднаядзерныя затворы для абодвух кірункаў: чытанне шифраваных даных займае толькі чытаючы затвор, адпраўка запісаў — толькі пішучы затвор, пакуль адна палова чакае сетку, другая можа працягваць адпраўляць. Кожная палова прадастаўляе `is_ktls_offloaded`, `user_tls_size` і `alpn_protocol`. ALPN пасля раздзялення адказваецца з аднабайтовага кэшу; пратаколы, адрозныя ад `h2` і `http/1.1`, паведамляюцца толькі `TlsStream` да раздзялення.

Наступны поўны запускаемы прыклад адпавядае `examples/tls_echo.rs`:

```rust
//! Эха-адпраўка нагрузкі праз TLS-слухач і TLS-кліент.
//!
//! Праграма запускаецца на дэтэрмінаваным мэморным бэкендзе: сертыфікаты ствараюцца ўнутры працэсу, а ўзаемадзеянне з абодвух бакоў
//! прасоўваецца шляхам апытання адным ядром, таму даўжыня эха-нагрузкі будзе аднолькавай на любой платформе.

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

/// Імя сервера, якое нясе самападпісаны сертыфікат.
const SERVER_NAME: &str = "localhost";

/// Колькасць байтоў, адпраўленых кліентам і чакаемых у эха-адказ.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Канфігурацыі кліента і сервера для аднаго і таго ж самападпісанага сертыфіката.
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
    // Сервер прымае адно злучэнне, чытае адну нагрузку і вяртае яе без змен.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Кліент закрываецца першым; да гэтага эха-данія ўсё яшчэ даступныя для чытання.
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

    // Паведамленне кліента пра закрыццё завершвае чытанне на серверы; сервер, перад завяршэннем транспарту,
    // адпраўляе ўласнае паведамленне пра закрыццё.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Падрабязнасці ацэнкі прадукцыйнасці

${ ./bench/detail.md }
