# hio_tls

TLS-laget til hio. Det driver direkte den buffertilstandsløse tilstandsautomaten i [rustls](https://docs.rs/rustls) og kjører over enhver `AsyncReadRentVec + AsyncWriteRentVec`-strøm, slik at det ikke lenger holdes en fast inngangs- og utgangsbuffert på 16 KB per tilkobling.

Kryptert tekst leses inn i en blokk i buffepoolen og behandles på plass av rustls; den avkrypterte klarteksten skrives direkte til kallerens buffer. Når en blokk er brukt opp, tilbakestilles den umiddelbart til poolen. Inaktive keepalive-tilkoblinger okkuperer ingen buffeblokker, og tilstandsautomaten i brukernivå er omtrent 1,2 KB.

Funksjonen er ikke aktivert som standard. Når `ktls` slås på på Linux, overføres inngangs- og utsendingsnøklene til kjernen så snart håndtrykket er fullført: postbeskyttelse flyttes inn i sokkelen, TLS-minnet i brukertilstanden reduseres til 0, og nullkopieringsavsendere som `send_file` kan brukes direkte på den krypterte tilkoblingen. `ktls_compiled()` rapporterer ved kompilering om den aktuelle bygningen har denne funksjonen, uten å undersøke kjernen.

## Ytelsesmålinger

${ ./bench.md }

## Kjerneegenskaper

- Bufferfri tilstandsautomat: Tiloblingen beholder kun rustls-tilstand og nøkkeltabell, uten utvidbar record-dobbeltbuffer.
- Null okkupasjon når inaktiv: Det krypterte vinduet (`rx_buf`) og den midlertidige klarteksten (`PlainBuf`) er to uavhengige blokker som allokeres etter behov; hver av dem tilbakestilles umiddelbart til `BufPool` når den er tom eller inaktiv, og `live_block_cnt` går tilbake til 0. Det krypterte vinduet vokser fra 4 KB etter behov.
- Strømmende lesing og skriving på records-nivå: En lesetakst behandler én record, store bufferskrivninger deles automatisk opp i flere records og sendes samlet inntil 64 KB i ett kall, den samlete krypterte teksten skrives ut som én poolblokk via ett `write_all`-kall, og resterende klartext i små buffer beholdes til neste lesetakst; når beholdingsvinduet også er fullt, dekrypterte records i rustls beholdes på samme måte til neste lesetakst og venter ikke i stedet på overføring.
- Renslig halvstenging: `shutdown` på brukernivå-veien sender først `close_notify` før den stenger den underliggende skriveretningen; når den andre parten stenger, returneres 0 ved lesing, og `UnexpectedEof` rapporteres ved avbrott.
- Avlastning til kjernen: under `ktls`-funksjonen rapporterer den underliggende overføringen via `AsKtlsFd` om `ktls_supported()` og den rå filbeskrivelsen. Når håndtrykket er fullført og det ikke gjenstår data, overføres nøklene til drivprogrammets `install_ktls`, som installerer kTLS. Hvis overføringen eller kjernen ikke støtter dette, forblir løsningen problemfritt i brukertilstanden. Dette crate-et har ingen direkte avhengighet av `hio_linux_sys`.
- Gjennomstrømming og nullkobling: `TlsStream` videresender `AsDriverSock`, og `hio_fs::send_file` kan skrive direkte til TLS-strømmen. Dette crate-et er ikke direkte koblet til funksjonen for inaktiv batchovervåking; kallerne kan ved inaktivitet hente den underliggende `TcpStream`-en og `TlsState`-en med `into_parts` / `from_parts` og overlate dem til `hio_tcp::idle::IdleTcpSet` for administrasjon.
- ALPN-avtale: `alpn_protocol` returnerer applikasjonsprotokollen som ble valgt under håndtrykket. 16 byte kompakt lagring inline for vanlige protokoller og tilpassede protokoller på opptil 14 byte; protokoller som er lengre, går automatisk over til en slank lagringsmodus. `TlsStream`, `TlsSplit` og `TlsState` bevares fullt ut selv etter avlastning til kjernen.
- Nøyaktig feilinformasjon: `TlsError::Io` inneholder direkte `hio_trait::IoError`. Feiltype og opprinnelig kode fra det underliggende laget går ikke tapt når de mappes til `io::Error`, og konverteringen allokerer ikke.
- Full duplex-delning: `into_split_with` deler tilkoblingen i `TlsReadHalf` og `TlsWriteHalf` ved hjelp av en lukke som kalleren oppgir. Begge derefereres til `TlsSplit<R, W>` og deler den samme TLS-tilstanden, med én enkeltkjerneport for hver retning, slik at lesing og skriving kan fremme samtidig. `TlsSplit` tilbyr `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`.

## Semantikk etter kjernesoffload

Når recordbeskyttelse overleveres til kjernen, tolker ikke lenger brukernivå noen TLS-records, noe som gir tre forskjeller:

- Linux kTLS-stien gjenkjenner og behandler den 2 bytes lange TLS `close_notify`-alarmen. `EIO` som oppstår ved normal lukking fra motparten konvergeres ryddig til EOF `Ok(0)`, mens øvrige reelle `EIO`-feil bevares. Andre ubehandlede kontrollposter (f.eks. TLS 1.3 `NewSessionTicket`) eksponeres fortsatt via `EIO`. En avlastet server der motparten leser med vanlige `recv`/`read`, bør sette `send_tls13_tickets = 0`.
- Kjernen kan ikke aktivt sende `close_notify`; `shutdown` etter soffload utfører kun TCP-halvstenging.
- KeyUpdate og hurtigbufferen for sesjonstickets frigjøres sammen med tilstandsautomaten i brukertilstanden. Kjernen dekrypterer postene, og `KeyUpdate` og `NewSessionTicket` returneres ikke til brukertilstanden, mens kTLS heller ikke har noen grensesnitt for å installere nye nøkler. En tilkobling etter avlastning følger derfor ikke `KeyUpdate` og sporer heller ikke den hemmelighetsmessige grensen for krypteringssettet. Langvarige tilkoblinger må gjenoppbygges før grensen nås, eller forbli i TLS i brukertilstanden.

## Filstruktur

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` og `KtlsState`. Delt etter ansvar i `connector.rs` (inngangspunkter for klient og server), `state.rs` (tilstandsautomat og postvinduer), `record/` (postkryptering og -dekryptering: `mod.rs` fordeler, `decrypt.rs` dekrypterer, `encrypt.rs` krypterer), `drive.rs` (overføringsdrift), `rw.rs` (les- og skrivoverføring), `handshake.rs` (håndtrykk, oppdatering og lukking), `split.rs` (`TlsSplit` og les- og skrivehalvdelene), `sni.rs` (inkrementell ClientHello SNI-sondering og skiveanalysator), `ktls.rs` (avlastning til kjernen) og `idle.rs` (`TlsState` og inngangspunkter for opp- og nedpakking).
- `src/ktls.rs`: Ren Rust-konvertering fra trafikknykler til `KtlsKey`; avlastningskontroll og installasjon i sokkelen tilhører overføringskontrakten `AsKtlsFd`, og dette crate-et navngir ikke plattformpakker.
- `src/error.rs`: `TlsError` og kartleggingen til `io::Error`; varianten `Io` bevarer `hio_trait::IoError` uendret.
- `examples/tls_echo.rs`: En fullstendig demonstrasjon av håndtrykk, ekko og lukking. `examples/sni_resolver.rs` demonstrerer håndtrykk der konfigurasjonen leveres via et SNI-resolusjonsreturkall.

## Bruk og grensesnitt

Klienter bruker `TlsConnector::connect`, mens servere bruker `TlsAcceptor::accept`. Begre tar imot enhver strøm som implementerer `TlsIo`, og begge kan klones. `Rc<BufPool>` som overføres ved konstruksjon, stiller til rådighet vinduer for hver strøm og deler den samme puljen med 1 Hz-gjenvinning med kjernebufferen.

`TlsIo` er i en vanlig bygning ekvivalent med `AsyncReadRentVec + AsyncWriteRentVec`; på Linux med `ktls` aktivert kreves dessuten `AsKtlsFd`. `TlsStream::get_ref` låner den underliggende overføringen.

Bruk `TlsAcceptor::accept_with_resolver` når sertifikatet endres med SNI. Den leser den første ClientHello-en inn i en puljet blokk, venter på resolusjonsreturkallet med vertsnavnet klienten oppga, og gir deretter samme blokk til håndteringen slik at kryptert tekst ikke leses på nytt. Når returkallet returnerer `None`, avsluttes forbindelsen med `TlsError::NoCertificate`.

Følgende eksempel samsvarer med `examples/sni_resolver.rs`:

```rust
//! Løs opp serverkonfigurasjonen fra SNI i en simulert TLS-forbindelse.
//!
//! Sertifikatet genereres inne i prosessen, resolusjonsreturkallet ser vertsnavnet klienten oppga, og serveren leser en nyttelast før
//! den lukker forbindelsen. Hele prosessen kjøres på en deterministisk minnebackend.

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

/// Servernavnet som det selvsignerte sertifikatet inneholder.
const SERVER_NAME: &str = "tenant.example.com";

/// Byteene som klienten sender.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurasjoner for klient og server som bruker det samme selvsignerte sertifikatet.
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

`parse_client_hello_sni` eksponerer den samme skiveparseren, slik at QUICs `CRYPTO`-strøm kan gjenbruke den: Den tar imot håndteringsdelen av ClientHello (uten ett byte med type og tre byte med lengde) og leser det første DNS-navnet.

Anropende kode har ansvaret for hurtiglagringsstrategien. [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) tilbyr hurtiglagring av sertifikater for én kjerne over denne kroken.

For å aktivere kjernesoffload, slå først på nøkkeltrekking, deretter aktivere `ktls`-egenskapen i Linux-bygget:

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

## Tilstand for avlastning i kjernen

`TlsStream::ktls_state()` viser hvilket trinn forbindelsen har nådd. `is_ktls_offloaded()` er likverdig med `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: Det brukes fortsatt TLS i brukertilstand – bygget mangler `ktls`, overføringen får ikke den rå filbeskrivelsen, kjernen mangler `tls`-modulen, eller brukertilstandsmaskinen har fortsatt uavhentede poster;
- `CipherUnsupported`: Det valgte chiffersetet har ingen kjernebasert postformat. Selv om kjernen kan avlaste andre chiffersett, forblir forbindelsen i brukertilstand;
- `Offloaded`: Kjernen har overtatt beskyttelsen av poster, og brukertilstandsmaskinen er frigitt;
- `Failed`: Nøkkeloverleveringen har allerede tatt over brukertilstandsmaskinen, men installasjonen mislyktes. Fra da av rapporteres forbindelsen som en `ConnectionAborted`-feil.

`hio_trait::Cap::ktls` beskriver hva som er tilgjengelig ved kompilering og deteksjon, mens `KtlsState` beskriver hvilket trinn denne strømmen faktisk har nådd. De to må ikke blandes. `USER_TLS_SIZE` er den øvre grensen for antall byte en TLS-brukertilstandsmaskine bruker, og `user_tls_size` returnerer den aktuelle bruken for strømmen; etter avlastning er den 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` og `ktls_key_of_raw` eksponerer konverteringene mellom rustls-versjon, chifferset og trafikknykler og deres kTLS-representasjoner. De brukes bare når installasjonsparametrene på drivsiden settes opp.

Etter å ha satt `alpn_protocols` i rustls-konfigurasjonen, kan forhandlingsresultatet hentes ut når håndtrykket er fullført:

```rust
let proto = tls.alpn_protocol();
```

## Split lete/skriving

Etter håndtrykket kan `TlsStream` splittes i to halver, slik at lesing og skriving kan fremme hver for seg:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tar kun én `FnOnce(S) -> (R, W)`, derfor er TLS-laget uavhengig av konkrete sokkeltyper, og enhver kalback som kan splitte transporten kan brukes.

Begge halver deler TLS-tilstand og single-core-gates i begge retninger: kryptert lesing bruker kun lete-gaten, record-sending bruker kun skriv-gaten, og når én side venter på nettverk kan den andre fortsatt sende. Hver halv tilbyr `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`. ALPN etter splitting besvares av ett byte-mellomlager; protokoller utenfor `h2` og `http/1.1` rapporteres kun av `TlsStream` før splitting.

Følgende fullt eksekverbart eksempel tilsvarer `examples/tls_echo.rs`:

```rust
//! Speil tilbake en nyttelast via en TLS-lytter og en TLS-klient.
//!
//! Programmet kjøres på en deterministisk minnebackend: Sertifikatet genereres inne i prosessen, og håndteringen på begge sider drives frem av
//! en enkeltkjernet polling, slik at den utskrevne nyttelastlengden er identisk på alle plattformer.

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

/// Servernavnet som det selvsignerte sertifikatet inneholder.
const SERVER_NAME: &str = "localhost";

/// Antall byte klienten sender og forventer å få speilet tilbake.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurasjoner for klient og server som bruker det samme selvsignerte sertifikatet.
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
    // Serveren tar imot én forbindelse, leser en nyttelast og speiler den tilbake uendret.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klienten lukker først; før dette kan den speilede dataen fortsatt leses.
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

    // Klientens lukkemelding avslutter lesingen på serveren. Før overføringen lukkes, sender
    // serveren sin egen lukkemelding.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detaljer om ytelsesmålinger

${ ./bench/detail.md }
