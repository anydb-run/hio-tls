# hio_tls

hio'нун TLS катмары. Ал [rustls](https://docs.rs/rustls)тин буферсиз абал машинасын түздөн-түз жайгаштырат, каалаган `AsyncReadRentVec + AsyncWriteRentVec` агымынын үстүндө иштешет, ар бир туташуу үчүн 16 KB жазуу-окуу буферлерин туруктуу кармобой калат.

Крипто текст буфер пулунун блогуна окулуп, ошол жерден rustls'ке берилип иштетилет, чечилиген ачык текст колдонуучунун буферине түз жазылат; блок тартып бүткөн учурда дароо пулга кайтарылат. Бош убакыттагы тутумдар эч бир буфер блогу ээлбейт, колдонуучу абалдагы абал машинасы болжол менен 1.2 KB.

Баштапкы абалда мүмкүнчүлүк ишчилебейт. Linux'те `ktls` ишкеленгенде, кол алышуу аяктаганда жазуу-окуу ачкычтары ядрога өткөрүлөт: жазуу коргоосу сокетке жылганда, колдонуучу абалындагы TLS эс тутуму 0гө төмөндөйт, `send_file` сыяктуу нөл-копия жөнөтүүчүлөр түз шифрленген туташууга таасир этүүгө болот. `ktls_compiled()` компиляция учурунда азыркы курулушта бул мүмкүнчүлүк бар экенин билдирет, ядрону изилбейт.

## Өндүрүмдүүлүктү баалоо

${ ./bench.md }

## Негизги өзгөчөлөр

- Буферсиз абал машинасы: тутум rustls абалы жана ачкыч таблицасын гана сактайт, өсүүчү жазуу эки буфери жок.
- Боштукта нөлдүк ээлөө: крипто текст терезеси (`rx_buf`) жана өткөрүлгөн ачык текст (`PlainBuf`) — эки көз карандысыз, жетиштүүдө бөлүнгөн блок, ар бири бөшөгөн же бош убакытта дароо `BufPool`'го кайтарылат, `live_block_cnt` 0гө кайтып келет; крипто текст терезеси 4 KBдан жетиштүүдө өсөт.
- Жазуу деңгээлиндеги агымдуу окуу-жазуу: ар бир окууда бир жазуу иштетилет; чоң буферге жазуу автоматтык түрдө бир нече жазууга бөлүнүп, бир эле чакыруу ичинде максималдуу 64 KB көлөмүндө топтомдоп жөнөтүлөт. Топтомдоштурулган шифрленген маалымат бирдиктүү пул блогу катары бир жолу `write_all` аркылуу жазылат, ал эми кичине буферде калган ачык текст кийинки окууга сакталат; сактап калуу терезеси да толгондо, rustls ичинде алынган жазуулар да кийинки окууга калтырылып, берүүнү күтүүгө өтпөйт.
- Таза жарым жабуу: колдонуучу жолунун `shutdown`'у адегенде `close_notify` жөнөтүп, андан соон таштанды жазуу багытын жапты; каршы жаак жапкандан кийин окуу 0 кайтарат, кыскарган болсо `UnexpectedEof` билдирет.
- Ядро бошотуу: `ktls` мүмкүнчүлүгү астында өткөрүүнүн `AsKtlsFd` `ktls_supported()` менен ачык descriptorду билдирет; кол алышуу аяктап жана калдык маалымат жок болгондо ачкычтарды драйвердин `install_ktls`'ине өткөрөт, драйвер kTLS орнотот. Өткөрүү же ядро колдобосо жөн гана колдонуучу абалында калат. Бул crate түз `hio_linux_sys`'ке көз каранды эмес.
- Түз өткөрүү жана нөл байланыш: `TlsStream` `AsDriverSock`'ту өткөрөт, `hio_fs::send_file` TLS агымына түз жаза алат; бул crate бош убакыттагы топтом угуу мүмкүнчүлүгүнө түз байланышпайт, чакыруучу бош убакытта `into_parts` / `from_parts` аркылуу төмөнкү `TcpStream` менен `TlsState`'ти алып, `hio_tcp::idle::IdleTcpSet`'ке башкарууга өткөрө алат.
- ALPN келишим: `alpn_protocol` кол алышууда тандалган колдонуучу протоколу; 16 байттык компакттуу сактоо жалпы жана 14 байтка чейинки өзүнчө протоколдорду ички иретет, узун протоколдор автоматтык түрдө жука куту сактоого кайрат, `TlsStream`, `TlsSplit` жана `TlsState` ядро бошотуудан кийин толук сакталат.
- Ката тактыгы: `TlsError::Io` түздөн-түз `hio_trait::IoError`'ду алып жүрөт, төмөнкү ката түрлөрү жана баштапкы коддор `io::Error`'го айландырылганда жоголбойт, айландыруу жакындаштырбайт.
- Толук эки багыттагы бөлүү: `into_split_with` чакыруучу берген замыкание аркылуу туташууну `TlsReadHalf` жана `TlsWriteHalf`'га бөлөт; экөө тең `TlsSplit<R, W>`'гө чечмеленет, бир TLS абалын орток колдонушат, ар бир багытта бир ядро калкасы, окуу жана жазуу бир убакта жүрө алат. `TlsSplit` `is_ktls_offloaded`, `user_tls_size` жана `alpn_protocol` сунуштайт.

## Ядро жылдыргандан кийинки мааниси

Жазуу коргоосу ядрого өткөрүлгөндөн кийин, колдонуучу абал эч бир TLS жазуусун талдоого баштаган жок, мындан үч айырмачылык пайда болот:

- Linux kTLS жолу 2 байттык TLS `close_notify` эскертүүсүн аныктап кабыл алат, каршы тараптын туура жабуусунан чыккан `EIO`'ну таза EOF `Ok(0)`'гө токтодуруп калган чыныгы `EIO`'ларды сактайт; башка иштелбеген контролдук жазуулар (мисалы TLS 1.3 `NewSessionTicket`) дагы эле `EIO` аркылуу көрсөтүлөт, бошотулган серверде каршы тарап жөн `recv`/`read` менен окуса, `send_tls13_tickets = 0` коюу керек.
- Ядро белсендүү `close_notify` жөнөтө албайт, жылдыргандан кийинки `shutdown` жөнөкөй TCP жарым жабууну гана аткарат.
- KeyUpdate жана сессия билет кэшиси колдонуучу абалындагы абал машинасы менен бирге бошотулат. Ядро жазууларды ачыт, `KeyUpdate`, `NewSessionTicket` колдонуучу абалына кайра келбейт жана kTLS'те жаңы ачкыч орнотуу интерфейси жок, ошондуктан бошотулган туташуулар `KeyUpdate`'ти кийбейт жана шифрленген комплекстин жашыруун чегин изилбейт; узун туташуулар чекке жеткөнчө өзү кайра курулуш керек же колдонуучу абалындагы TLS'те калтыруу керек.

## Файл жайгашуусу

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` жана `KtlsState`. Өзүмчүлүк боюнча `connector.rs` (клиент жана сервер кирүү), `state.rs` (абал машинасы жана жазуу терезеси), `record/` (жазуу шифрлөө/ачуу: `mod.rs` бөлүштүрүү, `decrypt.rs` ачуу, `encrypt.rs` шифрлөө), `drive.rs` (өткөрүү драйвери), `rw.rs` (окуу/жазуу өткөрүү), `handshake.rs` (кол алышуу, жаңыртуу жана жабуу), `split.rs` (`TlsSplit` жана окуу/жазуу жарымдары), `sni.rs` (приростун ClientHello SNI угуу жана тилкелер парсеры), `ktls.rs` (ядро бошотуу), `idle.rs` (`TlsState` жана бузуу/топтоо кирүү).
- `src/ktls.rs`: агым ачкычтарын `KtlsKey`'ге таза Rust айландыруусу; бошотуу изилдөө жана сокет орнотуу `AsKtlsFd` өткөрүү келишими, бул crate платформа пакеттерин атабаспайт.
- `src/error.rs`: `TlsError` жана `io::Error`'го айландыруу; `Io` варианты `hio_trait::IoError`'ду өзүнчү сактайт.
- `examples/tls_echo.rs`: толук кол алышуу, кайтаруу жана жабуу көрсөтмөсү; `examples/sni_resolver.rs` SNI парсер замыканиясы менен берилген конфиг менен кол алышууну көрсөтөт.

## Колдонуу жана интерфейс

Клиент `TlsConnector::connect` колдонот, сервер `TlsAcceptor::accept` колдонот. Экөө тең каалаган `TlsIo` аткарган агым кабыл алат, экөө тең клондолуучу; курууда берилген `Rc<BufPool>` ар бир агымга терезе берет, ядро буфер менен бир 1 Hz кайра чогултууну орток колдонот.

`TlsIo` жөн курууда `AsyncReadRentVec + AsyncWriteRentVec`'гө барабар; Linux'те `ktls` ишкеленгенде да `AsKtlsFd` талап кылынат. `TlsStream::get_ref` төмөнкү өткөрүүнү өзүнчү колдонот.

SNI боюнча сертификат өзгөргөндө `TlsAcceptor::accept_with_resolver` колдонулат. Ал биринчи ClientHello'ну пулдан алынган блокта окуйт, кардар берген хост аты боюнча талдоо callback'ин күтөт, андан соң ошол блоктү кол алышууга өткөрөт, ошондуктан шифрленген маалымат кайра окулбайт. Callback `None` кайтарса, байланыш `TlsError::NoCertificate` менен бүтөт.

Төмөнкү мисал `examples/sni_resolver.rs` файлына туура келет:

```rust
//! Симуляцияланган TLS байланышынан SNI аркылуу сервердик конфигурацияны аныктоо.
//!
//! Сертификат процесс ичинде генерацияланат, талдоо callback'и кардар берген хост атын көрө алат, сервер бир бөлүк жүктү окуп чыккандан кийин
//! байланышты жаптырат. Бүт процесс детерминисттик эстутум аркасында иштейт.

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

/// Өзүнө-өзү кол коюлган сертификаттагы сервердин аты.
const SERVER_NAME: &str = "tenant.example.com";

/// Кардар жөнөткөн байттар.
const PAYLOAD: &[u8] = b"ping";

/// Бирдей өзүнө-өзү кол коюлган сертификат үчүн кардар менен сервердин конфигурацияларын түзүү.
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

`parse_client_hello_sni` QUIC'тин `CRYPTO` агымында кайра колдонуу үчүн ошол эле слайс талдагычын ачат: ClientHello'нун кол алышуу денесин (бир байттык типти жана үч байттык узундукту кошпогондо) киргизип, биринчи DNS атын окуйт.

Кэш саясатын чакыруучу тарап көзөмөлдөйт, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) бул чекиттин негизинде бир өзөктүү сертификат кэшин сунуштайт.

Ядро жылдырууну иштетүү үчүн, адегенде ачкыч чыгарууну ачыңыз, андан кийин Linux түшүүдө `ktls` өзүнчөлүгүн иштетиңиз:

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

## Ядродо жүктөмдү алып салуу абалы

`TlsStream::ktls_state()` бул байланыштын кайсы кадамга жеткенин көрсөтөт, ал эми `is_ktls_offloaded()` `ktls_state() == KtlsState::Offloaded` менен барабар:

- `Unsupported`: азырынча колдонуучу абалындагы TLS колдонулууда — курулушта `ktls` жок, берүүдө чыныгы дескриптор алынбайт, ядродо `tls` модулу жок же колдонуучу абалындагы машина али бошотулбаган жазууларды кармап турат;
- `CipherUnsupported`: келишилген шифр комплектинин ядродогу жазуу форматы жок, ошондуктан ядро башка шифр комплекттерин жүктөмдөн алып салса да, байланыш колдонуучу абалында калат;
- `Offloaded`: ядро жазууларды коргоону өз колуна алды, колдонуучу абалындагы машина бошотулду;
- `Failed`: ачарды өткөрүп берүү колдонуучу абалындагы машинаны алган, бирок орнотуу ишке ашкан жок; мындан ары байланыш `ConnectionAborted` катасы менен бүтөт.

`hio_trait::Cap::ktls` «компиляция жана аныктоо учурунда жеткиликтүү» дегенди билдирет, `KtlsState` «бул агым чындыгында кайсы кадамга жетишкени» дегенди билдирет; экөөнү айкалыштырып колдонбоңуз. `USER_TLS_SIZE` — бул колдонуучу деңгээлиндеги байланыш абал машинасынын байт чегин билдирет, `user_tls_size` бул агымдын учурдагы ээлөөсүн кайтарат, ажыратылгандан кийин 0 болот.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` жана `ktls_key_of_raw` rustls версиясын, шифр тобу менен агым ачкычынан kTLS көрүнүшүнө айландырууну ачык кылат; алар гана драйвер тарабындагы орнотуу параметрлерин түзүүдө колдонулат.

rustls конфигурациясында `alpn_protocols` орноштургандан кийин, кол салыш-тугушулуу бүткөндө сөзгөшүү жыйынтыгын суроого болот:

```rust
let proto = tls.alpn_protocol();
```

## Окуу/жазууну бөлүү

Кол салыш-тугушулуу бүткөндө `TlsStream`'ду эки жарымга бөлүп, окуу жана жазуу өз алдынча илгерилей алат:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` жана бир гана `FnOnce(S) -> (R, W)` кабыл алат, ошондуктан TLS каткымы конкреттүү сокет типине көз каранды эмес, ташууну бөлүүчү каалаган замыс иштей алат.

Эки жарым TLS абалын жана эки багыттын бир ядро тосмосун башташат: крипто текст окуу жоктоку окуу тосмосун гана эейлет, жазуу жөнөтүү жоктоку жазуу тосмосун гана эейлет, бир учурда тармакты күткөндө экинчи учурда жөнөтүүгө болот. Ар бир жарым `is_ktls_offloaded`, `user_tls_size` жана `alpn_protocol` сунуштайт. Бөлгөндөн кийинки ALPN бир байт кеши менен жооп берет, `h2`, `http/1.1` башка протоколдор бөлүүдөн мурун гана `TlsStream` эсептейт.

Төмөндөгү толук иштөөчү мисал `examples/tls_echo.rs`'кө туура келет:

```rust
//! TLS угуучу жана TLS клиент аркылуу жүктөмдү кайтаруу.
//!
//! Программа аныкталган эске тутуу аркасынан иштейт: сертификат процесс ичинде түзүлөт, экөөнүн тең кол кулпуруусун бир ядролуу аткаруучу
//! суроо менен алдыга жылдырат, ошондуктан чыгарылган жүктөмдүн узундугу ар кандай платформаларда бирдей болот.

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

/// Өз жазма сертификаттагы сервердин аталышы.
const SERVER_NAME: &str = "localhost";

/// Клинт жөнөтүп, кайтарылысын күткөн байт саны.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Ошол эле өз жазма сертификатын колдонгон клиент жана сервер конфигурацияларын түзүү.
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
    // Сервер бир байланышка кабыл алып, жүктөмдү окуп, ошол бойдон кайтарат.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клинт мурун жабышат; ага чейин кайтарылган берилүүлөрдү дагы окууга болот.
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

    // Клинттин жабуу билдирүүсү сервердин окуусун аяктайт, сервер берүү жабылгандан мурун
    // өзүнүн жабуу билдирүүсүн жөнөтөт.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Атайын жетишкендик өлчөөнүн толук маалыматы

${ ./bench/detail.md }
