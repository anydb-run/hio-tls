# hio_tls

Warstwa TLS w hio. Bezpośrednio steruje bezbuforową maszyną stanową [rustls](https://docs.rs/rustls), działając na dowolnym strumieniu `AsyncReadRentVec + AsyncWriteRentVec`, bez utrzymywania stałych buforów 16 KB na odbiór i wysyłanie dla każdego połączenia.

Zaszyfrowane dane odczytywane do bloku puli buforów są przetwarzane in place przez rustls; odszyfrowany tekst jawny jest zapisywany bezpośrednio do buforu wywołującego. Blok jest zwracany do puli zaraz po wyczerpaniu. Nieużywane połączenia utrzymujące żywość nie zajmują żadnego bloku bufora; maszyna stanów w przestrzeni użytkownika zajmuje ok. 1,2 KB.

Domyślnie funkcja nie jest włączana. Po włączeniu `ktls` w systemie Linux klucze do odbioru i wysyłania są przekazywane jądru zaraz po zakończeniu uzgadniania: ochrona rekordów przenoszona jest do gniazda, pamięć TLS w przestrzeni użytkownika spada do 0, a mechanizmy bezkopiowania, takie jak `send_file`, mogą bezpośrednio działać na zaszyfrowanym połączeniu. `ktls_compiled()` w czasie kompilacji zgłasza, czy bieżące wybudowanie posiada tę możliwość, bez sondowania jądra.

## Ocena wydajności

${ ./bench.md }

## Kluczowe cechy

- Maszyna stanów bez buforowania: połączenie przechowuje wyłącznie stan rustls i tabelę kluczy, bez rozszerzalnego podwójnego bufora rekordów.
- Zero zajęcia w stanie bezczynnym: okno szyfrogramu (`rx_buf`) i tymczasowy tekst jawny (`PlainBuf`) to dwa niezależne bloki przydzielane na żądanie; po opróżnieniu lub przejściu w stan bezczynności są natychmiast zwracane do `BufPool`, `live_block_cnt` wraca do 0; okno szyfrogramu rośnie na żądanie od 4 KB.
- Strumieniowe odczyty i zapisy na poziomie rekordów: pojedyncze odczytywanie i przetwarzanie jednego rekordu; zapisy z dużego bufora są automatycznie dzielone na wiele rekordów i w ramach jednego wywołania wysyłane zbiorczo do maksymalnie 64 KB. Zeszyfrowane dane zbiorcze są zapisywane jako pojedynczy blok puli za pomocą jednego wywołania `write_all`, a resztki niezaszyfrowanych danych z małego bufora są tymczasowo przechowywane do następnego odczytu. Gdy okno buforowania również się zapełni, deszyfrowane już rekordy w rustls pozostają do następnego odczytu i nie są oczekiwane na przekazanie.
- Czyste częściowe zamknięcie: `shutdown` w ścieżce użytkownika najpierw wysyła `close_notify`, a następnie zamyka dolny kierunek zapisu; po zamknięciu przez drugą stronę odczyt zwraca 0, a przecięcie zgłasza `UnexpectedEof`.
- Odciążenie do jądra: w funkcji `ktls` obiekt `AsKtlsFd` transmisji zgłasza `ktls_supported()` oraz surowy deskryptor; po zakończeniu uzgadniania i braku danych resztkowych klucze są przekazywane do `install_ktls` sterownika, który instaluje kTLS. Jeśli transmisja lub jądro nie są wspierane, działanie płynnie pozostaje w przestrzeni użytkownika. Ten crate nie zależy bezpośrednio od `hio_linux_sys`.
- Przekazywanie i zerowe sprzężenie: `TlsStream` przekazuje dane do `AsDriverSock`, a `hio_fs::send_file` może bezpośrednio zapisywać na strumieniu TLS; ten crate nie jest bezpośrednio sprzężony z funkcją zbiorczego nasłuchiwania w bezczynności — wywołujący może w stanie bezczynności za pomocą `into_parts` / `from_parts` odzyskać bazowy `TcpStream` oraz `TlsState` i przekazać je do zarządzania przez `hio_tcp::idle::IdleTcpSet`.
- Negocjacja ALPN: `alpn_protocol` zwraca protokół aplikacji wybrany podczas uzgadniania; w kompaktowym, 16-bajtowym przechowywaniu inline przechowywane są popularne protokoły oraz niestandardowe protokoły o długości do 14 bajtów, a protokoły dłuższe są automatycznie przenoszone do oszczędnej pamięci zewnętrznej. `TlsStream`, `TlsSplit` i `TlsState` pozostają w pełni zachowane nawet po odciążeniu do jądra.
- Wierność błędów: `TlsError::Io` bezpośrednio zawiera `hio_trait::IoError`; rodzaje błędów i oryginalne kody na niższym poziomie nie są tracone podczas mapowania na `io::Error`, a konwersja nie wymaga alokacji.
- Pełny dupleks i podział: `into_split_with` dzieli połączenie na `TlsReadHalf` i `TlsWriteHalf` zgodnie z domknięciem dostarczonym przez wywołującego; oba dereferencjonują do `TlsSplit<R, W>`, współdzieląc ten sam stan TLS, z jedną blokadą na rdzeń dla każdego kierunku, co pozwala na jednoczesny postęp w odczycie i zapisie. `TlsSplit` udostępnia `is_ktls_offloaded`, `user_tls_size` oraz `alpn_protocol`.

## Semantyka po offloadzie do jądra

Po przekazaniu ochrony rekordów do jądra przestrzeń użytkownika nie dekoduje już żadnych rekordów TLS, co powoduje trzy różnice:

- Ścieżka Linux kTLS rozpoznaje i przetwarza 2-bajtowy alert TLS `close_notify`, sprowadzając `EIO` spowodowane normalnym zamknięciem przez drugą stronę do EOF `Ok(0)` przy jednoczesnym zachowaniu pozostałych rzeczywistych błędów `EIO`. Inne nieobsłużone rekordy kontrolne (np. `NewSessionTicket` w TLS 1.3) nadal są ujawniane przez `EIO`. Serwer po odciążeniu, jeśli druga strona odczytuje dane za pomocą zwykłych `recv`/`read`, powinien ustawić `send_tls13_tickets = 0`.
- Jądro nie może aktywnie wysłać `close_notify`; `shutdown` po offloadzie wykonuje jedynie częściowe zamknięcie TCP.
- `KeyUpdate` i buforowane bilety sesji są zwalniane wraz z maszyną stanową w przestrzeni użytkownika. Jądro deszyfruje rekordy; `KeyUpdate` i `NewSessionTicket` nie wracają do przestrzeni użytkownika, a kTLS nie posiada interfejsu do instalowania nowych kluczy, dlatego połączenie po odciążeniu nie śledzi `KeyUpdate` ani limitu poufności zestawu szyfrów. Długotrwałe połączenia muszą zostać ponownie nawiązane przed osiągnięciem tego limitu lub pozostać w TLS w przestrzeni użytkownika.

## Struktura plików

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` oraz `KtlsState`. Zgodnie z odpowiedzialnością kod podzielono na `connector.rs` (punkty wejściowe dla klienta i serwera), `state.rs` (maszyna stanów i okno rekordów), `record/` (szyfrowanie i deszyfrowanie rekordów: `mod.rs` rozdziela zadania, `decrypt.rs` deszyfruje, `encrypt.rs` szyfruje), `drive.rs` (sterownik transmisji), `rw.rs` (transmisja odczytu i zapisu), `handshake.rs` (uzgadnianie, odświeżanie i zamykanie), `split.rs` (`TlsSplit` oraz połówki odczytu i zapisu), `sni.rs` (przyrostowe wykrywanie ClientHello SNI i parsowanie fragmentów), `ktls.rs` (odciążenie do jądra) oraz `idle.rs` (`TlsState` oraz punkty wejściowe do montowania i demontowania).
- `src/ktls.rs`: czysto-rustowa konwersja kluczy ruchu na `KtlsKey`; wykrywanie możliwości odciążenia i instalacja w gnieździe należą do kontraktu transmisji `AsKtlsFd`, a ten crate nie nadaje nazw pakietom platformowym.
- `src/error.rs`: `TlsError` oraz mapowanie na `io::Error`; wariant `Io` zachowuje oryginalny `hio_trait::IoError`.
- `examples/tls_echo.rs`: pełna demonstracja uzgadniania, odbijania danych i zamykania; `examples/sni_resolver.rs`: demonstracja uzgadniania z konfiguracją dostarczaną przez funkcję zwrotną parsowania SNI.

## Użycie i interfejsy

Klient używa `TlsConnector::connect`, a serwer `TlsAcceptor::accept`. Oba przyjmują dowolny strumień implementujący `TlsIo` i mogą być kopiowane; przekazany podczas tworzenia `Rc<BufPool>` zapewnia okno dla każdego strumienia, współdzieląc z głównym buforem ten sam mechanizm odzyskiwania co 1 Hz.

W zwykłej konfiguracji `TlsIo` jest równoważne `AsyncReadRentVec + AsyncWriteRentVec`; w systemie Linux przy włączonym `ktls` wymagany jest również `AsKtlsFd`. `TlsStream::get_ref` pożycza bazową warstwę transmisji.

Gdy certyfikat zmienia się wraz z SNI, użyj `TlsAcceptor::accept_with_resolver`. Odczytuje on pierwszy ClientHello do zbuforowanego bloku, oczekuje na zwrotne wywołanie analizy z nazwą hosta podaną przez klienta, a następnie przekazuje ten sam blok do uzgadniania, dzięki czemu zaszyfrowane dane nie są odczytywane ponownie. Jeśli zwrotne wywołanie zwróci `None`, połączenie zostaje zakończone z błędem `TlsError::NoCertificate`.

Poniższy przykład odpowiada plikowi `examples/sni_resolver.rs`:

```rust
//! Analizuje konfigurację serwera na podstawie SNI z symulowanego połączenia TLS.
//!
//! Certyfikat jest generowany wewnątrz procesu, a zwrotne wywołanie analizy ma dostęp do nazwy hosta podanej przez klienta; serwer odczytuje jedną porcję danych,
//! a następnie zamyka połączenie. Cały proces przebiega na deterministycznym backendzie pamięci.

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

/// Nazwa serwera zawarta w certyfikacie samopodpisanym.
const SERVER_NAME: &str = "tenant.example.com";

/// Bajki wysłane przez klienta.
const PAYLOAD: &[u8] = b"ping";

/// Konfiguracje klienta i serwera do utworzenia tego samego certyfikatu samopodpisanego.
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

`parse_client_hello_sni` udostępnia ten sam parser oparty na wycinku, który może być współdzielony przez strumień `CRYPTO` w QUIC: przyjmuje ciało uzgadniania ClientHello (bez bajtu typu i trzjbajtowej długości) i odczytuje pierwszą nazwę DNS.

Za strategię buforowania odpowiada wywołujący; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) na bazie tego punktu rozszerzenia oferuje bufor certyfikatów dla pojedynczego rdzenia.

Aby włączyć offloading do jądra, najpierw włącz wydobycie kluczy, a następnie włącz funkcję `ktls` w budowaniu na Linux:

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

## Stan odciążenia jądra

`TlsStream::ktls_state()` wskazuje, do jakiego etapu dotarło dane połączenie; `is_ktls_offloaded()` jest równoważne z `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: nadal używane jest TLS w trybie użytkownika — w konfiguracji brakuje `ktls`, warstwa transportu nie może uzyskać surowego deskryptora, w jądrze nie ma modułu `tls` lub maszyna stanów w trybie użytkownika wciąż ma w kolejce nieopróżnione rekordy;
- `CipherUnsupported`: uzgodniony zestaw szyfrów nie ma formatu rekordu obsługiwanego przez jądro; nawet jeśli jądro potrafi odciążyć inne zestawy szyfrów, połączenie pozostaje w trybie użytkownika;
- `Offloaded`: jądro przejęło ochronę rekordów, a maszyna stanów w trybie użytkownika została zwolniona;
- `Failed`: przekazanie kluczy przejęło maszynę stanów w trybie użytkownika, ale instalacja nie powiodła się; od tego momentu połączenie zgłasza błąd `ConnectionAborted`.

`hio_trait::Cap::ktls` opisuje „dostępność w czasie kompilacji i detekcji", natomiast `KtlsState` opisuje „faktyczny etap, do którego dotarł ten strumień" — nie należy ich mylić. `USER_TLS_SIZE` określa maksymalną liczbę bajtów zajmowanych przez maszynę stanów TLS w trybie użytkownika, a `user_tls_size` zwraca aktualne zużycie dla danego strumienia; po odciążeniu wynosi 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` oraz `ktls_key_of_raw` udostępniają konwersję wersji rustls, zestawu szyfrów i kluczy ruchu na reprezentacje kTLS; są one używane wyłącznie podczas tworzenia parametrów instalacji po stronie sterownika.

Po ustawieniu `alpn_protocols` w konfiguracji rustls, po zakończeniu negocjacji można odczytać wynik:

```rust
let proto = tls.alpn_protocol();
```

## Rozdzielanie odczytu i zapisu

Po zakończeniu negocjacji można rozdzielić `TlsStream` na dwie połówki, aby odczyt i zapis postępowały niezależnie:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` przyjmuje wyłącznie `FnOnce(S) -> (R, W)`, więc warstwa TLS nie zależy od konkretnego typu gniazda — wystarczy dowolne zamknięcie potrafiące rozdzielić transport.

Obie połówki współdzielą stan TLS i spinlocki w obu kierunkach: odczyt szyfrogramu blokuje tylko spinlock czytania, wysyłanie rekordów tylko spinlock zapisu — gdy jedna strona czeka na sieć, druga wciąż może wysyłać. Każda połówka udostępnia `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`. ALPN po rozdzielaniu jest zwracany z jednobajtowej pamięci podręcznej; protokoły inne niż `h2` i `http/1.1` są raportowane wyłącznie przez `TlsStream` przed rozdzielaniem.

Poniżej pełny, działający przykład odpowiadający `examples/tls_echo.rs`:

```rust
//! Odbija jedną porcję danych za pomocą nasłuchiwacza TLS i klienta TLS.
//!
//! Program działa na deterministycznym backendzie pamięci: certyfikat jest generowany wewnątrz procesu, a uzgadnianie po obu stronach jest napędzane przez pojedynczego wykonawcę
//! za pomocą wywołań cyklicznych, dzięki czemu długość odbitej porcji danych jest taka sama na każdej platformie.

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

/// Nazwa serwera zawarta w certyfikacie samopodpisanym.
const SERVER_NAME: &str = "localhost";

/// Liczba bajków wysłanych przez klienta i oczekiwanych do odbicia.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfiguracje klienta i serwera do utworzenia tego samego certyfikatu samopodpisanego.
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
    // Serwer przyjmuje połączenie, odczytuje jedną porcję danych i odbija ją bez zmian.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klient zamyka połączenie jako pierwszy; do tego momentu odbite dane pozostają dostępne do odczytu.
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

    // Powiadomienie o zamknięciu od klienta kończy odczyt po stronie serwera, a serwer przed zamknięciem transmisji
    // wysyła własne powiadomienie o zamknięciu.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Szczegóły oceny wydajności

${ ./bench/detail.md }
