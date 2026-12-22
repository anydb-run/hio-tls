# hio_tls

TLS слой на hio. Той директно управлява безбуферната крайна машина на [rustls](https://docs.rs/rustls) и работи върху произволен поток, реализиращ `AsyncReadRentVec + AsyncWriteRentVec`, без постоянно заделяне на 16 KB буфери за приемане и изпращане за всяка връзка.

Шифртекстът се прочита в блок от буферния пул и се предава на rustls на място за обработка; декодираният открит текст се записва директно в буфера на извикващия; блокът се връща веднага в пула щом бъде изчерпан. Бездейни keep-alive връзки не заемат нито един буферен блок; потребителската машина на състояния е ~1.2 KB.

По подразбиране функционалността не е активирана. При включване на `ktls` в Linux ключовете за приемане и изпращане се предават на ядрото веднага след приключване на ръкостискането: защитата на записите се прехвърля в сокета, TLS паметта в потребителското пространство намалява до 0, а предаватели с нулево копиране като `send_file` могат директно да работят върху вече шифрованата връзка. `ktls_compiled()` съобщава на време на компилиране дали текущата сглобка разполага с тази възможност, без да изследва ядрото.

## Оценка на производителността

${ ./bench.md }

## Основни характеристики

- Небуферна машина на състояния: връзката задържа само състоянието и таблицата с ключове на rustls, без разширяема двойна записна буфер.
- Нулево заемане при бездействие: прозорецът за шифртекст (`rx_buf`) и междинният открит текст (`PlainBuf`) са два независими блока, заделени по изискване; при изпразване или бездействие на всеки от тях се връща веднага в `BufPool`, `live_block_cnt` се връща към 0; прозорецът за шифртекст расте по изискване от 4 KB нагоре.
- Потоково четене и записване на ниво запис: при всяко четене се обработва по един запис; при записване с голям буфер данните автоматично се разделят на множество записи и се изпращат пакетно в рамките на един повик — до максимум 64 KB. Шифрираният пакет се записва като един блок от пула чрез единичен `write_all`, а останалият нешифрован данък от малкия буфер се запазва за следващото четене. Когато и прозорецът за временно съхранение се запълни, вече дешифрираните записи в rustls също се оставят за следващото четене и не се чака тяхното предаване.
- Чисто половинчато затваряне: `shutdown` в потребителския път първо изпраща `close_notify`, после затваря долната изпращаща посока; след като контрагентът затвори, четенето връща 0, а отрязване докладва `UnexpectedEof`.
- Деелегация към ядрото: при включена функционалност `ktls` предавателят `AsKtlsFd` докладва `ktls_supported()` и големия файлов дескриптор; при завършено ръкостискане и липса на остатъчни данни ключовете се предават на `install_ktls` на драйвера, който инсталира kTLS. Ако предавателят или ядрото не подкрепят това, обработката безпроблемно остава в потребителското пространство. Тази crate не зависи директно от `hio_linux_sys`.
- Препредаване и нулево обвързване: `TlsStream` препредава `AsDriverSock`; `hio_fs::send_file` може директно да пише върху TLS потока. Тази crate не е директно обвързана с функционалността за пакетно наблюдение при бездействие — извикващият може при бездействие да извлече базовия `TcpStream` и `TlsState` чрез `into_parts` / `from_parts` и да ги повери на `hio_tcp::idle::IdleTcpSet` за управление.
- ALPN споразумение: `alpn_protocol` връща приложния протокол, избран при ръкостискането; 16-байтовото компактно съхранение инлайнва често срещаните и потребителските протоколи с дължина до 14 байта, а прекалено дългите автоматично преминават към оптимизирано съхранение. `TlsStream`, `TlsSplit` и `TlsState` остават напълно запазени дори след деелегация към ядрото.
- Вярност при грешки: `TlsError::Io` директно съдържа `hio_trait::IoError`; видът и оригиналният код на грешката от по-ниско ниво не се губят при преобразуването към `io::Error`, а преобразуването не аллокира.
- Пълнодуплексно разделяне: `into_split_with` разделя връзката на `TlsReadHalf` и `TlsWriteHalf` чрез затваряща функция, предоставена от извикващия; и двете се разпознават като `TlsSplit<R, W>`, споделят общо TLS състояние, като за всяка посока има по един едноядрен шлюз, така че четенето и писането могат да напредват едновременно. `TlsSplit` предоставя `is_ktls_offloaded`, `user_tls_size` и `alpn_protocol`.

## Семантика след преход в ядрото

След като защитата на записи се предаде на ядрото, потребителското пространство вече не декодира нито една TLS записка, което води до три разлики:

- Пътят Linux kTLS разпознава и консумира 2-байтовото TLS предупреждение `close_notify`, като превръща `EIO`, породено от коректното затваряне от отсрещната страна, в EOF `Ok(0)`, но запазва останалите истински `EIO`; другите необработени контролни записи (напр. TLS 1.3 `NewSessionTicket`) продължават да се разкриват чрез `EIO`. Ако отсрещната страна чете чрез обикновено `recv`/`read`, сървърът след деелегация трябва да зададе `send_tls13_tickets = 0`.
- Ядрото не може активно да изпрати `close_notify`; `shutdown` след преход извършва само TCP половинчато затваряне.
- `KeyUpdate` и кешът на сесийните билети се освобождават заедно с крайната машина в потребителското пространство. Ядрото дешифрира записите, така че `KeyUpdate` и `NewSessionTicket` не се връщат в потребителското пространство, а kTLS не предлага интерфейс за инсталиране на нови ключове — по тази причина връзката след деелегация не следва `KeyUpdate` и не проследява границата на поверителност на шифровъчния комплект; дълготрайните връзки трябва да се пресъздадат преди достигане на тази граница или да останат в TLS в потребителското пространство.

## Структура на файловете

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` и `KtlsState`. Разделено по отговорности: `connector.rs` (входни точки за клиент и сървър), `state.rs` (крайна машина и прозорец за записи), `record/` (шифриране и дешифриране на записи: `mod.rs` разпределя, `decrypt.rs` дешифрира, `encrypt.rs` шифрира), `drive.rs` (драйвер на предаването), `rw.rs` (предаване на четене и писане), `handshake.rs` (ръкостискане, обновяване и затваряне), `split.rs` (`TlsSplit` и половините за четене и писане), `sni.rs` (инкрементално откриване на ClientHello SNI и парсер за срезове), `ktls.rs` (деелегация към ядрото), `idle.rs` (`TlsState` и входни точки за сглобяване и разглобяване).
- `src/ktls.rs`: чисто Rust преобразуване на ключовете за трафик в `KtlsKey`; откриването на възможност за деелегация и инсталирането в сокета са част от договора за предаване на `AsKtlsFd`, а тази crate не задава имена на платформени пакети.
- `src/error.rs`: `TlsError` и преобразуването му към `io::Error`; вариантът `Io` запазва `hio_trait::IoError` непроменен.
- `examples/tls_echo.rs`: пълен пример за ръкостискане, ехо и затваряне; `examples/sni_resolver.rs`: пример за ръкостискане, чиято конфигурация се предоставя чрез обратен повик при разрешаване на SNI.

## Използване и интерфейси

Клиентът използва `TlsConnector::connect`, а сървърът — `TlsAcceptor::accept`. И двете приемат произволен поток, реализиращ `TlsIo`, и могат да се клонират; предаденият при създаване `Rc<BufPool>` осигурява прозорец за всеки поток и споделя един и същ пул от основни буфери с повторно използване на честота 1 Hz.

`TlsIo` е еквивалентен на `AsyncReadRentVec + AsyncWriteRentVec` при обикновена сглобка; в Linux при включена `ktls` се изисква и `AsKtlsFd`. `TlsStream::get_ref` предоставя заеман достъп до базовия предавател.

Когато сертификатът се променя според SNI, използвайте `TlsAcceptor::accept_with_resolver`. Методът прочита първия ClientHello в пулиран блок, очаква обратната връзка за разрешаване с хост името, предоставено от клиента, после предава същия блок на ръкопляскането, така че шифрованите данни не се четат повторно. Когато обратната връзка върне `None`, връзката се прекратява с `TlsError::NoCertificate`.

Следващият пример съответства на `examples/sni_resolver.rs`:

```rust
//! Разрешава конфигурацията на сървъра въз основа на SNI от симулирана TLS връзка.
//!
//! Сертификатът се генерира в рамките на процеса; обратната връзка за разрешаване вижда хост името, предоставено от клиента; след като сървърът прочете един товарен блок,
//! той затваря връзката. Целият процес се изпълнява върху детерминистичен бекенд за памет.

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

/// Името на сървъра, носено от самоподписания сертификат.
const SERVER_NAME: &str = "tenant.example.com";

/// Байтовете, изпратени от клиента.
const PAYLOAD: &[u8] = b"ping";

/// Конфигурации на клиента и сървъра, използващи един и същ самоподписан сертификат.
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

`parse_client_hello_sni` предоставя един и същ парсер на срезове за повторно използване от `CRYPTO` потока на QUIC: приема тялото на ръкопляскането на ClientHello (без байта тип и трибайтовата дължина) и чете първото DNS име.

Стратегията за кеширане е отговорност на повикващия; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) предоставя кеширане на сертификати за едно ядро върху този хук.

За да се активира преход в ядрото, първо се включва извличане на ключове, после се активира функцията `ktls` в Linux изграждането:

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

## Състояние на ядреното офлоудване

`TlsStream::ktls_state()` показва докъде е стигнала тази връзка, а `is_ktls_offloaded()` е еквивалентно на `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: все още се използва TLS в потребителско състояние — в конфигурацията няма `ktls`, транспортът не може да получи необработен дескриптор, ядрото няма модул `tls` или потребителската машина със състояния все още държи непрочетени записи;
- `CipherUnsupported`: договореният набор от шифри няма съответен формат на запис в ядрото; дори ядрото да може да офлоудва други набори от шифри, връзката остава в потребителско състояние;
- `Offloaded`: ядрото поема защитата на записите, а потребителската машина със състояния вече е освободена;
- `Failed`: предаването на ключовете вече е отнело потребителската машина със състояния, но инсталацията е неуспешна; от този момент нататък връзката генерира грешка `ConnectionAborted`.

`hio_trait::Cap::ktls` описва „достъпността по време на компилиране и откриване", а `KtlsState` описва „докъде фактически е стигнал този поток" — не ги смесвайте. `USER_TLS_SIZE` е горната граница в байтове за потребителската машина със състояния на връзката, а `user_tls_size` връща текущото ѝ използване; след офлоудване стойността е 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` и `ktls_key_of_raw` предоставят преобразуването на версията на rustls, набора от шифри и ключовете за трафик към представянето на kTLS; те се използват само при създаването на параметрите за инсталация от страна на драйвера.

След задаване на `alpn_protocols` в конфигурацията на rustls, при завършване на ръкостискането може да се запита резултатът от преговорите:

```rust
let proto = tls.alpn_protocol();
```

## Разделяне на четене и писане

След завършено ръкостискане `TlsStream` може да се раздели на две половини, за да напредват четене и писане независимо:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` приема само едно `FnOnce(S) -> (R, W)`, така че TLS слойът не зависи от конкретния тип сокет – всяко затваряне, способно да раздели предаването, е подходящо.

Двете половини споделят TLS състоянието и едноядровите врати за двете посоки: четенето на шифртекст заема само четящата врата, изпращането на записи – само пишещата врата; когато едната страна чака мрежата, другата може да изпраща. Всяка половина предоставя `is_ktls_offloaded`, `user_tls_size` и `alpn_protocol`. ALPN след разделянето се отговаря от еднобайтов кеш; протоколи извън `h2` и `http/1.1` се докладват само преди разделянето от `TlsStream`.

Полният изпълним пример по-долу съответства на `examples/tls_echo.rs`:

```rust
//! Ехоира товар чрез TLS слушател и TLS клиент.
//!
//! Програмата се изпълнява върху детерминистичен бекенд за памет: сертификатът се генерира в рамките на процеса, а ръкопляскането и от двете страни се извършва от
//! едноядров изпълнител, който ги подхваща циклично, така че отпечатаната дължина на товара е еднаква на всяка платформа.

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

/// Името на сървъра, носено от самоподписания сертификат.
const SERVER_NAME: &str = "localhost";

/// Броят байтове, изпратени от клиента и очаквани обратно.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Конфигурации на клиента и сървъра, използващи един и същ самоподписан сертификат.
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
    // Сървърът приема връзка, прочита товар и го връща непроменен.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клиентът затваря пръв; преди това ехоираните данни все още могат да бъдат прочетени.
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

    // Уведомлението за затваряне от клиента прекратява четенето на сървъра, а сървърът, преди да затвори транспорта,
    // изпраща собственото си уведомление за затваряне.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Подробна оценка на производителността

${ ./bench/detail.md }
