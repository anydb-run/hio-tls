# hio_tls

TLS-слой hio. Он напрямую управляет безбуферной конечной машиной [rustls](https://docs.rs/rustls) и работает поверх любого потока, реализующего `AsyncReadRentVec + AsyncWriteRentVec`, избавляясь от постоянных буферов приёма и передачи размером 16 КБ для каждого соединения.

Шифрованный текст, считанный в блок пула буферов, передаётся rustls для обработки на месте; расшифрованный открытый текст записывается непосредственно в буфер вызывающей стороны; как только блок исчерпан, он сразу возвращается в пул. Свободные keep-alive-соединения не занимают ни одного блока буферов, конечный автомат пользовательского режима занимает около 1,2 КБ.

По умолчанию эта возможность не включена. После активации `ktls` в Linux ключи приёма и передачи передаются ядру сразу по завершении рукопожатия: защита записей переносится в сокет, объём памяти TLS в пользовательском пространстве падает до 0, а средства отправки без копирования, такие как `send_file`, могут напрямую работать с уже зашифрованным соединением. `ktls_compiled()` на этапе компиляции сообщает, поддерживает ли текущая сборка эту возможность, без проверки ядра.

## Оценка производительности

${ ./bench.md }

## Ключевые особенности

- Безбуферный конечный автомат: соединение хранит только состояние и таблицу ключей rustls, без расширяемого двойного буфера записей.
- Нулевое потребление в режиме ожидания: окно зашифрованных данных (`rx_buf`) и буфер для временного хранения открытого текста (`PlainBuf`) представляют собой два независимых блока, запрашиваемых по требованию. Как только один из них освобождается или становится пустым, он немедленно возвращается в `BufPool`, а `live_block_cnt` сбрасывается в 0; окно зашифрованных данных растёт по требованию, начиная с 4 КБ.
- Поточное чтение и запись на уровне записей: одно чтение обрабатывает одну запись; запись из крупного буфера автоматически разбивается на несколько записей и отправляется пакетом (до 64 КБ) в рамках одного вызова; пакетный шифртекст выводится как единый блок пула одним вызовом `write_all`; остаточный открытый текст из небольшого буфера откладывается до следующего чтения; когда окно отложенного буфера тоже переполняется, уже расшифрованные записи внутри rustls также откладываются до следующего чтения и не переходят в режим ожидания передачи.
- Чистое полузакрытие: `shutdown` в пользовательском режиме сначала отправляет `close_notify`, затем закрывает нижележащий канал записи; после закрытия стороной-соперником чтение возвращает 0, при усечении возникает `UnexpectedEof`.
- Разгрузка в ядро: при включённой возможности `ktls` передаваемый `AsKtlsFd` сообщает о `ktls_supported()` и необработанном дескрипторе. После завершения рукопожатия и отсутствия остаточных данных ключ передаётся драйверу через `install_ktls`, который устанавливает kTLS. Если передача или ядро не поддерживают эту возможность, работа плавно остаётся в пользовательском пространстве. Данный crate напрямую не зависит от `hio_linux_sys`.
- Прозрачная передача и полная независимость: `TlsStream` пересылает данные через `AsDriverSock`, а `hio_fs::send_file` позволяет напрямую записывать в TLS-поток. Этот crate не связан напрямую с возможностью пакетного ожидания в режиме простоя: при бездействии вызывающий код может с помощью `into_parts` / `from_parts` извлечь базовый `TcpStream` и `TlsState` и передать их на управление `hio_tcp::idle::IdleTcpSet`.
- Согласование ALPN: `alpn_protocol` возвращает выбранный в ходе рукопожатия прикладной протокол. В компактном встроенном хранилище на 16 байт размещаются распространённые протоколы и пользовательские протоколы длиной не более 14 байт; для более длинных протоколов автоматически используется экономичное хранилище. После разгрузки в ядро `TlsStream`, `TlsSplit` и `TlsState` остаются полностью сохранёнными.
- Точность ошибок: `TlsError::Io` напрямую содержит `hio_trait::IoError`. При преобразовании в `io::Error` тип и исходный код ошибки нижнего уровня не теряются, а само преобразование не требует выделения памяти.
- Полнодуплексное разделение: `into_split_with` разделяет соединение на `TlsReadHalf` и `TlsWriteHalf` с помощью предоставленной вызывающим кодом замычки. Оба объекта разыменовываются до `TlsSplit<R, W>`, разделяя одно и то же состояние TLS; для каждого направления выделяется отдельный однопоточный шлюз, поэтому чтение и запись могут выполняться одновременно. `TlsSplit` предоставляет методы `is_ktls_offloaded`, `user_tls_size` и `alpn_protocol`.

## Семантика после разгрузки в ядро

После передачи защиты записей в ядро пользовательский режим больше не разбирает ни одну TLS-запись, что порождает три отличия:

- Путь Linux kTLS распознаёт и обрабатывает 2-байтовое TLS-сообщение `close_notify`, преобразуя `EIO`, возникающее при корректном закрытии удалённой стороной, в EOF `Ok(0)`, при этом сохраняя остальные подлинные ошибки `EIO`. Неразобранные управляющие записи (например, `NewSessionTicket` в TLS 1.3) по-прежнему доступны через `EIO`. Если сервер после разгрузки получает от удалённой стороны обычные вызовы `recv`/`read`, следует установить `send_tls13_tickets = 0`.
- Ядро не может самостоятельно отправить `close_notify`, `shutdown` после разгрузки выполняет только полузакрытие TCP.
- Кэширование KeyUpdate и сессионных билетов освобождается вместе с конечной машиной в пользовательском пространстве. Ядро расшифровывает записи, поэтому KeyUpdate и NewSessionTicket не возвращаются в пользовательское пространство; кроме того, в kTLS нет интерфейса для установки новых ключей. Поэтому после разгрузки соединение не отслеживает KeyUpdate и лимиты конфиденциальности наборов шифров. Долговременные соединения должны самостоятельно восстанавливаться до достижения этого лимита или оставаться в TLS пользовательского пространства.

## Структура исходников

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` и `KtlsState`. Код разделён по назначению на `connector.rs` (точки входа для клиента и сервера), `state.rs` (конечная машина и окна записей), `record/` (шифрование и расшифровка записей: `mod.rs` выполняет распределение, `decrypt.rs` — расшифровку, `encrypt.rs` — шифрование), `drive.rs` (драйвер передачи), `rw.rs` (передача данных при чтении и записи), `handshake.rs` (рукопожатие, обновление и закрытие), `split.rs` (`TlsSplit` и половины чтения/записи), `sni.rs` (инкрементальное обнаружение SNI в ClientHello и парсер срезов), `ktls.rs` (разгрузка в ядро), `idle.rs` (входные точки для `TlsState` и операций сборки/разборки).
- `src/ktls.rs`: чистая реализация на Rust для преобразования ключей трафика в `KtlsKey`; обнаружение возможности разгрузки и установка сокетов относятся к контракту передачи `AsKtlsFd`, поэтому данный crate не определяет имена пакетов, специфичных для платформы.
- `src/error.rs`: `TlsError` и его отображение в `io::Error`; вариант `Io` сохраняет `hio_trait::IoError` в неизменном виде.
- `examples/tls_echo.rs`: полный пример рукопожатия, эха и закрытия; `examples/sni_resolver.rs`: пример рукопожатия, для которого конфигурация предоставляется через обратный вызов на основе SNI.

## Использование и интерфейсы

Клиент использует `TlsConnector::connect`, сервер — `TlsAcceptor::accept`. Оба принимают любой поток, реализующий `TlsIo`, и оба поддерживают клонирование. Переданный при создании `Rc<BufPool>` обеспечивает окна для каждого потока и совместно с основными буферами использует единый пул с периодом сборки мусора 1 Гц.

`TlsIo` в обычной сборке эквивалентен `AsyncReadRentVec + AsyncWriteRentVec`; при работе под Linux с включённым `ktls` также требуется `AsKtlsFd`. Метод `TlsStream::get_ref` предоставляет доступ к нижележащему транспортному слою.

Когда сертификат меняется в зависимости от SNI, используется `TlsAcceptor::accept_with_resolver`. Он считывает первое ClientHello в пул блоков, ожидает завершения асинхронного разрешения по имени хоста, переданному клиентом, а затем передаёт тот же блок в процесс согласования, поэтому зашифрованные данные не считываются повторно. Если обратный вызов возвращает `None`, соединение завершается с ошибкой `TlsError::NoCertificate`.

Следующий пример соответствует файлу `examples/sni_resolver.rs`:

```rust
//! Пример разрешения SNI для получения конфигурации сервера из одного симулированного TLS-соединения.
//!
//! Сертификат генерируется внутри процесса, а обратный вызов разрешения получает имя хоста, переданное клиентом; после этого сервер считывает одну полезную нагрузку
//! и закрывает соединение. Весь процесс выполняется на детерминированном бэкенде с памятью.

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

/// Имя сервера, содержащееся в самоподписанном сертификате.
const SERVER_NAME: &str = "tenant.example.com";

/// Байты, отправляемые клиентом.
const PAYLOAD: &[u8] = b"ping";

/// Конфигурации клиента и сервера для создания одного и того же самоподписанного сертификата.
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

Функция `parse_client_hello_sni` предоставляет единый парсер срезов для повторного использования в потоке `CRYPTO` протокола QUIC: она принимает тело согласования ClientHello (без однобайтового типа и трёхбайтовой длины) и считывает первое DNS-имя.

Стратегия кэширования определяется вызывающей стороной; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) поверх этого хука реализует однопоточное кэширование сертификатов.

Для включения разгрузки в ядро сначала активизируйте извлечение ключей, затем включите фичу `ktls` в Linux-сборке:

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

## Состояние разгрузки в ядро

Метод `TlsStream::ktls_state()` показывает, на каком этапе находится данное соединение; `is_ktls_offloaded()` эквивалентен `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: соединение по-прежнему использует TLS в пользовательском режиме — в сборке отсутствует `ktls`, транспорт не предоставляет необработанный дескриптор, в ядре нет модуля `tls` или пользовательская машина состояний ещё не завершила обработку оставленных записей;
- `CipherUnsupported`: согласованный набор шифров не имеет формата записи в ядре, поэтому соединение остаётся в пользовательском режиме, даже если ядро может разгружать другие наборы шифров;
- `Offloaded`: ядро взяло на себя защиту записей, а пользовательская машина состояний уже освобождена;
- `Failed`: обмен ключами забрал пользовательскую машину состояний, но установка завершилась неудачей; с этого момента соединение завершается с ошибкой `ConnectionAborted`.

`hio_trait::Cap::ktls` описывает «доступность на этапе компиляции и обнаружения», а `KtlsState` — «на каком фактическом этапе находится данный поток»; эти понятия не следует путать. `USER_TLS_SIZE` задаёт максимальный размер в байтах для машины состояний пользовательского режима; `user_tls_size` возвращает текущий размер, занимаемый потоком, а после разгрузки возвращает 0.

Функции `ktls_version`, `ktls_cipher`, `ktls_key_of_secret` и `ktls_key_of_raw` предоставляют преобразования версии rustls, набора шифров и ключей трафика в представления kTLS; они используются только при формировании параметров установки на стороне драйвера.

После установки `alpn_protocols` в конфигурации rustls результат переговоров можно запросить по завершении рукопожатия:

```rust
let proto = tls.alpn_protocol();
```

## Разделение чтения и записи

После завершения рукопожатия `TlsStream` можно разделить на две половины, чтобы чтение и запись продвигались независимо:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` принимает только `FnOnce(S) -> (R, W)`, поэтому TLS-слой не зависит от конкретного типа сокета — подойдёт любое замыкание, способное разделить транспорт.

Обе половины разделяют TLS-состояние и однопоточные блокировки в двух направлениях: чтение шифрованного текста занимает только блокировку чтения, отправка записей — только блокировку записи; пока один конец ждёт сеть, другой может отправлять. Каждая половина предоставляет `is_ktls_offloaded`, `user_tls_size` и `alpn_protocol`. ALPN после разделения отвечает однобайтовый кэш, протоколы, отличные от `h2` и `http/1.1`, отчитываются только через `TlsStream` до разделения.

Ниже приведён полный рабочий пример, соответствующий `examples/tls_echo.rs`:

```rust
//! Пример эха полезной нагрузки через TLS-слушатель и TLS-клиент.
//!
//! Программа работает на детерминированном бэкенде с памятью: сертификаты генерируются внутри процесса, а согласование с обеих сторон
//! продвигается опросом однопоточного исполнителя, поэтому длина выведенной полезной нагрузки одинакова на любой платформе.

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

/// Имя сервера, содержащееся в самоподписанном сертификате.
const SERVER_NAME: &str = "localhost";

/// Количество байтов, отправляемых клиентом и ожидаемых к возврату.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Конфигурации клиента и сервера для создания одного и того же самоподписанного сертификата.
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
    // Сервер принимает одно соединение, считывает полезную нагрузку и возвращает её в неизменном виде.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клиент закрывается первым; до этого возвращённые данные всё ещё доступны для чтения.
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

    // Уведомление о закрытии со стороны клиента завершает чтение на сервере, после чего сервер
    // отправляет собственное уведомление о закрытии перед завершением передачи.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Подробные результаты оценки производительности

${ ./bench/detail.md }
