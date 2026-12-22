# hio_tls

hio TLS қабаты. Ол [rustls](https://docs.rs/rustls) буферсіз күй машинасын тікелей басқарады, кез келген `AsyncReadRentVec + AsyncWriteRentVec` ағыны үстінде жұмыс істейді, енді әр қосылым үшін тұрақты 16 KB қабылдау-жіберу буферлері қажет емес.

Шифрланған мәтін буфер пулының бір блогына оқылғаннан кейін сол буфердің ішінде rustls-ке өңдеуге беріледі, дешифрленген ашық мәтін тікелей шақырушының буферіне жазылады; блок толық пайдаланылған сәтте дереу пулға қайтарылады. Бос тұрған keep-alive қосылымдары ешқандай буфер блогын ұстамайды, ал пайдаланушы кеңістігіндегі күй автоматы шамамен 1,2 КБ жад алады.

Белгі әдепкі бойымен өшірулі. Linux-та `ktls` белгісін қосқаннан кейін, қол алысу аяқталысымен қабылдау-жіберу кілттері ядроға тапсырылады: жазба қорғанысы сокетке ауысады, пайдаланушы күйіндегі TLS жад көлемі 0-ге дейін төмендейді, `send_file` сияқты нөлдік көшіру жіберушілері шифрланған қосылымға тікелей әсер ете алады. `ktls_compiled()` компиляция кезінде ағымдағы құрастыруда осы мүмкіндіктің бар-жоғын хабарлайды, ядроны тексермейді.

## Өнімділікті бағалау

${ ./bench.md }

## Негізгі ерекшеліктер

- Буферсіз күй автоматы: қосылым тек rustls күйі мен кілт кестесін сақтайды, жазбаларға арналған ұлғая алатын қосарлы буфер болмайды.
- Бос күйде нөлдік жад ұстау: шифрланған мәтін терезесі (`rx_buf`) мен уақытша сақталатын ашық мәтін (`PlainBuf`) — қажет кезінде жеке бөлінетін екі тәуелсіз блок; әрқайсысы босағанда немесе пайдаланылмай қалғанда дереу `BufPool`-ға қайтарылады, `live_block_cnt` қайтадан 0-ге түседі; шифрланған мәтін терезесі 4 КБ-тан бастап қажетіне қарай ұлғаяды.
- Жазба деңгейіндегі ағындық оқу-жазу: әрбір оқу операциясында бір жазба өңделеді; үлкен буфермен жазу автоматты түрде бірнеше жазбаға бөлініп, бір шақыру аясында ең көбі 64 KB көлемінде топтастырылып жіберіледі. Топтастырылған шифрланған деректер бір пул блоғы ретінде бір `write_all` арқылы жазылады, ал кіші буферде қалған шифрланбаған деректер келесі оқу операциясына дейін сақталады; сақтау терезесі де толып қалса, rustls ішінде шифры алынған жазбалар да келесі оқуға дейін сақталып қалады және жіберуді күтуге ауыстырылмайды.
- Дұрыс жартылай жабу: пайдаланушы кеңістігіндегі жолдағы `shutdown` алдымен `close_notify` жібереді, содан кейін төменгі деңгейдегі жазу бағытын жабады; қарсы жақ жабылғаннан кейін оқу операциясы 0 қайтарады, ал деректер кесіліп қалса `UnexpectedEof` қатесі хабарланады.
- Ядроға ауыстыру: `ktls` белгісі аясында тасымалдаушының `AsKtlsFd` арқылы `ktls_supported()` және жалаң сипаттағыш туралы мәлімет береді; қол алысу аяқталып қалдық деректер болмаған кезде кілт драйвердің `install_ktls` функциясына тапсырылып, kTLS драйвер арқылы орнатылады. Тасымалдау немесе ядро қолдамаған жағдайда пайдаланушы күйіне кедергісіз қалады. Бұл crate `hio_linux_sys`-ке тікелей тәуелді емес.
- Тілсіз өткізу және нөлдік байланыс: `TlsStream` `AsDriverSock`-ті өткізеді, `hio_fs::send_file` TLS ағынына тікелей жазуға болады; бұл crate бос кездегі топтастырылған бақылау белгісіне тікелей байланбаған, шақырушы бос кезде `into_parts` / `from_parts` арқылы негізгі `TcpStream` пен `TlsState`-ті қайтарып алып, оларды `hio_tcp::idle::IdleTcpSet`-ке тапсыра алады.
- ALPN келіссөздері: `alpn_protocol` қол алысу кезінде таңдалған қолданба протоколын қайтарады; 16 таңбалы ықшам сақтау жиі қолданылатын және 14 таңбадан аспайтын кастомды протоколдарды ішке жазады, тым ұзын протоколдар автоматты түрде жеңіл сақтауға ауысады, `TlsStream`, `TlsSplit` және `TlsState` ядроға ауыстырылғаннан кейін де толық сақталады.
- Қате адалдығы: `TlsError::Io` тікелей `hio_trait::IoError`-ді алып жүреді, негізгі қатенің түрі мен бастапқы коды `io::Error`-ге бейімделгенде жоғалмайды, айналдыру кезінде қосымша орын бөлінбейді.
- Толық дуплекс бөлу: `into_split_with` шақырушының берген жабық функциясы арқылы қосылымды `TlsReadHalf` пен `TlsWriteHalf`-ге бөледі; екеуі де `TlsSplit<R, W>`-ге айналады, бір TLS күйін бөліседі, әр бағытқа бір ядролық қақпа, оқу мен жазу бір мезгілде алға жылжи алады. `TlsSplit` `is_ktls_offloaded`, `user_tls_size` және `alpn_protocol` функцияларын ұсынады.

## Ядроға өткізгеннен кейінгі семантика

Жазбаларды қорғау ядроға берілгеннен кейін пайдаланушы кеңістігі ешқандай TLS жазбасын талдамайды, нәтижесінде үш айырмашылық пайда болады:

- Linux kTLS жолы 2 таңбалы TLS `close_notify` хабарламасын анықтап өңдейді, қарсы жақтың дұрыс жабылуынан туындаған `EIO`-ны таза түрде EOF `Ok(0)`-ге жинақтайды, ал қалған нақты `EIO` қателерін сақтайды; қалған өңделмеген басқару жазбалары (мысалы, TLS 1.3 `NewSessionTicket`) әлі де `EIO` арқылы көрсетіледі, ауыстырылған сервер қарсы жақ қарапайым `recv`/`read` арқылы оқыса, `send_tls13_tickets = 0` деп белгілеуі қажет.
- Ядро `close_notify` хабарламасын өздігінен жібере алмайды, сондықтан ядроға өткізгеннен кейінгі `shutdown` тек TCP жартылай жабуын орындайды.
- KeyUpdate және сессия билеттерінің кэш-і пайдаланушы күйіндегі күй машинасымен бірге босатылады. Ядро жазбаларды шифрсыздандырғандықтан, `KeyUpdate` пен `NewSessionTicket` пайдаланушы күйіне қайтпайды, ал kTLS жаңа кілт орнату интерфейсіне ие емес, сондықтан ауыстырылған қосылым `KeyUpdate`-ті ескермейді және шифрлау жиынтығының құпиялық шегін бақыламайды; ұзақ қосылымдар шекке жеткенге дейін қайта құрылуы немесе пайдаланушы күйіндегі TLS-те қалуы керек.

## Файлдар құрылымы

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` және `KtlsState`. Міндеттеріне қарай бөлінген: `connector.rs` (клиент пен сервер кіріс нүктелері), `state.rs` (күй машинасы және жазба терезесі), `record/` (жазбаларды шифрлау-шифрсыздандыру: `mod.rs` — тарату, `decrypt.rs` — шифрсыздандыру, `encrypt.rs` — шифрлау), `drive.rs` (тасымалдау драйвері), `rw.rs` (оқу-жазу тасымалдауы), `handshake.rs` (қол алысу, жаңарту және жабу), `split.rs` (`TlsSplit` және оқу-жазу жартылары), `sni.rs` (ClientHello SNI-ін біртіндеп анықтау және слайс-парсер), `ktls.rs` (ядроға ауыстыру), `idle.rs` (`TlsState` және құру-бөлу кірістері).
- `src/ktls.rs`: дерек ағыны кілттерін `KtlsKey`-ге таза Rust арқылы айналдыру; ауыстыруды анықтау және сокетке орнату `AsKtlsFd` тасымалдау келісіміне жатады, бұл crate платформа пакеттерін атамайды.
- `src/error.rs`: `TlsError` және `io::Error`-ге бейімдеу; `Io` нұсқасы `hio_trait::IoError`-ді өзгеріссіз сақтайды.
- `examples/tls_echo.rs`: қол алысу, деректерді қайтару және жабу толық көрсетіледі; `examples/sni_resolver.rs`: SNI анықтау колбэкі арқылы конфигурация берілетін қол алысу көрсетіледі.

## Пайдалану және интерфейстер

Клиент `TlsConnector::connect` функциясын, ал сервер `TlsAcceptor::accept` функциясын қолданады. Екеуі де `TlsIo` интерфейсін іске асырған кез келген ағынды қабылдайды және клондала алады; құру кезінде берілген `Rc<BufPool>` әр ағынға терезе ұсынады және негізгі буфермен бірдей 1 Гц жиілікте қалпына келтіру жүйесін бөліседі.

`TlsIo` қарапайым құрастыруда `AsyncReadRentVec + AsyncWriteRentVec`-ке тең; Linux жүйесінде және `ktls` қосылған кезде қосымша `AsKtlsFd` талап етіледі. `TlsStream::get_ref` негізгі тасымалдаушыны қарызға алады.

Сертификат SNI-ге қарай өзгергенде `TlsAcceptor::accept_with_resolver` қолданылады. Ол алғашқы ClientHello-ны буферленген блокқа оқып алады, клиент берген хост атауы бойынша талдау колбегін күтеді, содан кейін сол блокты қол жасасуға береді, сондықтан шифрланған деректер қайта оқылмайды. Колбек `None` қайтарса, байланыс `TlsError::NoCertificate` қатесімен аяқталады.

Төмендегі мысал `examples/sni_resolver.rs` файлына сәйкес келеді:

```rust
//! Бір жасанды TLS байланысының SNI-інен сервер конфигурациясын талдау.
//!
//! Сертификат процесс ішінде жасалады, талдау колбегі клиент берген хост атауын көре алады, сервер бір бөлік жүкті оқып алып,
//! байланысты жабады. Бүкіл процесс детерминистік жад бэкенді ішінде жүзеге асады.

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

/// Өзін-өзі қол қойған сертификаттағы сервер атауы.
const SERVER_NAME: &str = "tenant.example.com";

/// Клиент жіберген байттар.
const PAYLOAD: &[u8] = b"ping";

/// Бірдей өзін-өзі қол қойған сертификатты құратын клиенттік және серверлік конфигурациялар.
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

`parse_client_hello_sni` QUIC-тің `CRYPTO` ағыны қайта пайдалана алатын бірдей слайс талдағышын ұсынады: ClientHello-ның қол жасасу денесі (бір байттық тип пен үш байттық ұзындықсыз) беріліп, алғашқы DNS атауы оқылады.

Кэш саясатын шақырушы жақ жауапты; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) осы ілмек негізінде бір ядролық сертификат кэшін ұсынады.

Ядроға өткізуді қосу үшін алдымен кілттерді шығарып алу мүмкіндігін қосыңыз, содан кейін Linux-қа арналған құрастыруда `ktls` мүмкіндігін іске қосыңыз:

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

## Ядромен жүктемені босату күйі

`TlsStream::ktls_state()` осы байланыстың қай кезеңге жеткенін көрсетеді, ал `is_ktls_offloaded()` функциясы `ktls_state() == KtlsState::Offloaded` теңдігіне балама:

- `Unsupported`: Қазір әлі де пайдаланушы режиміндегі TLS қолданылады — құрастыруда `ktls` жоқ, тасымалдау жалаң дескриптор ала алмайды, ядрода `tls` модулі жоқ немесе пайдаланушы режиміндегі машина әлі де босатылмаған жазбаларды сақтап отыр;
- `CipherUnsupported`: Келісілген шифрлық жиынтыққа ядро жазба форматы жоқ, сондықтан ядро басқа жиынтықтарды босата алса да, байланыс пайдаланушы режимінде қалады;
- `Offloaded`: Ядро жазбаларды қорғауды өз қарамағына алды, пайдаланушы режиміндегі машина босатылды;
- `Failed`: Кілттерді тапсыру пайдаланушы режиміндегі машинаны алғанмен, орнату сәтсіз аяқталды, содан кейін байланыс `ConnectionAborted` қатесімен аяқталады.

`hio_trait::Cap::ktls` «компиляция және анықтау кезеңдерінде қолжетімділікті» сипаттайды, ал `KtlsState` «осы ағынның нақты қай кезеңге жеткенін» сипаттайды; екеуін шатастырмаңыз. `USER_TLS_SIZE` — пайдаланушы режиміндегі байланыс машинасының байт бойынша ең жоғары көлемі, ал `user_tls_size` осы ағынның қазіргі пайдаланған көлемін қайтарады; босатқаннан кейін ол 0 болады.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` және `ktls_key_of_raw` rustls нұсқасын, шифрлық жиынтықты және трафик кілттерін kTLS көрсетіліміне түрлендіруді ұсынады; олар тек драйвер жағындағы орнату параметрлерін құру кезінде қолданылады.

rustls конфигурациясында `alpn_protocols` параметрін орнатқаннан кейін қол алысу аяқталған сәтте келісім нәтижесін сұрауға болады:

```rust
let proto = tls.alpn_protocol();
```

## Оқу мен жазуды бөлу

Қол алысу аяқталғаннан кейін `TlsStream` ағынын екі жартыға бөліп, оқу мен жазу жұмыстарын жеке-жеке жүргізуге болады:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` тек бір `FnOnce(S) -> (R, W)` қабылдайды, сондықтан TLS қабаты нақты сокет түріне тәуелді емес; тасымалды бөле алатын кез келген closure де қолданыла алады.

Екі жарты да TLS күйін және екі бағыттың бір ядролық қақпаларын бөліседі: шифрланған мәтінді оқу тек оқу қақпасын иеленеді, жазбаларды жіберу тек жазу қақпасын иеленеді; бір жақ желіні күтіп тұрғанда екінші жақ жіберуді жалғастыра алады. Әр жарты `is_ktls_offloaded`, `user_tls_size` және `alpn_protocol` әдістерін ұсынады. Бөлінгеннен кейінгі ALPN сұрауына бір байттық кэштегі мән арқылы жауап беріледі; `h2`, `http/1.1` протоколдарынан басқалары туралы бөлуге дейін тек `TlsStream` хабарлайды.

Төмендегі толық әрі орындалатын мысал `examples/tls_echo.rs` файлына сәйкес келеді:

```rust
//! TLS тыңдауышы мен TLS клиенті арқылы бір бөлік жүкті қайтару.
//!
//! Бағдарлама детерминистік жад бэкенді ішінде жұмыс істейді: сертификат процесс ішінде жасалады, ал екі жақтың қол жасасуын бір ядролық орындаушы
//! опрос арқылы ілгерілетеді, сондықтан шығарылған жүк ұзындығы кез келген платформада бірдей болады.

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

/// Өзін-өзі қол қойған сертификаттағы сервер атауы.
const SERVER_NAME: &str = "localhost";

/// Клиент жіберген және қайтаруды күткен байт саны.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Бірдей өзін-өзі қол қойған сертификатты құратын клиенттік және серверлік конфигурациялар.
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
    // Сервер бір байланысты қабылдап, бір бөлік жүкті оқып алып, сол күйінде қайтарады.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клиент алдымен байланысты жабады; оған дейін қайтарылған деректерді әлі де оқуға болады.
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

    // Клиенттің байланысты жабу туралы хабарламасы сервердің оқуын аяқтайды, ал сервер тасымалдау байланысын жабу алдында
    // өз жабу хабарламасын жібереді.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Өнімділікті бағалау егжей-тегжейлері

${ ./bench/detail.md }
