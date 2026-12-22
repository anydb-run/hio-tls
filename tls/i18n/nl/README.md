# hio_tls

De TLS-laag van hio. Hij stuurt de buffervrije state machine van [rustls](https://docs.rs/rustls) rechtstreeks aan, draait op elke `AsyncReadRentVec + AsyncWriteRentVec`-stroom en houdt niet langer per verbinding permanente 16 KB verzend-/ontvangstbuffers aan.

Cijfertekst wordt in een bufferpoolblok gelezen en ter plaatse aan rustls toegevoerd; de ontcijferde plaintext gaat direct naar de buffer van de aanroeper. Een blok wordt zodra het is geledigd onmiddellijk aan de pool teruggegeven. Inactieve keepalive-verbindingen verbruiken geen enkele bufferblok; de gebruikersruimte-statemachine is circa 1,2 KB.

Standaard is de feature niet ingeschakeld. Nadat `ktls` op Linux is ingeschakeld, worden de verzend- en ontvangstsleutels zodra de handshake is voltooid aan de kernel overgedragen: recordbescherming verplaatst naar de socket, TLS-geheugen in user space daalt naar 0, en zero-copy-verzenders zoals `send_file` kunnen direct op de reeds versleutelde verbinding worden toegepast. `ktls_compiled()` meldt op compileertijd of de huidige build over deze mogelijkheid beschikt, zonder de kernel te detecteren.

## Prestatiemetingen

${ ./bench.md }

## Belangrijkste kenmerken

- Bufferloze statemachine: een verbinding houdt alleen de rustls-status en het sleuteltableau aan, zonder opschuifbare record-dubbelbuffer.
- Nul-geheugenvoetprint bij inactiviteit: het cijfertekstvenster (`rx_buf`) en de gestaged plaintext (`PlainBuf`) zijn twee onafhankelijke, bij gebruik toegewezen blokken; elk wordt onmiddellijk aan `BufPool` teruggegeven zodra het is geledigd of inactief, `live_block_cnt` keert terug naar 0; het cijfertekstvenster groeit bij gebruik vanuit 4 KB.
- Stromende lees-/schrijfoperaties op recordniveau: een leesaanroep verwerkt één record; schrijfwachtrijen met grote buffers worden automatisch opgesplitst in meerdere records en in een enkele aanroep per batch tot 64 KB verzonden. De gebatchte ciphertext wordt als één poolblok via een enkele `write_all` weggeschreven; resterende plaintext in kleine buffers wordt opgespaard voor de volgende leesaanroep. Is het opslagvenster eveneens vol, dan worden reeds ontcode records binnen rustls eveneens tot de volgende leesaanroep bewaard, in plaats van over te schakelen naar het afwachten van transmissie.
- Schone half-close: `shutdown` op het gebruikersruimte-pad stuurt eerst `close_notify` en sluit daarna de onderliggende schrijfrichting; nadat de tegenpartij is gesloten, geeft lezen 0 terug, bij afkappen wordt `UnexpectedEof` gerapporteerd.
- Offloading naar de kernel: onder de `ktls`-feature rapporteert `AsKtlsFd` van de transportlaag `ktls_supported()` en de onbewerkte descriptor; zodra de handshake is voltooid en er geen resterende data is, worden de sleutels overgedragen aan `install_ktls` van de driver, die kTLS installeert. Als de transportlaag of de kernel dit niet ondersteunt, blijft het naadloos in user space. Deze crate heeft geen directe afhankelijkheid van `hio_linux_sys`.
- Transparente doorvoer en nul-koppeling: `TlsStream` doorgeeft `AsDriverSock`, zodat `hio_fs::send_file` rechtstreeks op de TLS-stroom kan schrijven; deze crate is niet direct gekoppeld aan de idle-batch-luisterfeature; de aanroeper kan bij inactiviteit via `into_parts` / `from_parts` de onderliggende `TcpStream` en `TlsState` terughalen en overdragen aan `hio_tcp::idle::IdleTcpSet` voor beheer.
- ALPN-onderhandeling: `alpn_protocol` geeft het tijdens de handshake geselecteerde applicatieprotocol terug; veelgebruikte en aangepaste protocollen tot 14 bytes worden compact inline opgeslagen in 16 bytes; langere protocollen vallen automatisch terug op een thin-box-opslag; `TlsStream`, `TlsSplit` en `TlsState` blijven na kernel-offloading volledig behouden.
- Fouttrouw: `TlsError::Io` draagt `hio_trait::IoError` rechtstreeks mee; de soort en de oorspronkelijke code van onderliggende fouten gaan niet verloren bij het mappen naar `io::Error`; de conversie vereist geen allocatie.
- Volledig duplex splitsen: `into_split_with` splitst de verbinding op basis van een door de aanroeper opgegeven closure in `TlsReadHalf` en `TlsWriteHalf`; beide derefereren naar `TlsSplit<R, W>`, delen dezelfde TLS-status, met één single-core-mu per richting, zodat lezen en schrijven gelijktijdig kunnen vorderen. `TlsSplit` biedt `is_ktls_offloaded`, `user_tls_size` en `alpn_protocol`.

## Semantiek na kernel-offload

Nadat recordbescherming aan de kernel is overgedragen, verwerkt de gebruikersruimte geen enkele TLS-record meer; hierdoor ontstaan drie verschillen:

- Het Linux kTLS-pad herkent en verwerkt het 2-byte TLS-`close_notify`-alarm; een `EIO` die ontstaat door een normale sluiting van de tegenpartij wordt netjes omgezet in EOF `Ok(0)`, terwijl overige echte `EIO`-fouten behouden blijven. Overige niet-verwerkte control records (zoals TLS 1.3 `NewSessionTicket`) worden nog steeds via `EIO` blootgesteld; een offloaded server die de tegenpartij een gewone `recv`/`read` laat uitvoeren, moet `send_tls13_tickets = 0` instellen.
- De kernel kan geen `close_notify` initiëren; `shutdown` na offload voert alleen een TCP-halfclose uit.
- KeyUpdate en de sessieticketcache worden samen met de user-space state machine vrijgegeven. De kernel ontsleutelt records; `KeyUpdate` en `NewSessionTicket` keren niet terug naar user space, en kTLS biedt geen interface om nieuwe sleutels te installeren; offloaded verbindingen volgen daarom geen `KeyUpdate` en houden de confidentiality limit van de cipher suite niet bij. Langlopende verbindingen moeten vóór bereik van de limiet zelf worden herbouwd, of in user-space TLS worden gehouden.

## Bestandsindeling

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` en `KtlsState`. Per verantwoordelijkheid opgesplitst in `connector.rs` (ingangspunten voor client en server), `state.rs` (state machine en recordvenster), `record/` (recordversleuteling en -ontsleuteling: `mod.rs` voor dispatch, `decrypt.rs` voor ontsleutelen, `encrypt.rs` voor versleutelen), `drive.rs` (transportdriver), `rw.rs` (lees-/schrijftransport), `handshake.rs` (handshake, verversen en sluiten), `split.rs` (`TlsSplit` en de lees- en schrijfhalven), `sni.rs` (incrementele ClientHello SNI-sniffing en een slice-parser), `ktls.rs` (kernel-offloading), `idle.rs` (ingangspunten voor `TlsState` en opsplitsing/herassemblage).
- `src/ktls.rs`: een pure Rust-conversie van traffic keys naar `KtlsKey`; offloading-detectie en socketinstallatie behoren tot het `AsKtlsFd`-transportcontract; deze crate noemt geen platformpakket.
- `src/error.rs`: `TlsError` en de mapping naar `io::Error`; de `Io`-variant bewaart `hio_trait::IoError` ongewijzigd.
- `examples/tls_echo.rs`: een volledige demonstratie van handshake, echo en sluiting; `examples/sni_resolver.rs` demonstreert een handshake waarbij de configuratie wordt geleverd door een SNI-resolutiecallback.

## Gebruik en interfaces

Clients gebruiken `TlsConnector::connect`, servers gebruiken `TlsAcceptor::accept`. Beide accepteren elke stroom die `TlsIo` implementeert en kunnen worden gekloond; de bij constructie meegegeven `Rc<BufPool>` levert het venster per stroom en deelt dezelfde 1 Hz-recycling met de kernbuffers.

In een standaardbuild is `TlsIo` equivalent aan `AsyncReadRentVec + AsyncWriteRentVec`; op Linux met `ktls` ingeschakeld is tevens `AsKtlsFd` vereist. `TlsStream::get_ref` leent de onderliggende transportlaag.

Wanneer het certificaat varieert met SNI, wordt `TlsAcceptor::accept_with_resolver` gebruikt. Het leest de eerste ClientHello in een gepoold blok, wacht op de resolutiecallback met de door de client opgegeven hostnaam en geeft daarna hetzelfde blok aan de handshake, zodat de versleutelde gegevens niet opnieuw worden gelezen. Als de callback `None` retourneert, wordt de verbinding beëindigd met `TlsError::NoCertificate`.

Het volgende voorbeeld komt overeen met `examples/sni_resolver.rs`:

```rust
//! Parseert de serverconfiguratie op basis van de SNI van een gesimuleerde TLS-verbinding.
//!
//! Het certificaat wordt binnen het proces gegenereerd; de resolutiecallback kan de door de client opgegeven hostnaam zien en de server leest een payload
//! de verbinding gesloten. Het volledige proces draait op een deterministische geheugen-backend.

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

/// De servernaam die in het zelfgetekende certificaat is opgenomen.
const SERVER_NAME: &str = "tenant.example.com";

/// De bytes die door de client worden verzonden.
const PAYLOAD: &[u8] = b"ping";

/// Configureert de client en server met hetzelfde zelfgetekende certificaat.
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

`parse_client_hello_sni` stelt dezelfde slice-parser ter beschikking voor hergebruik door de `CRYPTO`-stream van QUIC: de handshake-body van de ClientHello wordt doorgegeven (zonder de eentbytes-type en de driebytes-lengte) en de eerste DNS-naam wordt gelezen.

De cachingstrategie is de verantwoordelijkheid van de aanroeper; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) biedt bovenop deze hook een single-core certificaatcache.

Om kernel-offload in te schakelen, activeer eerst sleutelextractie en enable daarna de `ktls`-feature in de Linux-build:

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

## Status van kernel-offloading

`TlsStream::ktls_state()` geeft aan op welk stadium deze verbinding zich bevindt; `is_ktls_offloaded()` is equivalent aan `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: nog steeds TLS in user space — de build bevat geen `ktls`, de transportlaag kan geen onbewerkte descriptor verkrijgen, de kernel heeft geen `tls`-module, of de user-space state machine heeft nog niet-afgehandelde records;
- `CipherUnsupported`: het onderhandelde ciphersuite heeft geen recordformaat in de kernel; zelfs als de kernel andere suites kan offloaden, blijft de verbinding in user space;
- `Offloaded`: de kernel heeft de recordbescherming overgenomen en de user-space state machine is vrijgegeven;
- `Failed`: de sleuteloverdracht heeft de user-space state machine al overgenomen, maar de installatie is mislukt; vanaf dat moment rapporteert de verbinding een fout als `ConnectionAborted`.

`hio_trait::Cap::ktls` beschrijft wat "tijdens compilatie en detectie beschikbaar is", terwijl `KtlsState` beschrijft "welk stadium deze stream daadwerkelijk heeft bereikt"; beide mogen niet door elkaar worden gebruikt. `USER_TLS_SIZE` is de maximale grootte in bytes van een user-space connection state machine; `user_tls_size` retourneert de huidige bezetting van de stream, die na offloading 0 is.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` en `ktls_key_of_raw` stellen de conversie van de rustls-versie, het ciphersuite en de traffic keys naar de kTLS-representatie ter beschikking; ze worden alleen gebruikt bij het construeren van de installatieparameters aan de driver-kant.

Nadat `alpn_protocols` in de rustls-configuratie is ingesteld, kan na voltooiing van de handshake het onderhandelingsresultaat worden opgevraagd:

```rust
let proto = tls.alpn_protocol();
```

## Lezen en schrijven splitsen

Na voltooiing van de handshake kan `TlsStream` in twee helften worden gesplitst, zodat lezen en schrijven elk hun eigen pad volgen:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` accepteert slechts één `FnOnce(S) -> (R, W)`, waardoor de TLS-laag niet afhankelijk is van een specifiek sockettype; elke closure die de transport kan splitsen is geschikt.

Beide helften delen de TLS-status en de per-core-sloten in beide richtingen: cijfertekst lezen belegt alleen het leesslot, record versturen belegt alleen het schrijfslot, en de andere kant kan doorgaan als één kant op het netwerk wacht. Elke helft biedt `is_ktls_offloaded`, `user_tls_size` en `alpn_protocol`. ALPN na splitsing wordt beantwoord door een een-byte cache; protocollen buiten `h2` en `http/1.1` worden alleen vóór de splitsing door `TlsStream` gerapporteerd.

Het volgende complete, draaibare voorbeeld correspondeert met `examples/tls_echo.rs`:

```rust
//! Echoet een payload via een TLS-lyssener en een TLS-client.
//!
//! Het programma draait op een deterministische geheugen-backend: het certificaat wordt binnen het proces gegenereerd en de handshake aan beide kanten wordt door een single-core executor
//! gepolled en voortgezet, zodat de afgedrukte payloadlengte op elk platform identiek is.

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

/// De servernaam die in het zelfgetekende certificaat is opgenomen.
const SERVER_NAME: &str = "localhost";

/// Het aantal bytes dat de client verzendt en verwacht terug te ontvangen.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Configureert de client en server met hetzelfde zelfgetekende certificaat.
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
    // De server accepteert een verbinding, leest een payload en echoet deze ongewijzigd terug.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // De client sluit als eerste; tot dat moment blijft de ge-echoede data leesbaar.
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

    // De sluitingsmelding van de client beëindigt het lezen aan de serverzijde; de server geeft vóór het sluiten van de transportlaag
    // zijn eigen sluitingsmelding af.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Details van de prestatie-evaluatie

${ ./bench/detail.md }
