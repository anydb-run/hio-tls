# hio_tls

TLS-шар hio. Він безпосередньо керує безбуферною станомашинкою [rustls](https://docs.rs/rustls), працюючи на будь-якому потоці `AsyncReadRentVec + AsyncWriteRentVec`, і більше не утримує для кожного з'єднання постійні буфери приймання та передавання об'ємом 16 KB.

Шифротекст зчитується в блок пулу буферів і безпосередньо в ньому передається rustls для обробки, а розшифрований відкритий текст записується просто в буфер викликача; щойно блок вичерпано, його негайно повертають до пулу. З’єднання, що простоюють у режимі підтримки активності, не займають жодного блоку буфера, а автомат у просторі користувача займає близько 1,2 КБ.

За замовчуванням цю функцію не вмикають. Після увімкнення `ktls` у Linux щойно завершується рукопожаття, ключі надсилання та отримання передаються ядру: захист записів переміщується в сокет, обсяг TLS-пам'яті в користувацькому просторі зменшується до 0, а засоби відправлення без копіювання, такі як `send_file`, можуть працювати безпосередньо з уже зашифрованим з'єднанням. `ktls_compiled()` на етапі компіляції повідомляє, чи поточна збірка має таку можливість, не зондуючи ядро.

## Оцінка продуктивності

${ ./bench.md }

## Основні особливості

- Безбуферний скінченний автомат: з’єднання зберігає лише стан і таблиці ключів rustls, без подвійних буферів записів, що можуть збільшуватися.
- Нульове споживання під час простою: вікно шифротексту (`rx_buf`) і тимчасовий буфер відкритого тексту (`PlainBuf`) — два незалежні блоки, що виділяються за потреби; кожен негайно повертається до `BufPool`, щойно спорожніє або стане неактивним, а `live_block_cnt` повертається до 0; вікно шифротексту починається з 4 КБ і зростає за потреби.
- Потокове читання й запис на рівні записів: за один раз зчитується й обробляється один запис; записи з великого буфера автоматично розбиваються на кілька записів і за один виклик пакетно надсилаються обсягом до 64 КБ, а спакетований шифротекст записується як єдиний блок пула одним викликом `write_all`; залишки відкритого тексту з малого буфера тимчасово зберігаються до наступного зчитування; коли тимчасове вікно також заповнюється, уже розшифровані rustls записи також залишаються до наступного зчитування й не очікують передавання.
- Коректне напівзакриття: у шляху простору користувача `shutdown` спочатку надсилає `close_notify`, а потім закриває напрямок запису базового потоку; після закриття протилежною стороною читання повертає 0, а в разі усічення виникає помилка `UnexpectedEof`.
- Розвантаження ядра: у межах функції `ktls` транспортний `AsKtlsFd` повідомляє про `ktls_supported()` та сирий дескриптор; коли рукопожаття завершено й немає залишкових даних, ключ передається в `install_ktls` драйвера, який встановлює kTLS. Якщо транспорт або ядро не підтримують цю можливість, робота безперешкодно залишається в користувацькому просторі. Цей crate не залежить безпосередньо від `hio_linux_sys`.
- Прозора передача та нульова зв'язність: `TlsStream` пересилає `AsDriverSock`, а `hio_fs::send_file` може записувати безпосередньо в TLS-потік; цей crate не пов'язаний безпосередньо з функцією пакетного моніторингу в стані простою. Викликач може під час простою через `into_parts` / `from_parts` отримати базовий `TcpStream` та `TlsState` і передати їх на обслуговування `hio_tcp::idle::IdleTcpSet`.
- Узгодження ALPN: `alpn_protocol` повертає додатковий протокол, вибраний під час рукопожаття; у компактному сховищі на 16 байтів вбудовано поширені та користувацькі протоколи довжиною не більше 14 байтів, надто довгі протоколи автоматично переходять до зовнішнього невеликого сховища, а `TlsStream`, `TlsSplit` та `TlsState` після розвантаження ядра зберігаються в повному обсязі.
- Збереження достовірності помилок: `TlsError::Io` безпосередньо містить `hio_trait::IoError`; вид помилки нижнього рівня та початковий код не втрачаються під час відображення на `io::Error`, а перетворення не потребує виділення пам'яті.
- Повнодуплексне розділення: `into_split_with` за замкнутою функцією, наданою викликачем, розділяє з'єднання на `TlsReadHalf` та `TlsWriteHalf`; обидва через розіменування стають `TlsSplit<R, W>`, спільно використовуючи той самий стан TLS, для кожного напрямку — окреме одноядерне блокування, тож читання та запис можуть просуватися одночасно. `TlsSplit` надає `is_ktls_offloaded`, `user_tls_size` та `alpn_protocol`.

## Семантика після вивантаження в ядро

Після передачі захисту записів ядру простір користувача більше не розбирає жодних записів TLS, через що виникають три відмінності:

- Шлях Linux kTLS розпізнає та споживає 2-байтове TLS-попередження `close_notify`, коректно перетворюючи `EIO` від нормального закриття з боку іншої сторони на EOF `Ok(0)` і зберігаючи інші справжні `EIO`; решта необроблених контрольних записів (наприклад `NewSessionTicket` у TLS 1.3) і далі відкриваються через `EIO`. Після розвантаження, якщо інша сторона читає звичайним `recv`/`read`, серверу слід встановити `send_tls13_tickets = 0`.
- Ядро не може самостійно надіслати `close_notify`, тому після вивантаження `shutdown` лише виконує напівзакриття TCP.
- `KeyUpdate` та кеш сеансових квитків звільняються разом із машиною станів у користувацькому просторі. Ядро розшифровує записи, тому `KeyUpdate` та `NewSessionTicket` не повертаються в користувацький простір, а в kTLS немає інтерфейсу для встановлення нових ключів; отже після розвантаження з'єднання не відстежує `KeyUpdate` та не стежить за межею конфіденційності наборів шифрування. Тривалі з'єднання мають самостійно відновлюватися до досягнення цієї межі або залишатися в TLS у користувацькому просторі.

## Розташування файлів

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` та `KtlsState`. За призначенням розбито на `connector.rs` (вхідні точки для клієнта та сервера), `state.rs` (машина станів і вікно записів), `record/` (шифрування та розшифрування записів: `mod.rs` — розподіл, `decrypt.rs` — розшифрування, `encrypt.rs` — шифрування), `drive.rs` (драйвер транспорту), `rw.rs` (передача читання та запису), `handshake.rs` (рукопожаття, оновлення та закриття), `split.rs` (`TlsSplit` і половини читання/запису), `sni.rs` (поступове виявлення ClientHello SNI та розбірник надрізів), `ktls.rs` (розвантаження ядра), `idle.rs` (`TlsState` та вхідні точки розбирання/відновлення).
- `src/ktls.rs`: чисте перетворення ключа трафіку на `KtlsKey` мовою Rust; виявлення розвантаження та встановлення сокета належать до контракту транспорту `AsKtlsFd`, цей crate не задає назв платформних пакетів.
- `src/error.rs`: `TlsError` та його відображення на `io::Error`; варіант `Io` зберігає `hio_trait::IoError` без змін.
- `examples/tls_echo.rs`: повна демонстрація рукопожаття, ехо-відповіді та закриття; `examples/sni_resolver.rs` демонструє рукопожаття, конфігурацію якого надає зворотний виклик розбору SNI.

## Використання та інтерфейси

Клієнт використовує `TlsConnector::connect`, а сервер — `TlsAcceptor::accept`. Обидва приймають будь-який потік, що реалізує `TlsIo`, і обидва можна клонувати; переданий під час створення `Rc<BufPool>` забезпечує вікно для кожного потоку та спільно з основним буфером використовує той самий механізм повернення ресурсів з частотою 1 Гц.

`TlsIo` у звичайній збірці еквівалентний `AsyncReadRentVec + AsyncWriteRentVec`; у Linux за увімкненого `ktls` також потрібен `AsKtlsFd`. `TlsStream::get_ref` запозичує базовий транспорт.

Коли сертифікат змінюється залежно від SNI, використовуйте `TlsAcceptor::accept_with_resolver`. Він читає перший ClientHello у пул блоків, очікує на зворотний виклик розв'язання з іменем хоста, наданим клієнтом, а потім передає той самий блок узгодженню, тому зашифровані дані не читаються повторно. Якщо зворотний виклик повертає `None`, з'єднання завершується з `TlsError::NoCertificate`.

Нижче наведено приклад, що відповідає `examples/sni_resolver.rs`:

```rust
//! Розв'язування серверної конфігурації за SNI в емуляваному TLS-з'єднанні.
//!
//! Сертифікат створюється в межах процесу; зворотний виклик розв'язання баче ім'я хоста, надане клієнтом, а після того, як сервер прочитає один фрагмент даних,
//! з'єднання закривається. Увесь процес виконується на детермінованому бекенді пам'яті.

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

/// Ім'я сервера, міститься в самопідписаному сертифікаті.
const SERVER_NAME: &str = "tenant.example.com";

/// Байти, надіслані клієнтом.
const PAYLOAD: &[u8] = b"ping";

/// Конфігурації клієнта та сервера на основі одного й того самого самопідписаного сертифіката.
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

`parse_client_hello_sni` надає той самий розбірник на основі зрізів для повторного використання в потоці `CRYPTO` протоколу QUIC: передається тіло узгодження ClientHello (без однобайтового типу та трибайтової довжини), читається перше DNS-ім'я.

Політику кешування визначає сторона, що викликає; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) на основі цього хука забезпечує однокернове кешування сертифікатів.

Щоб увімкнути вивантаження в ядро, спершу ввімкніть вилучення ключів, а потім активуйте можливість `ktls` у збірці для Linux:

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

## Стани апаратного розвантаження у ядрі

`TlsStream::ktls_state()` показує, на якому етапі перебуває це з'єднання; `is_ktls_offloaded()` еквівалентне `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: нині все ще TLS у режимі користувача — у збірці відсутній `ktls`, транспорт не отримує необроблений дескриптор, у ядрі немає модуля `tls` або станова машина режиму користувача ще утримує незчитані записи;
- `CipherUnsupported`: для узгодженого набору шифрування немає формату записів у ядрі, тому навіть якщо ядро здатне розвантажувати інші набори, з'єднання залишається в режимі користувача;
- `Offloaded`: ядро взяло на себе захист записів, станова машина режиму користувача звільнена;
- `Failed`: передача ключів уже забрала станову машину режиму користувача, але встановлення завершилося невдало; з'єднання відтепер повідомляє про помилку `ConnectionAborted`.

`hio_trait::Cap::ktls` описує «доступність на етапах компіляції та виявлення», тоді як `KtlsState` описує «фактичний етап, якого досяг цей потік»; не плутайте їх. `USER_TLS_SIZE` — граничний розмір у байтах для станової машини з'єднання в режимі користувача; `user_tls_size` повертає поточне використання для цього потоку, після розвантаження — 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` та `ktls_key_of_raw` надають перетворення версії rustls, набору шифрування та ключів трафіку на представлення kTLS; вони використовуються лише під час створення параметрів встановлення на стороні драйвера.

Після налаштування `alpn_protocols` у конфігурації rustls результат узгодження можна перевірити одразу після завершення рукостискання:

```rust
let proto = tls.alpn_protocol();
```

## Розділення читання й запису

Після завершення рукостискання `TlsStream` можна розділити на дві половини, щоб читання й запис виконувалися незалежно:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` приймає лише один `FnOnce(S) -> (R, W)`, тому рівень TLS не залежить від конкретного типу сокета, і можна використовувати будь-яке замикання, здатне розділити транспорт.

Обидві половини спільно використовують стан TLS і одноядерні блокування для двох напрямків: читання шифротексту утримує лише блокування читання, надсилання записів — лише блокування запису, тож поки одна сторона чекає на мережу, інша все ще може надсилати. Кожна половина надає `is_ktls_offloaded`, `user_tls_size` та `alpn_protocol`. Після розділення відповідь про ALPN надається з однобайтового кешу; протоколи, відмінні від `h2` і `http/1.1`, повідомляє лише `TlsStream` до розділення.

Нижче наведено повний робочий приклад, що відповідає `examples/tls_echo.rs`:

```rust
//! Відображення одного фрагмента даних за допомогою TLS-слухача та TLS-клієнта.
//!
//! Програма працює на детермінованому бекенді пам'яті: сертифікат створюється в межах процесу, узгодження з обох боків опитується однокерновим виконавцем,
//! тому довжина виведених даних однакова на будь-якій платформі.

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

/// Ім'я сервера, міститься в самопідписаному сертифікаті.
const SERVER_NAME: &str = "localhost";

/// Кількість байтів, надісланих кліє
const PAYLOAD_LEN: usize = 64 * 1024;

/// Конфігурації клієнта та сервера, побудовані на основі одного й того самого самопідписаного сертифіката.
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
    // Сервер приймає одне з'єднання, зчитує вантаж і повертає його без змін.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клієнт закривається першим; до цього моменту віддзеркалені дані залишаються читабельними.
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

    // Повідомлення клієнта про закриття завершує зчитування на сервері; сервер, перед закриттям передачі,
    // надсилає власне повідомлення про закриття.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Деталі оцінки продуктивності

${ ./bench/detail.md }
