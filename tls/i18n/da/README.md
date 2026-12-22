# hio_tls

TLS-laget i hio. Det driver direkte den bufferlose tilstandsmaskine i [rustls](https://docs.rs/rustls) og kører over vilkårlige `AsyncReadRentVec + AsyncWriteRentVec`-strømme, så der ikke længere holdes 16 KB permanente sende- og modtagebuffere pr. forbindelse.

Kryptoteksten læses ind i en bufferpuljeblok og overdrages derefter på stedet til rustls; den afkodede klartekst skrives direkte i kalders buffer; blokken afleveres straks til puljen, når den er forbrugt. Inaktive keep-alive-forbindelser besætter ingen bufferblokke; statmaskinen i brugertilstand er ca. 1,2 KB.

Funktioner er som standard deaktiveret. Når `ktls` slås til på Linux, overdrages sende- og modtagenøglerne til kernen straks ved afsluttet håndtryk: optegnelsesbeskyttelsen flyttes ind i soklen, TLS-minnet i brugertilstand reduceres til 0, og nul-kopi-sendere som `send_file` kan anvendes direkte på den krypterede forbindelse. `ktls_compiled()` rapporterer ved kompilering, om den aktuelle build understøtter denne evne, uden at sondere kernen.

## Ydeevn evaluering

${ ./bench.md }

## Kerneegenskaber

- Ubufferede statmaskine: Forbindelsen opbevarer kun rustls' tilstand og nøgletal, uden en udvidelig dobbeltbuffer for optegnelser.
- Null besættelse i inaktiv tilstand: Kryptotekstvinduet (`rx_buf`) og midlertidig klartekst (`PlainBuf`) er to uafhængige, efter behov reserverede blokke, som hver især afleveres til `BufPool` straks ved udledning eller inaktivitet; `live_block_cnt` går tilbage til 0; kryptotekstvinduet vokser efter behov fra 4 KB.
- Strømlæsning/skrivning på record-niveau: En enkelt læsning behandler én record. Store skrivebuffere deles automatisk op i flere records og samles i én appel, der sender op til 64 KB. Den batchede kryptotext skrives ud som én enkelt poolblok via én `write_all`-appel. Tilbageværende klartext fra små buffere gemmes til næste læsning; hvis også stagevinduet er fuldt, holdes allerede afkodede records i rustls til næste læsning i stedet for at vente på overførsel.
- Rens halvslutning: `shutdown` på brugertilstandsstien sender først `close_notify` og lukker derefter den underliggende skriveretning; efter den anden side slutter, returnerer læsning 0, mens afbrydelse giver `UnexpectedEof`.
- Aflæsning til kernen: Under `ktls`-funktionen rapporterer den overførende `AsKtlsFd` både `ktls_supported()` og den rå filbeskrivelse; når håndtrykket er fuldført og der ikke er resterende data, overdrages nøglerne til drivprogrammets `install_ktls`, som installerer kTLS. Hvis hverken overførsel eller kerne understøtter det, forbliver forbindelsen problemfrit i brugertilstand. Dette crate har ingen direkte afhængighed af `hio_linux_sys`.
- Viderestilling og nul kobling: `TlsStream` viderestiller `AsDriverSock`, og `hio_fs::send_file` kan skrive direkte på TLS-strømmen. Dette crate er ikke direkte koblet til funktionen for batch-lytning i tomgang; den kaldende kode kan i tomgangsperioder hente den underliggende `TcpStream` og `TlsState` via `into_parts` / `from_parts` og overdrage dem til `hio_tcp::idle::IdleTcpSet` til håndtering.
- ALPN-forhandling: `alpn_protocol` returnerer den applikationsprotokol, der er valgt under håndtrykket. Den kompakte 16-bytes lagerplads inliner almindelige protokoller samt brugerdefinerede protokoller på op til 14 byte; overflødig lange protokoller trækkes automatisk tilbage til slank lagerplads. `TlsStream`, `TlsSplit` og `TlsState` bevares fuldt ud også efter aflæsning til kernen.
- Fejlpræcision: `TlsError::Io` bærer direkte `hio_trait::IoError`. Fejltypen og den oprindelige fejlkode på lavt niveau tabes ikke, når de kortlægges til `io::Error`, og konverteringen er allokationsløs.
- Full-duplex-opdeling: `into_split_with` opdeler forbindelsen i `TlsReadHalf` og `TlsWriteHalf` ved hjælp af en lukning, som den kaldende kode angiver. Begge dele dereferencer til `TlsSplit<R, W>`, som deler den samme TLS-tilstand. Hver retning har sin enkeltkerne-lås, så læsning og skrivning kan fremrykke samtidigt. `TlsSplit` udbyder `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`.

## Semantik efter kernel-offload

Når optegnelsesskytten er overdraget til kernellet, fortolker brugertilstanden længere ingen TLS-optegnelser, hvilket giver tre forskelle:

- Stien for Linux kTLS genkender og forbruger 2-bytes TLS `close_notify`-alarmen; den konvergerer pænt den `EIO`, der opstår ved modpartens normale lukning, til EOF `Ok(0)`, mens øvrige reelle `EIO` bevares. Øvrige ubehandlede kontroloptegnelser (fx TLS 1.3 `NewSessionTicket`) udsættes stadig via `EIO`. En server med aflæsning til kernen, hvis modparten læser med almindelig `recv`/`read`, bør indstille `send_tls13_tickets = 0`.
- Kernellet kan ikke aktivt udsende `close_notify`; `shutdown` efter offload udfører kun TCP-halvslutning.
- KeyUpdate og cachelagrede sessionsbilletter frigives sammen med tilstandsmaskinen i brugertilstand. Kernen dekrypterer optegnelser, så `KeyUpdate` og `NewSessionTicket` ikke vender tilbage til brugertilstand, og kTLS har desuden ingen grænseflade til installation af nye nøgler. Aflæste forbindelser følger derfor hverken `KeyUpdate` eller sporers krypteringspakkegens hemmeligholdsgrænse; langvarige forbindelser skal selv genoprettes, før grænsen nås, eller forblive i TLS i brugertilstand.

## Filstruktur

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` og `KtlsState`. Opdelt efter ansvar i `connector.rs` (indgangspunkter for klient og server), `state.rs` (tilstandsmaskine og optegnelsesvindue), `record/` (optegnelseskryptering og -dekryptering: `mod.rs` fordeler, `decrypt.rs` dekrypterer, `encrypt.rs` krypterer), `drive.rs` (overførselsdrivning), `rw.rs` (læse-/skriveoverførsel), `handshake.rs` (håndtryk, opdatering og lukning), `split.rs` (`TlsSplit` og læse/skrive-halvdelen), `sni.rs` (inkrementel ClientHello SNI-sniffing og skærende parser), `ktls.rs` (aflæsning til kernen), `idle.rs` (`TlsState` og adgangs- og frakoblingsindgange).
- `src/ktls.rs`: Ren Rust-konvertering af trafiknøgler til `KtlsKey`. Aflæsningssonding og sokleinstallation tilhører `AsKtlsFd`-overførselskontrakten; dette crate navngiver ikke platformspakker.
- `src/error.rs`: `TlsError` og kortlægningen til `io::Error`; varianten `Io` bevarer `hio_trait::IoError` uforandret.
- `examples/tls_echo.rs`: Komplet demonstration af håndtryk, ekko og lukning. `examples/sni_resolver.rs` demonstrerer håndtryk, hvor konfigurationen leveres via en SNI-resolvent-callback.

## Anvendelse og grænseflader

Klienter bruger `TlsConnector::connect`, servere bruger `TlsAcceptor::accept`. Begge tager imod vilkårlige strømme, der implementerer `TlsIo`, og begge kan klones. Den `Rc<BufPool>`, der overgives ved konstruktion, stiller et vindue til rådighed pr. strøm og deler den samme 1 Hz-tilbagetrækning med kernebuffrene.

`TlsIo` svarer i almindelige builds til `AsyncReadRentVec + AsyncWriteRentVec`; på Linux med `ktls` aktiveret kræves desuden `AsKtlsFd`. `TlsStream::get_ref` låner den underliggende overførsel.

Når certifikatet ændres med SNI, bruges `TlsAcceptor::accept_with_resolver`. Den læser den første ClientHello ind i en puljet blok, venter på resolveringscallbacken med det værtsnavn, klienten angav, og overlader derefter den samme blok til håndtrykket, så der ikke læses krypteret data igen. Når callbacken returnerer `None`, afsluttes forbindelsen med `TlsError::NoCertificate`.

Følgende eksempel svarer til `examples/sni_resolver.rs`:

```rust
//! Resolver serverkonfigurationen ud fra SNI i en simuleret TLS-forbindelse.
//!
//! Certifikatet genereres inde i processen, og resolveringscallbacken kan se det værtsnavn, klienten angav. Serveren læser én belastning
//! og lukker derefter forbindelsen. Hele processen køres på en deterministisk backend med fast lager.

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

/// Det servernavn, som det selvsignerede certifikat bærer.
const SERVER_NAME: &str = "tenant.example.com";

/// De bytes, klienten sender.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurationer til klienten og serveren, som bruger det samme selvsignerede certifikat.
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

`parse_client_hello_sni` eksponerer den samme slicer-parser, så QUICs `CRYPTO`-strøm kan genbruge den: Den modtager håndtryksbrødteksten fra en ClientHello (uden den ene byte med typen og de tre bytes med længden) og læser det første DNS-navn.

Kalderen har ansvaret for cachestrategien. [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) tilbyder en encore-certifikatcache oven på dette hook.

For at aktivere kernel-offload skal nøgleudtræk først slås til, og derefter skal `ktls`-funktionsmuligheden aktiveres i Linux-bygget:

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

## Status for kernelaflastning

`TlsStream::ktls_state()` viser, hvilket trin forbindelsen er nået til, og `is_ktls_offloaded()` svarer til `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: Der bruges fortsat TLS i brugerland – byggeriet indeholder ikke `ktls`, transporten kan ikke få en rå filbeskriver, kernen mangler `tls`-modulet, eller brugerlandets tilstandsmaskine har stadig ubearbejdede poster;
- `CipherUnsupported`: Det valgte chiffersæt har ingen rekordformatdefinition i kernen. Selv hvis kernen kan aflaste andre chiffersæt, forbliver forbindelsen i brugerland;
- `Offloaded`: Kernen overtager beskyttelsen af posterne, og brugerlandets tilstandsmaskine er frigivet;
- `Failed`: Nøgleoverførslen har allerede taget brugerlandets tilstandsmaskine, men installationen mislykkedes. Herefter rapporteres forbindelsen som `ConnectionAborted`.

`hio_trait::Cap::ktls` beskriver, hvad der er tilgængeligt under kompilering og detektion, mens `KtlsState` beskriver, hvilket trin denne strøm faktisk er nået til. De to må ikke forveksles. `USER_TLS_SIZE` er den maksimale størrelse i bytes for en TLS-tilstandsmaskine i brugerland, og `user_tls_size` returnerer den aktuelle brugte størrelse for strømmen; efter aflastning er den 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` og `ktls_key_of_raw` eksponerer konverteringer mellem rustls-versioner, chiffersæt og trafiknøgler og deres kTLS-repræsentationer. De bruges kun ved opbygning af installationsparametre på drivsiden.

Efter at have indstillet `alpn_protocols` i rustls-konfigurationen kan forhandlingsresultatet slås op, når håndtrykket er afsluttet:

```rust
let proto = tls.alpn_protocol();
```

## Opdele læsning og skrivning

Efter håndtrykket er fuldført kan `TlsStream` opdeles i to halvdele, så læsning og skrivning kan fremskridt hver for sig:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` modtager kun én `FnOnce(S) -> (R, W)`, så TLS-laget ikke afhænger af en specifik sockettype – enhver lukket funktion, der kan opdele transporten, kan bruges.

Halvdelene deler TLS-tilstanden og de to retningers enkelt-spærre: læsning af kryptotekst besætter kun læse-spærren, afsendelse af optegnelser besætter kun skrive-spærren, så den ene ende stadig kan sende, mens den anden venter på netværket. Hver halvdel tilbyder `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`. ALPN efter opdeling besvares af en byte-cache; protokoller ud over `h2` og `http/1.1` rapporteres kun af `TlsStream` før opdeling.

Følgende fulde kørbare eksempel svarer til `examples/tls_echo.rs`:

```rust
//! Echo en belastning gennem en TLS-lytter og en TLS-klient.
//!
//! Programmet køres på en deterministisk backend med fast lager: Certifikatet genereres inde i processen, og håndtrykket på begge sider
//! fremrykkes ved polling med en encore-executor, så den udskrevne belastningsstørrelse er identisk på alle platforme.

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

/// Det servernavn, som det selvsignerede certifikat bærer.
const SERVER_NAME: &str = "localhost";

/// Antallet af bytes, klienten sender og forventer at få tilbage.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurationer til klienten og serveren, som bruger det samme selvsignerede certifikat.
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
    // Serveren accepterer en forbindelse, læser én belastning og sender den ubehandlet tilbage.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klienten lukker først; indtil da kan de echoede data stadig læses.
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

    // Klientens lukningsmeddelelse afslutter serverens læsning, og før overførslen lukkes,
    // sender serveren sin egen lukningsmeddelelse.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detaljer om ydeevneevaluering

${ ./bench/detail.md }
