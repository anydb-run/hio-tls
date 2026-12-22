# hio_tls

hio-ның TLS катламы. Ул турыдан-туры [rustls](https://docs.rs/rustls) китапханәсенең буферсыз халәт машинасын йөртә, теләсә нинди `AsyncReadRentVec + AsyncWriteRentVec` агымы өстендә эшли; һәр тоташу өчен 16 KB күләмендә даими кабул итү/җибәрү буферлары бүтән тотылмый.

Шифрлы текст буферлар пулының блогына укылгач, ул шул ук урында эшкәртү өчен rustls-ка тапшырыла; дешифрланган ачык текст турыдан-туры чакыручының буферына языла. Блок тулысынча кулланылып беткәч, ул пулга кире кайтарыла. Бушта торган keep-alive тоташулар бер буфер блогын да биләми, ә кулланучы киңлегендәге халәт машинасы якынча 1.2 KB урын алып тора.

Үзлегенчә билге кабызылмый. Linux-та `ktls` кабызылгач, кулалашу тәмамлану белән кабул итү һәм җибәрү ачкычлары ядрога тапшырыла: язмаларны яклау сокетка күчерелә, кулланучы хәлендәге TLS хәтере 0 га кадәр кими, `send_file` кебек нуль-күчерүле җибәрүчеләр шифрланган тоташуга турыдан-туры тәэсир итә ала. `ktls_compiled()` компиляция вакытында әзерләүнең мондый мөмкинлеккә ия булу-булмавын хәбәр итә, ядроны тикшерми.

## Җитештерүчәнлекне бәяләү

${ ./bench.md }

## Төп үзенчәлекләр

- Буферлаштырылмаган халәт машинасы: тоташуда rustls-ның халәте һәм ачкычлар җадвәле генә саклана, үсә баручы язмаларның икеләтә буферы юк.
- Бушта торганда нуль тотыныш: шифрлы текст тәрәзәсе (`rx_buf`) һәм вакытлыча сакланган ачык текст (`PlainBuf`) — кирәк чакта аерым аерым бирелә торган ике бәйсез блок; һәрберсе бушатылганда яки кулланылмаганда шундуҡ `BufPool`-га кайтарыла, `live_block_cnt` кабат 0-гә төшә; шифрлы текст тәрәзәсе кирәк буенча 4 KB-тан үсә башлый.
- Язмалар дәрәҗәсендә агымлы уку-язу: бер юлы бер язма укылып эшкәртелә; зур буферга язу автомат рәвештә берничә язмага бүленә һәм бер генә чакыру эчендә иң күбе 64 KB күләмендә төркемләп җибәрелә. Төркемләнгән шифрланган мәгълүмат бер генә пул блогы рәвешендә бер тапкыр `write_all` ярдәмендә языла, ә кечкенә буферда калган шифрланмаган мәгълүмат киләсе укуга кадәр вакытлыча саклана; вакытлыча саклау тәрәзәсе дә тулганда, rustls эчендә инде шифры ачылган язмалар да киләсе укуга кадәр калдырыла һәм тапшыруны көтүгә күчерелми.
- Чиста ярымябу: кулланучы киңлеге юлындагы `shutdown` башта `close_notify` җибәрә, аннары астагы язу юнәлешен яба; каршы як ябылгач, уку 0 кайтара, язма киселгән очракта исә `UnexpectedEof` хатасы бирелә.
- Ядрога йөкләмәне күчерү: `ktls` билгесе кулланылганда, тапшыру өчен `AsKtlsFd` `ktls_supported()` һәм ялан дескриптор турында мәгълүмат бирә; кулалашу тәмамланып, калган мәгълүмат булмаганда, ачкычлар драйверның `install_ktls` функциясенә тапшырыла, драйвер kTLS-ны урнаштыра. Тапшыру яки ядро моны хупламаса, эш кулланучы хәлендә тоткарланмыйча дәвам итә. Бу crate `hio_linux_sys`-ка турыдан-туры бәйле түгел.
- Үткәрү һәм нуль бәйләнеш: `TlsStream` `AsDriverSock`-ны алга күчерә, `hio_fs::send_file` TLS агымына турыдан-туры яза ала; бу crate буш торганда пакетлап күзәтү билгесенә турыдан-туры бәйле түгел, чакыручы буш вакытта `into_parts` / `from_parts` ярдәмендә аскы `TcpStream` белән `TlsState`-ны алып, аларны `hio_tcp::idle::IdleTcpSet` карамагына тапшыра ала.
- ALPN килешүе: `alpn_protocol` кулалашуда сайланган кушымта протоколын кайтара; 16 байтлы компакт урынга эчке саклау еш кулланыла торган һәм 14 байттан артмаган җайлаштырылган протоколлар өчен җитә, ә артык озын протоколлар автоматик рәвештә җиңел саклау структурасына күчерелә. Ядрога йөкләмә күчерелгәннән соң да `TlsStream`, `TlsSplit` һәм `TlsState` тулысынча саклана.
- Хаталарның төп мәгълүматын саклау: `TlsError::Io` турыдан-туры `hio_trait::IoError`-ны үз эченә ала; аскы хаталарның төрләре һәм башлангыч кодлары `io::Error`-га күчерелгәндә югалмый, конверсия өчен хәтер бүленми.
- Тулы дуплекс бүленеш: `into_split_with` чакыручы биргән замыкание буенча тоташуны `TlsReadHalf` һәм `TlsWriteHalf`-ка бүлә; икесе дә `TlsSplit<R, W>`-га дэрференцияләнә, бер үк TLS халәтен уртак куллана, һәр юнәлештә бер ядролы килешү булганлыктан, уку белән язу берьюлы алга бара ала. `TlsSplit` `is_ktls_offloaded`, `user_tls_size` һәм `alpn_protocol` функциясен тәкъдим итә.

## Ядрога күчерелгәннән соңгы семантика

Язмаларны яклау ядрога тапшырылгач, кулланучы киңлеге бер TLS язмасын да анализламый, нәтиҗәдә өч аерма барлыкка килә:

- Linux kTLS юлы 2 байтлы TLS `close_notify` сигналын танып белә һәм куллана; чит якның гадәти ябылуы тудырган `EIO` хатасы җылы EOF `Ok(0)`-га әверелә, ә калган чын `EIO` хаталары саклана. Эшкәртелмәгән башка контроль язмалар, мәсәлән, TLS 1.3 `NewSessionTicket`, һаман да `EIO` аша күрсәтелә. Йөкләмә күчерелгәннән соң сервер чит як гадәти `recv`/`read` аша укыса, `send_tls13_tickets = 0` дип билгеләргә кирәк.
- Ядро `close_notify`-ны үз теләге белән җибәрә алмый, шуңа күрә ядрога күчерелгәннән соң `shutdown` бары тик TCP ярымябуын гына башкара.
- KeyUpdate һәм утыру билетлары кэшы кулланучы хәлендәге халәт машинасы белән бергә юк ителә. Ядро язмаларны шифрларга тарката, шуңа күрә `KeyUpdate` һәм `NewSessionTicket` кулланучы хәленә кайтмый; kTLS-та яңа ачкычлар урнаштыру интерфейсы да юк. Шуңа күрә йөкләмә күчерелгәннән соң тоташу `KeyUpdate`-ларны эзәрлекләми һәм шифрлау комплексларының конфиденциальлек чиген дә күзәтми; озак тоташулар чиккә җиткәнче үзләреннән-үзләре яңадан төзелергә яки кулланучы хәлендәге TLS-та калырга тиеш.

## Файллар урнашуы

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` һәм `KtlsState`. Вазифалар буенча алар `connector.rs` (клиент һәм сервер кереш нокталары), `state.rs` (халәт машинасы һәм язма тәрәзәсе), `record/` (язмаларны шифрлау һәм шифрларга таркату: `mod.rs` бүлеп җибәрә, `decrypt.rs` шифрларга тарката, `encrypt.rs` шифрлый), `drive.rs` (тапшыру драйверы), `rw.rs` (уку-язу тапшыруы), `handshake.rs` (кулалашу, яңарту һәм ябу), `split.rs` (`TlsSplit` һәм уку-язу яртылары), `sni.rs` (ClientHello SNI-ын өстәмәле ачыклау һәм слайс-парсер), `ktls.rs` (ядрога йөкләмә күчерү), `idle.rs` (`TlsState` һәм җыю-аеру керешләре) модульләренә бүленгән.
- `src/ktls.rs`: мәгълүмат ачкычларын `KtlsKey`-ка саф Rust белән үзгәртү; йөкләмәне күчерүне тикшерү һәм сокетка урнаштыру `AsKtlsFd` тапшыру килешүенә карый, ә бу crate платформа пакетларына исем бирми.
- `src/error.rs`: `TlsError` һәм аның `io::Error`-га туры килүе; `Io` варианты `hio_trait::IoError`-ны үзгәрешсез саклый.
- `examples/tls_echo.rs`: кулалашуны, яңгыратуны һәм ябуны тулысынча күрсәтә; `examples/sni_resolver.rs` SNI аша ачыклау кире элемтәсе ярдәмендә конфигурация бирелгән кулалашуны күрсәтә.

## Куллану һәм интерфейслар

Клиент `TlsConnector::connect` куллана, сервер исә `TlsAcceptor::accept` куллана. Икесе дә `TlsIo`-ны гамәлгә ашырган теләсә нинди агымны кабул итә һәм клонлана ала; төзү вакытында тапшырылган `Rc<BufPool>` һәр агым өчен тәрәзә бирә һәм төп буферлар белән бер үк 1 Hz кире кайтару системасын уртак куллана.

Гадәти әзерләүдә `TlsIo` `AsyncReadRentVec + AsyncWriteRentVec`-кә тиң; Linux-та һәм `ktls` кабызылганда ул шулай ук `AsKtlsFd` таләп итә. `TlsStream::get_ref` аскы тапшыру агымына референс кайтара.

Сертификат SNI буенча үзгәрә башлагач `TlsAcceptor::accept_with_resolver` кулланыгыз. Ул беренче ClientHello-ны пулланган блокка укый, клиент биргән хост исемен кулланып чечү кирдебен көтә, аннары шул ук блокны кул тутышу процедурасына тапшыра, шуңа күрә шифрланган мәгълүматны кабат укымый. Кирдеп `None` кире кайтканда бәйләнеш `TlsError::NoCertificate` белән тәмамлана.

Түбәндәге мисал `examples/sni_resolver.rs` файлына туры килә:

```rust
//! Имитацияләнүче TLS бәйләнешеннән SNI аша сервер конфигурациясен аеру.
//!
//! Сертификат процесс эчендә генерацияләнә, чечү кирдебе клиент биргән хост исемен күрә, сервер бер йөк укып
//! бәйләнешне яба. Барлык процесс детерминантлы ядәр арткагында бара.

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

/// Үз-белгеләү сертификатында сакланучы сервер исемен.
const SERVER_NAME: &str = "tenant.example.com";

/// Клиент җибәргән байтлар.
const PAYLOAD: &[u8] = b"ping";

/// Бер үк үз-белгеләү сертификаты буенча клиент һәм сервер конфигурацияләрен төзү.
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

`parse_client_hello_sni` шул ук сезык чечүчене ача, QUICның `CRYPTO` агымы өчен кабат куллану өчен: ClientHello кул тутышу бөеше уздырылса (бер байтлы тип һәм өч байтлы озынлыксыз), беренче DNS исемен укый.

Кэш стратегиясен чакыручы тарафыннан башкарыла, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) бу шиккә өстәп бер ядролы сертификат кэшен тәкъдим итә.

Ядрога күчерүне кабызу өчен, башта ачкычларны чыгаруны кабызыгыз, аннары Linux җыелмасында `ktls` үзенчәлеген кабызыгыз:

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

## Ядро оффлоуд халәте

`TlsStream::ktls_state()` бу бәйләнеш кайсы адымга җиткәнен күрсәтә, `is_ktls_offloaded()` `ktls_state() == KtlsState::Offloaded` белән тигез:

- `Unsupported`: әлегә тагын да үз режимындагы TLS—төзелештә `ktls` юк, транспорт катламыннан ачык тасма алып булмый, ядрода `tls` модуле юк, яки үз режимындагы халәт машинасы әле бушатылмаган записьләрне өстеннән баса;
- `CipherUnsupported`: килешүләнгән шифр-китнең ядродагы запись форматы юк, ядро башка китларны оффлоуд итә ала да үз режимында кала;
- `Offloaded`: ядро записьләрдәге саклауны ала, үз режимындагы халәт машинасы азат ителә;
- `Failed`: ачкыч тапшыру үз режимындагы халәт машинасын алып, урнаштыру уңышсыз булганда, бәйләнеш әлгәртә `ConnectionAborted` хатасы белән хезмәт итә.

`hio_trait::Cap::ktls` "компиляция һәм эзләү чорында мөмкинлекне" тасвирлый, `KtlsState` "бу агым чыннан да кайсы адымга җиткәнен" тасвирлый, икесен алмаштырып кулланыгыз. `USER_TLS_SIZE` бер үз режимындагы бәйләнеш халәт машинасының байт чиге, `user_tls_size` шу агымның хәзерге басып тотуын кире кайтара, оффлоуд аннан соң 0 була.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` һәм `ktls_key_of_raw` rustls версииясен, шифр-китне һәм агым ачкычларыннан kTLS үзгәрмәсенә тапшыруны ача; алар бары тик драйвер тарафыннан урнаштыру параметрларын төзүдә генә кулланыла.

rustls конфигурациясендә `alpn_protocols` көйләнгәч, кул кысышу тәмамлану белән килешү нәтиҗәсен сорарга мөмкин:

```rust
let proto = tls.alpn_protocol();
```

## Уку һәм язуны бүлу

Кул кысышу тәмамлангач, `TlsStream`-ны ике өлешкә бүлеп, уку һәм язуны аерым алга бардырырга мөмкин:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` бары тик бер `FnOnce(S) -> (R, W)` кабул итә, шуңа күрә TLS катламы конкрет сокет төренә бәйле булмый, транспортны бүлә алган теләсә нинди замыкание дә ярый.

Ике өлеш тә TLS халәтен һәм ике юнәлешнең бер үтәкле капкаларын уртак куллана: шифрлы текстны уку уку капкасын гына, язманы җибәрү язу капкасын гына биләй, бер як челтәрне көткәндә икенче як җибәрүне дәвам итә ала. Һәр өлештә `is_ktls_offloaded`, `user_tls_size` һәм `alpn_protocol` бар. Бүленгәннән соң ALPN сорауына бер байтлык кэш җавап бирә, ә `h2`, `http/1.1`-дән башка протоколлар турында бүленгәнче генә `TlsStream` хәбәр итә.

Түбәндәге тулысынча эшли торган өлге `examples/tls_echo.rs`-ка туры килә:

```rust
//! TLS ишетүчесе аша TLS клиент белән бер йөкне яңадан җибәрү.
//!
//! Программа детерминантлы ядәр арткагында бара: сертификат процесс эчендә генерацияләнә, ике якта да кул тутышу
//! бер ядролы үрәткеч тарафыннан циклланмалар белән этәрелә, шуңа күрә чыгарылган йөк озынлыгы теләсә кайсы платформадда бер үк.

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

/// Үз-белгеләү сертификатында сакланучы сервер исемен.
const SERVER_NAME: &str = "localhost";

/// Клиент җибәргән һәм кире кайту көтелгән байтлар саны.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Бер үк үз-белгеләү сертификаты буенча клиент һәм сервер конфигурацияләрен төзү.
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
    // Сервер бер бәйләнеш кабул итә, бер йөк укый һәм аны үзгәртмичә кире җибәрә.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клиент илкен ябал; моңа кадәр яңадан җибәрелгән мәгълүмат тагын да укыла ала.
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

    // Клиентның ябу хәбәре сервер укышын тәмамлый, сервер транспорт ябылуы алдыннан
    // үзенең ябу хәбәрен җибәрә.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Перформанс тикшерү детальләре

${ ./bench/detail.md }
