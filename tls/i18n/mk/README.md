# hio_tls

TLS слојot на hio. Toj direktno ја upravuva bezbfernata sostojbenaa mashina na [rustls](https://docs.rs/rustls) i raboti vrz koj bilo `AsyncReadRentVec + AsyncWriteRentVec` tek, bez poveke poštojni baferi od 16 KB za primañe i ispraćañe po vrska.

Шифрираниот текст, откако ќе се прочита во блок од базенот на бафери, му се предава на rustls за обработка на истото место, а дешифрираниот обичен текст се запишува директно во баферот на повикувачот; штом блокот ќе се потроши, веднаш се враќа во базенот. Врските во мирување што се одржуваат активни не зафаќаат ниту еден блок од баферите, а состојбената машина во корисничкиот простор зафаќа околу 1,2 KB.

Функцијата по подразбирање не е овозможена. Откако ќе се овозможи `ktls` на Linux, веднаш по завршувањето на ракувањето клучевите за примање и испраќање се предаваат на јадрото: заштитата на записите се преместува во сокетот, TLS меморијата во корисничкиот режим се намалува на 0, а испраќачи без копирање како `send_file` можат директно да делуваат врз веќе шифрираната врска. `ktls_compiled()` на време на компајлирање пријавува дали тековната изградба ја поседува оваа можност, без да го истражува јадрото.

## Performansi

${ ./bench.md }

## Основни карактеристики

- Небуферирана состојбена машина: врската ги задржува само состојбата и табелата со клучеви на rustls, без двојно баферирање на записи што може да расте.
- Нулта зафатнина во мирување: прозорецот за шифриран текст (`rx_buf`) и привремено складираниот обичен текст (`PlainBuf`) се два независни блока што се издвојуваат по потреба; секој веднаш се враќа во `BufPool` кога ќе се испразни или стане неактивен, а `live_block_cnt` повторно станува 0; прозорецот за шифриран текст започнува од 4 KB и расте според потребите.
- Записно-ниво стримско читање и пишување: при секое читање се обработува по еден запис; при пишување со голем бафер, податоците автоматски се делат на повеќе записи и во рамките на еден повик се испраќаат групно до најмногу 64 KB. Групираниот шифриран текст се запишува како еден блок од пулсот преку еден повик на `write_all`, а преостанатиот нешифриран текст од малиот бафер се зачува за следното читање. Кога и прозорецот за привремено чување ќе се исполни, веќе дешифрираните записи во rustls исто така се оставаат за следното читање и не се чекаат за пренос.
- Чисто полузатворање: `shutdown` во патеката во корисничкиот простор прво испраќа `close_notify`, а потоа ја затвора насоката за запишување на основниот слој; по затворањето од спротивната страна, читањето враќа 0, а отсечувањето се пријавува како `UnexpectedEof`.
- Отovarување кон јадрото: со функцијата `ktls`, транспортот `AsKtlsFd` ги приjavува `ktls_supported()` и суровиот дескриптор; по завршувањето на ракувањето и ако нема преостанати податоци, клучевите се предаваат на `install_ktls` на драјверот, кој ги инсталира kTLS. Ако транспортот или јадрото не ја поддржуваат, работата непречено останува во корисничкиот режим. Овој crate нема директна зависност од `hio_linux_sys`.
- Провлекување и нула спрегнатост: `TlsStream` го пренасочува `AsDriverSock`, па `hio_fs::send_file` може директно да пишува врз TLS текот; овој crate не е директно спрегнат со функцијата за слушање во мирување. Повикотелот може во мирување преку `into_parts` / `from_parts` да ги издвои основните `TcpStream` и `TlsState` и да ги предаде на `hio_tcp::idle::IdleTcpSet` за управување.
- ALPN-договарање: `alpn_protocol` го враќа апликацискиот protokol избран за време на ракувањето; компактното складиште од 16 бајти ги вградува вообичаените и сопствените протоколи долги до 14 бајти, а подолгите протоколи автоматски се враќаат на штедливо складиште. `TlsStream`, `TlsSplit` и `TlsState` остануваат целосно зачувани дури и по отоварувањето кон јадрото.
- Веродостојност на грешки: `TlsError::Io` директно го содржи `hio_trait::IoError`; видот и оригиналниот код на грешката од основниот слој не се губат при пресликувањето кон `io::Error`, а трансформацијата не алокира.
- Poludupleksno razdvoyuvanje: `into_split_with` ja deli vrska na `TlsReadHalf` i `TlsWriteHalf` sporat zatvorena funkcija što ja zada va povikuvaçot; i dve se deklarira kon `TlsSplit<R, W>`, ja dela istata TLS sostojba, so po edna ednojaderna porta za sekoj pravec, pa čitañeto i zapisuvanjeto možaat istovremeno da naпредuvaaat. `TlsSplit` gi nudi `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`.

## Семантика по префрлањето во јадрото

Откако заштитата на записите ќе му биде предадена на јадрото, корисничкиот простор повеќе не анализира ниту еден TLS-запис, од што произлегуваат три разлики:

- Патот Linux kTLS го препознава и го обработува 2-бајтното TLS `close_notify` предупредување, па `EIO` предизвикан од нормално затворање на спротивниот крај се конвертира во EOF `Ok(0)`, додека останатите вистински `EIO` се зачувуваат. Другите необработени контролни записи (како TLS 1.3 `NewSessionTicket`) сè уште се изложуваат преку `EIO`; ако спротивниот крај кај серверот по отоварувањето чита со обично `recv`/`read`, треба да се постави `send_tls13_tickets = 0`.
- Јадрото не може самоиницијативно да испрати `close_notify`, па `shutdown` по префрлањето извршува само TCP-полузатворање.
- KeyUpdate i kešot na sioni billeti se oslobođuvaat zajedno so sostojbenaa mashina vo korisničkiot reŽim. Jadroto gi dešifrira zapisite, pa `KeyUpdate` i `NewSessionTicket` ne se vraćaat vo korisničkiot reŽim, a kTLS nema ni interfejs za instaliranje novi ključevi. Zatoa vrska po deotpovaruvanje ne gi sledi `KeyUpdate` niti ja prati granica na doverlivost na šifarnite paketi; dolgotrajnite vrs ki treba sami da se presozdate pred da se dosežne taа granica ili da ostatat vo TLS vo korisničkiot reŽim.

## Struktura na datotekite

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` и `KtlsState`. Според одговорностите, кодот е поделен на `connector.rs` (влезни точки за клиент и сервер), `state.rs` (состојбена машина и прозорец за записи), `record/` (шифрирање и дешифрирање на записи: `mod.rs` за распределба, `decrypt.rs` за дешифрирање, `encrypt.rs` за шифрирање), `drive.rs` (транспортен драјвер), `rw.rs` (пренос за читање и запишување), `handshake.rs` (ракување, освежување и затворање), `split.rs` (`TlsSplit` и половините за читање и запишување), `sni.rs` (инкрементално детектирање на ClientHello SNI и парсер за исечоци), `ktls.rs` (отоварување кон јадрото) и `idle.rs` (`TlsState` и влезни точки за раздвојување/составување).
- `src/ktls.rs`: чисто Rust-преобразување на клучевите за сообраќај во `KtlsKey`; откривањето на отоварувањето и инсталирањето на сокетот припаѓаат на транспортниот договор `AsKtlsFd`, а овој crate не наведува имиња на платформски пакети.
- `src/error.rs`: `TlsError` и неговото пресликување кон `io::Error`; варијантата `Io` го чува `hio_trait::IoError` во неизменета форма.
- `examples/tls_echo.rs`: celosna demonstracija na rakuvañe, odrazuvanje i zatvoranje; `examples/sni_resolver.rs` demonstrira rakuvañe čia konfiguracija se obeźbедуva preku povraten povik za rešuvanje na SNI.

## Употреба и интерфејси

Клиентот користи `TlsConnector::connect`, а серверот `TlsAcceptor::accept`. И двата прифаќаат кој било тек што ја имплементира `TlsIo` и можат да се клонираат; `Rc<BufPool>` што се пренесува при конструирање обезбедува прозорец за секој тек и го дели истиот систем за рециклирање на 1 Hz со основниот бафер.

`TlsIo` во обична изградба е еквивалентна на `AsyncReadRentVec + AsyncWriteRentVec`; на Linux, кога е овозможена `ktls`, се бара и `AsKtlsFd`. `TlsStream::get_ref` позајмува пристап до основниот транспортен тек.

Кога сертификатот се менува според SNI, користете `TlsAcceptor::accept_with_resolver`. Тој го чита првиот ClientHello во пул-блок, го чека повратниот повик за разрешување со името на хостот доставено од клиентот, а потоа го предава истиот блок на ракувањето, па не се чита повторно шифрираниот текст. Кога повратниот повик враќа `None`, врската се прекинува со `TlsError::NoCertificate`.

Следниов пример одговара на `examples/sni_resolver.rs`:

```rust
//! Од SNI на една симулирана TLS-врска се разрешува конфигурацијата на серверот.
//!
//! Сертификатот се генерира во рамките на процесот; повратниот повик за разрешување може да го види името на хостот доставено од клиентот, а серверот чита еден товар и
//! ја затвора врската. Целиот процес се извршува на детерминистички мемориски бекенд.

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

/// Името на серверот што го носи самопотпишаниот сертификат.
const SERVER_NAME: &str = "tenant.example.com";

/// Бајтовите што клиентот ги испраќа.
const PAYLOAD: &[u8] = b"ping";

/// Конфигурации за клиентот и серверот што користат ист самопотпишан сертификат.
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

`parse_client_hello_sni` го изложува истиот парсер на сечиво за повторно користење од QUIC-тековите `CRYPTO`: му се предава телото на ракувањето од ClientHello (без еден бајт тип и три бајта должина) и се чита првото DNS-име.

Стратегијата за кеширање е одговорност на повикувачот; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) врз основа на оваа кука обезбедува кеширање на сертификати за едно јадро.

За да овозможите префрлање во јадрото, прво вклучете го извлекувањето клучеви, а потоа овозможете ја карактеристиката `ktls` при компајлирањето за Linux:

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

## Состојба на јадрено исфрлање

`TlsStream::ktls_state()` покажува до која фаза стигнала оваа врска; `is_ktls_offloaded()` е еквивалентно на `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: сè уште се користи TLS во кориснички режим — во изградбата нема `ktls`, преносот не може да добие суров дескриптор, јадрото го нема модулот `tls`, или корисничката состојбена машина сè уште има записи што не се испразнети;
- `CipherUnsupported`: договорениот шифар-сет нема формат на записи во јадрото; дури и ако јадрото може да исфрли други шифар-сета, сè останува во кориснички режим;
- `Offloaded`: јадрото го презема заштитата на записите, а корисничката состојбена машина е ослободена;
- `Failed`: премината на клучевите веќе ја презела корисничката состојбена машина, но инсталацијата не успеала; оттогаш врската пријавува грешка `ConnectionAborted`.

`hio_trait::Cap::ktls` го опишува „што е достапно на време на компилирање и откривање", а `KtlsState` ја опишува „фаза до која фактички стигнал тековот"; не мешајте ги двете. `USER_TLS_SIZE` е горната граница во бајтови за состојбената машина на една корисничка TLS-врска, а `user_tls_size` ја враќа тековната зафатеност на тековот; по исфрлањето изнесува 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` и `ktls_key_of_raw` ги изложуваат претворбите од верзијата на rustls, шифар-сетот и клучевите на сообраќајот во kTLS-представување; тие се користат само при конструирање на параметрите за инсталација на возачката страна.

Откако ќе ги поставите `alpn_protocols` во конфигурацијата на rustls, по завршувањето на ракувањето веднаш можете да го добиете резултатот од нагодувањето:

```rust
let proto = tls.alpn_protocol();
```

## Поделба на читањето и запишувањето

По завршувањето на ракувањето, `TlsStream` може да се подели на две половини, за читањето и запишувањето да напредуваат независно:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` прима само едно `FnOnce(S) -> (R, W)`, затоа TLS-слојот не зависи од конкретниот тип на сокет, а може да се користи секое затворање што може да го подели преносот.

Двете половини ја споделуваат TLS-состојбата и еднојадрените порти за двете насоки: читањето шифриран текст ја зафаќа само портата за читање, испраќањето записи ја зафаќа само портата за запишување, а додека едната страна ја чека мрежата, другата сè уште може да испраќа. Секоја половина нуди `is_ktls_offloaded`, `user_tls_size` и `alpn_protocol`. По поделбата, одговорот за ALPN се дава од кеш од еден бајт, а протоколите освен `h2` и `http/1.1` ги пријавува само `TlsStream` пред поделбата.

Следниот целосен пример што може да се изврши соодветствува на `examples/tls_echo.rs`:

```rust
//! Преку TLS-слушалник и TLS-клиент се ехоира еден товар.
//!
//! Програмата се извршува на детерминистички мемориски бекенд: сертификатот се генерира во рамките на процесот, а ракувањето на двете страни го поттикнува еднојадарен извршувач
//! преку испитување, па изпечатената должина на товарот е иста на сите платформи.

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

/// Името на серверот што го носи самопотпишаниот сертификат.
const SERVER_NAME: &str = "localhost";

/// Бројот на бајтови што клиентот ги испраќа и очекува да ги добие назад.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Конфигурации за клиентот и серверот што користат ист самопотпишан сертификат.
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
    // Серверот прифаќа една врска, чита еден товар и го враќа непроменет.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клиентот се затвора прв; пред тоа ехоираниот податок сè уште може да се чита.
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

    // Известувањето за затворање од клиентот го прекинува читањето на серверот; серверот пред затворањето на преносот
    // испраќа сопствено известување за затворање.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Детали за процената на перформансите

${ ./bench/detail.md }
