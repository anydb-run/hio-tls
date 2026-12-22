# hio_tls

TLS-laget i hio. Det driv direkte [rustls](https://docs.rs/rustls) sin bufferlause statmaskin, kjører over vilkårleg `AsyncReadRentVec + AsyncWriteRentVec`-strøm, utan permanent tildelede 16 KB mottaks- og sendebufar per tilkobling.

Kryptotekst lesst inn i ein bufferpoollk og handsamast deretter på staden av rustls; den dekoderte klarteksten skrivast direkte til kallararen si buffer. Når blokken er brukt opp, handsast han straks tilbake i polet. Inaktive keep-alive-koplingar brukar ingen bufferblokk i det heile, og brukarrom-tilstandsautomaten er om lag 1,2 KB.

Som standard er eigenskapen ikkje slått på. Når `ktls` er slått på på Linux, overleiarse sende- og mottaksnøklane til kjernen så snart hendslaget er fullført: postvernad flyttast til sokkelen, bruksarrom_TLS-minne går ned til 0, og nullkopierings-sendarar som `send_file` kan brukast direkte på den krypterte tilkoblinga. `ktls_compiled()` rapporterer ved kompileringstid om bygget har denne kapasiteten, utan å skanne kjernen.

## Ytingsvurdering

${ ./bench.md }

## Kjerneeigenskapar

- Ubuffert tilstandsautomat: tilkoplinga held berre rustls-tilstanden og nøkkeltabellen, utan vekslande rekkjedobbelbuffer.
- Nullbruk ved inaktivitet: kryptotekstvinda (`rx_buf`) og mellombuds klartekst (`PlainBuf`) er to uavhengige blokkar som hentarast etter behov; når kvar er tom eller inaktiv, handsast han straks tilbake til `BufPool`, og `live_block_cnt` går tilbake til 0. Kryptotekstvinda vekse frå 4 KB etter behov.
- Strøymelese og -skriving på rekordnivå: Kvar lesing handsamar éin rekord. Skriv med stor buffer blir automatisk delte opp i fleire rekordar og samla i éin batch som sendast innanfor eitt enkelt kall, på opptil 64 KB. Den samla krypterte teksten blir skriven som éin puljeblokk med eitt enkelt `write_all`, medan attverande klartekst frå små bufferar blir lagra mellomlagra til neste lesing. Når mellomlagringsvindauget òg blir fullt, blir dekrypterte rekordar som allereie ligg i rustls, òg verande til neste lesing og ventar ikkje på overføring.
- Renske halvstenging: brukarroms-soga i `shutdown` sender fyrst `close_notify` før han stengjer den underliggjande skrive-retninga; etter at motparten har stengd, gjev lesing 0 tilbake, og avsnitt gjev `UnexpectedEof`.
- Kjerneavlasting: Under `ktls`-eigenskapen rapporterer overføringa sin `AsKtlsFd` `ktls_supported()` og raue deskriptorar; når hendslaget er fullført og det ikkje er gjenvende data, overleiarse nøklane til drivaren sin `install_ktls`, som installerer kTLS. Dersom overføring eller kjerne ikkje støttar det, verur ein sømløst i bruksarrom. Denne crate-ene har ingen direkte avhengigheit av `hio_linux_sys`.
- Gjenvending og nullkopling: `TlsStream` videresender `AsDriverSock`, og `hio_fs::send_file` kan skrivast direkte på TLS-strømmen; denne crate-ene koplar ikkje direkte til ei ubrukt samlet lyttefunksjon, kallar kan ved ubrukt tid hente den underliggjande `TcpStream` og `TlsState` via `into_parts` / `from_parts` og overleiere dei til `hio_tcp::idle::IdleTcpSet`.
- ALPN-forhandling: `alpn_protocol` gir tilbake den bruksarsideprotokol som vart valt ved hendslaget; 16 bytes kompakt lagring fester vanlege og eiga protokol opp til 14 bytes inline, lengre protokol fell automatisk tilbake til tynn-bose-lagring, `TlsStream`, `TlsSplit` og `TlsState` er heilt bevarte etter kjerneavlasting.
- Feiltruheit: `TlsError::Io` bærer direkte `hio_trait::IoError`, grundleggjande feilsort og opphavleg kode tapast ikkje ved omforming til `io::Error`, omforma er utan allokering.
- Full duplex-opplegging: `into_split_with` deler tilkoblinga i `TlsReadHalf` og `TlsWriteHalf` basert på den lukka som kaller gir; begge demrefererer til `TlsSplit<R, W>`, deler same TLS-tilstand, éin enkjernetrøkk per retning, lesing og skrive kan framskrida samstundes. `TlsSplit` tilbyr `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`.

## Semantikk etter kjerneoffload

Etter at rekkjebeskyttinga er overleidd til kjernen, handterer brukarrom ikkje lenger noka TLS-rekkje; dette gjev tre skilnader:

- Linux kTLS-sti gjenkjenner og forbrukar 2 bytes TLS `close_notify`-alarm, reinser `EIO` frå motparta sin normale stenging til EOF `Ok(0)` og bevare andre reelle `EIO`; andre ubehandla styringspost (t.d. TLS 1.3 `NewSessionTicket`) er framleis utsatt via `EIO`, avlasta tenar der motparta les med vanleg `recv`/`read` bør setje `send_tls13_tickets = 0`.
- Kjernen kan ikkje aktivt sende `close_notify`; offloada `shutdown` gjer berre TCP-halvstenging.
- KeyUpdate og sesjonsbillett-buff frigjerast med bruksarrom statmaskin. Kjernen avkoder poster, `KeyUpdate`, `NewSessionTicket` kommer ikkje tilbake til bruksarrom, og kTLS har heller ingen grensesnitt for å installere nye nøklar, difor følgjer ikkje avlasta tilkobling med `KeyUpdate` og sporar ikkje kryptografi-suiten sin heimelegheitsgrense; langvarige tilkoblingar må byggjast om før grensa er nådd, eller halde i bruksarrom TLS.

## Filoppbygging

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` og `KtlsState`. Dela etter ansvar: `connector.rs` (klient og tenar inngang), `state.rs` (statmaskin og postvindu), `record/` (postkryptering: `mod.rs` dirigerer, `decrypt.rs` avkoder, `encrypt.rs` krypterer), `drive.rs` (overføringsdriv), `rw.rs` (les og skrive overføring), `handshake.rs` (hendslag, forny og steng), `split.rs` (`TlsSplit` og les/skrive halvdelar), `sni.rs` (inkrementell ClientHello SNI-sniffing og slice-parser), `ktls.rs` (kjerneavlasting), `idle.rs` (`TlsState` og demontering inngang).
- `src/ktls.rs`: Ren Rust-omforming av trafikknøklar til `KtlsKey`; avlastingsdetektering og sokkelinstallasjon tilhøyrer `AsKtlsFd` overføringsavtalen, denne crate-ene nemner ikkje plattformpakkar.
- `src/error.rs`: `TlsError` og omforming til `io::Error`; `Io`-varianten bevare `hio_trait::IoError` uendra.
- `examples/tls_echo.rs`: Fullstendig demonstrasjon av hendslag, echo og stenging; `examples/sni_resolver.rs` demonstrer hendslag der konfigurasjon gjevst frå SNI-parsings-tilbakesending.

## Bruk og grensesnitt

Klient brer `TlsConnector::connect`, tenar brer `TlsAcceptor::accept`. Begge mottar vilkårleg strømmar som implementerer `TlsIo`, begge kan kopieres; den `Rc<BufPool>` som gjevst ved konstruksjon gir vindu for kvar strøm, og deler same 1 Hz gjenvinning som kjernebuffar.

`TlsIo` er i vanleg byggj ekvivalent med `AsyncReadRentVec + AsyncWriteRentVec`; på Linux med `ktls` slått på krev òg `AsKtlsFd`. `TlsStream::get_ref` lener den underliggjande overføring.

Når sertifikatet endrar seg med SNI, brukar ein `TlsAcceptor::accept_with_resolver`. Han les den første ClientHello-en inn i ein poolert blokk, ventar på at resolveringskallet skal kome med vertsnamnet klienten oppgav, og sender deretter den same blokken vidare til handskakinga, slik at kryptert data ikkje blir lese på nytt. Når kallet returnerer `None`, avsluttast tilkoplinga med `TlsError::NoCertificate`.

Følgjande døme svarar til `examples/sni_resolver.rs`:

```rust
//! Tolkar SNI frå ei simulert TLS-tilkopling for å hente serverkonfigurasjonen.
//!
//! Sertifikatet blir generert inne i prosessen, og resolveringskallet kan sjå vertsnamnet klienten oppgav. Serveren les éin lastebilagring før
//! tilkoplinga vert lukka. Heile prosessen køyrer på ein deterministisk minnebackend.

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

/// Namnet på serveren som det sjølvsignerte sertifikatet inneheld.
const SERVER_NAME: &str = "tenant.example.com";

/// Byteane klienten sender.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurasjonar for klient og server basert på det same sjølvsignerte sertifikatet.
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

`parse_client_hello_sni` stiller den same snitt-tolkaren til rådvelde, slik at QUIC sin `CRYPTO`-straum kan gjenbruke han: Han tek imot handskakingsteksten i ClientHello (utan den éin byte lange typen og dei tre byte lange lengdeverdiene) og les ut det første DNS-namnet.

Kallaren har ansvaret for bufringsstrategien. [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) tilbyr ei éinkjernebufring for sertifikat over denne kroken.

For å slå på kjerneoffload, slå fyrst på nøkkeluttrekk, og deretter aktivér `ktls`-eigenskapen i Linux-bygginga:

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

## Status for kjernavlasting

`TlsStream::ktls_state()` viser kva steg tilkoplinga har kome til, og `is_ktls_offloaded()` svarar til `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: Framleis TLS i brukarmodus – bygget har ikkje `ktls`, overføringa får ikkje tilgang til den nakne deskriptoren, kjernen manglar `tls`-modulen, eller maskina i brukarmodus har framleis uavvikla postar;
- `CipherUnsupported`: Det valde chifferset har ingen kjernestandard for postformat, så sjølv om kjernen kan avlaste andre chifferset, vert tilkoplinga verande i brukarmodus;
- `Offloaded`: Kjernen har teke over postvernet, og maskina i brukarmodus er frigjord;
- `Failed`: Nøkkeloverføringa har teke maskina i brukarmodus, men installasjonen mislykkast. Frå då av rapporterer tilkoplinga feil som `ConnectionAborted`.

`hio_trait::Cap::ktls` skildrar kva som er tilgjengeleg ved kompilering og deteksjon, medan `KtlsState` skildrar kva steg straumen faktisk har kome til. Dei to skal ikkje blandast. `USER_TLS_SIZE` er den øvste bytegrensa for ein TLS-maskin i brukarmodus, og `user_tls_size` returnerer kor mykje straumen tek opp no; etter avlasting er verdien 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` og `ktls_key_of_raw` gjer konverteringa av rustls-versjon, chifferset og trafikknøklar til kTLS-representasjon tilgjengeleg. Dei blir berre brukte ved lagring av installasjonsparametrar for drivarsida.

Etter å ha sett `alpn_protocols` i rustls-konfigurasjonen, kan ein hente forhandlingsresultatet ved handslag:

```rust
let proto = tls.alpn_protocol();
```

## Deling av lesing og skrive

Etter fullført handslag kan `TlsStream` delast i to halvdelar, slik at lesing og skrive kan gå kvar for seg:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tek berre éin `FnOnce(S) -> (R, W)`, slik at TLS-laget ikkje er avhengig av spesifikke socket-typer; kva som helst closure som kan dele transporten vil gjere.

Begge halvdelar deler TLS-tilstand og enkelskjermlåsar i begge retningar: lesing av kryptotekst okkuperer berre leselåsen, sending av rekkjer okkuperer berre skrivelåsen, og medan éin ende ventar på nettet kan den andre enda framleis sende. Kvar halvdel gjev `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`. ALPN etter splitt svarast med eitt bytte cache; protkollar utanom `h2` og `http/1.1` rapporterst berre av `TlsStream` før splitt.

Følgjande fullt køyrbart døme svarer til `examples/tls_echo.rs`:

```rust
//! Brukar ein TLS-lyttar og ein TLS-klient til å spele tilbake éin lastebilagring.
//!
//! Programmet køyrer på ein deterministisk minnebackend: sertifikatet blir generert inne i prosessen, og handskakinga på begge sider drivast fram av éinkjerneeksekutorar
//! som pollar, slik at den utskrivne lastebilagringa får same lengd på alle plattformer.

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

/// Namnet på serveren som det sjølvsignerte sertifikatet inneheld.
const SERVER_NAME: &str = "localhost";

/// Talet på byte klienten sender og ventar å få tilbake.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurasjonar for klient og server basert på det same sjølvsignerte sertifikatet.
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
    // Serveren tek imot éin tilkopling, les éin lastebilagring og spelar han tilbake uendra.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klienten lukkar først; før det kan den spelte tilbake dataen framleis lesast.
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

    // Lukkemeldinga frå klienten avsluttar lesinga på serveren, og før overføringa er lukka,
    // sender serveren si eiga lukkemelding.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detaljar for ytelsesmålingar

${ ./bench/detail.md }
