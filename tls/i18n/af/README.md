# hio_tls

hio se TLS-laag. Dit dryf direk [rustls](https://docs.rs/rustls) se buffervrye toestandsmasjien en loop oor enige `AsyncReadRentVec + AsyncWriteRentVec`-stroom, sonder om vir elke verbinding 'n permanente ontvangs- en uitsendbuffer van 16 KB te handhaaf.

Versleutelde data word in 'n bufferpoelblok gelees en dan op die plek aan rustls oorgedra vir verwerking; die gedekodeerde heldertekst word direk in die aanroeper se buffer geskryf; sodra 'n blok uitgeput is, word dit onmiddellik aan die poel teruggegee. Vrye hou-lewendige verbindings beslaan geen bufferblokke nie; die gebruikersruimte-toestansmasjien is ongeveer 1.2 KB.

Die funksie is verstek af. Wanneer `ktls` op Linux ingeskakel word, word die ontvangs- en uitsendkeye, sodra die handskaking voltooi is, aan die kernel oorgedra: rekordbeskerming word na die sokkel verskuif, die TLS-geheue in gebruikersruimte word tot 0 verminder, en nul-kopie-uitsenders soos `send_file` kan direk op die reeds versifreerde verbinding werk. `ktls_compiled()` meld op kompilieringstyd of die huidige bou hierdie vermoë het; dit toets nie die kernel nie.

## Prestasie-evaluering

${ ./bench.md }

## Kernkenmerke

- Ongebufferde toestansmasjien: 'n verbinding behou slegs rustls se toestand en sleuteltabel, sonder 'n uitbreibare rekord-dubbelbuffer.
- Vrye nul-gebruik: Die versleutelde-inhoud-venster (`rx_buf`) en die voorlopige heldertekst (`PlainBuf`) is twee onafhanklike blokke wat op aanvraag geallokeer word; sodra hulle geëdigeer of vry is, word hulle onmiddellik aan `BufPool` teruggegee, en `live_block_cnt` keer terug na 0; die versleutelde-inhoud-venster groei vanaf 4 KB op aanvraag.
- Stroomlees- en -skryf op rekordvlak: Een rekord word met elke leesoperasie verwerk; groot skryfbuffer word outomaties in verskeie rekords verdeel en binne een oproep saamgestuur, tot ’n maksimum van 64 KB. Die saamgevoegde kriptoteks word as een poelblok met een `write_all`-aanroep geskryf, terwyl enige oorblywende klarteks uit ’n klein buffer tot die volgende leesoperasie bewaar word. Wanneer die tydelike stoorvenster ook vol raak, word reeds ontsleutelde rekords binne rustls steeds vir die volgende leesoperasie bewaar en wag nie vir oordrag nie.
- Skone halfsluiting: Die gebruikersruimte-pad se `shutdown` stuur eers `close_notify` voordat dit die onderliggende skryf-gerigting sluit; na die teenoormatige se sluiting lewer lees 0 terug, en afkapping lewer `UnexpectedEof`.
- Kernel-ontlasting: Met die `ktls`-funksie rapporteer die oordrag se `AsKtlsFd` `ktls_supported()` en die onversierde beskrywer. Wanneer die handskaking voltooi is en daar geen oorblywende data is nie, word die keye aan die drywer se `install_ktls` oorgedra, waarna die drywer kTLS installeer. Indien die oordrag of kernel dit nie ondersteun nie, bly die verbinding naatloos in gebruikersruimte. Hierdie crate maak nie direk staat op `hio_linux_sys` nie.
- Deurvoer en geen koppeling nie: `TlsStream` stuur `AsDriverSock` deur, en `hio_fs::send_file` kan direk na die TLS-stroom skryf. Hierdie crate is nie direk aan die leë-bulk-luisterfunksie gekoppel nie; oproepers kan tydens leegte deur `into_parts` / `from_parts` die onderliggende `TcpStream` en `TlsState` terugkry en dit aan `hio_tcp::idle::IdleTcpSet` oorhandig vir bestuur.
- ALPN-onderhandeling: `alpn_protocol` gee die tydens die handskaking gekose toepassingsprotokol terug. Gewone protokolle en aangepaste protokolle van hoogstens 14 tekens word binne die 16-greep-kompakte stoor ingesluit; buitensporig lang protokolle val outomaties terug na 'n maer-boks-stoor. `TlsStream`, `TlsSplit` en `TlsState` bly na kernel-ontlasting volledig behoue.
- Foutgetrouheid: `TlsError::Io` dra `hio_trait::IoError` direk. Die soorte onderliggende foute en hul oorspronklike kodes gaan nie verlore wanneer hulle na `io::Error` gemap word nie, en die omskakeling veroorsaak geen geheugetoewysing nie.
- Volledig-dupleks-splitsing: `into_split_with` verdeel die verbinding volgens 'n kragplek wat deur die oproeper verskaf word, in `TlsReadHalf` en `TlsWriteHalf`. Albei word deur dereferensie na `TlsSplit<R, W>` omgeskakel en deel dieselfde TLS-toestand; elke rigting het sy eie enkelspoorpoort, sodat lees en skryf gelyk vorder. `TlsSplit` bied `is_ktls_offloaded`, `user_tls_size` en `alpn_protocol`.

## Semantika na kernafskakeling

Nadat rekordbeveiliging aan die kern oorgegee is, ontleed die gebruikersruimte geen TLS-rekorde meer, wat tot drie verskille lei:

- Die Linux kTLS-pad herken en verbruik die 2-greep TLS `close_notify`-waarskuwing. Dit vertaal `EIO` wat deur die ander kant se normale sluiting veroorsaak word, netjies na EOF `Ok(0)`, terwyl ander werklike `EIO`-foute behoue bly. Onverwerkte beheerrekords (soos TLS 1.3 se `NewSessionTicket`) word steeds deur `EIO` blootgestel. Indien die ander kant op 'n ontlaste bediener met gewone `recv`/`read` lees, moet `send_tls13_tickets = 0` gestel word.
- Die kern kan `close_notify` nie aktief uitstuur nie; die afskakelde `shutdown` doen slegs 'n TCP-halfsluiting.
- KeyUpdate en sessietiketgeheue word saam met die gebruikersruimte-toestandsmasjien vrygestel. Die kernel ontsif rekords; `KeyUpdate` en `NewSessionTicket` keer nie na gebruikersruimte terug nie, en kTLS beskik ook nie oor 'n koppelvlak om nuwe keye te installeer nie. Gevolglik volg ontlaste verbindings nie `KeyUpdate` nie en hou hulle ook nie die vertroulikheidslimiet van die kripsieset by nie. Langdurige verbindings moet voor die limiet bereik word self herbou word, of in gebruikersruimte-TLS behoue bly.

## Lêerindeling

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` en `KtlsState`. Verdeel volgens verantwoordelikheid in `connector.rs` (kliënt- en bedienersingangspunte), `state.rs` (toestandsmasjien en rekordvenster), `record/` (rekordversleuteling en -ontsleuteling: `mod.rs` stuur op, `decrypt.rs` ontsleutel, `encrypt.rs` versleutel), `drive.rs` (oordragnaandrywing), `rw.rs` (lees- en skryfoordrag), `handshake.rs` (handskaking, verversing en sluiting), `split.rs` (`TlsSplit` en lees-/skryfhalwes), `sni.rs` (inkrementele ClientHello SNI-afkyk en skyfparser), `ktls.rs` (kernel-ontlasting) en `idle.rs` (`TlsState` en aan-/afkoppelingsingangspunte).
- `src/ktls.rs`: Suiwere Rust-omskakeling van verkeerkeye na `KtlsKey`. Ontlastingsopsporing en sokkelinstallering behoort tot die `AsKtlsFd`-oordragkontrak; hierdie crate benoem nie die platformpakket nie.
- `src/error.rs`: `TlsError` en die mapping na `io::Error`; die `Io`-variant behou `hio_trait::IoError` onveranderd.
- `examples/tls_echo.rs`: 'n Volledige demonstrasie van handskaking, terugspieëling en sluiting; `examples/sni_resolver.rs` demonstreer handskaking met konfigurasie wat deur 'n SNI-oplos-terugroep verskaf word.

## Gebruik en koppelvlakke

Kliënte gebruik `TlsConnector::connect`, terwyl bedieners `TlsAcceptor::accept` gebruik. Albei aanvaar enige stroom wat `TlsIo` implementeer en kan gekloneer word. Die `Rc<BufPool>` wat tydens konstruksie oorgedra word, verskaf 'n venster vir elke stroom en deel dieselfde 1 Hz-terugwinningstelsel met die kernbuffer.

In 'n gewone bou is `TlsIo` ekwivalent aan `AsyncReadRentVec + AsyncWriteRentVec`; wanneer dit op Linux is en `ktls` ingeskakel is, vereis dit ook `AsKtlsFd`. `TlsStream::get_ref` leen die onderliggende oordrag.

Wanneer die sertifikaat saam met SNI verander, gebruik `TlsAcceptor::accept_with_resolver`. Dit lees die eerste ClientHello in 'n gepoolde blok, wag met die hostnaam wat die kliënt opgee vir die resolusie-oproepterugkeer, en gee dan dieselfde blok aan die handdruk, sodat die kriptoteks nie herlees word nie. Wanneer die oproepterugkeer `None` teruggee, word die verbinding met `TlsError::NoCertificate` beëindig.

Die volgende voorbeeld stem ooreen met `examples/sni_resolver.rs`:

```rust
//! Ontraai die bedienerkonfigurasie uit die SNI van 'n gesimuleerde TLS-verbinding.
//!
//! Die sertifikaat word binne die proses gegenereer; die resolusie-oproepterugkeer kan die hostnaam sien wat die kliënt opgee, en die bediener lees 'n lading
//! en sluit dan die verbinding. Die hele proses word op 'n deterministiese geheue-agtergrond uitgevoer.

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

/// Die bedienernaam wat deur die selfgetekende sertifikaat gedra word.
const SERVER_NAME: &str = "tenant.example.com";

/// Die grepe wat die kliënt stuur.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurasies vir die kliënt en bediener wat dieselfde selfgetekende sertifikaat gebruik.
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

`parse_client_hello_sni` stel dieselfde skyf-ontsluiter beskikbaar, sodat QUIC se `CRYPTO`-stroom dit kan hergebruik: dit ontvang die handdrukliggaam van die ClientHello (sonder die een-greep-tipe en drie-greep-lengte) en lees die eerste DNS-naam.

Die kasbeleid is die verantwoordelikheid van die aanroeper; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) bied 'n enkelsker-sertifikaatkas bo hierdie haakpunt.

Om kernafskakeling te aktiveer, skakel eers sleuteluittrekking aan, en aktiveer dan die `ktls`-kenmerk in die Linux-bou:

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

## Kernontlaaistatus

`TlsStream::ktls_state()` gee aan tot watter stap dié verbinding gevorder het; `is_ktls_offloaded()` is ekwivalent aan `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: steeds gebruikersruimte-TLS—die opbou het geen `ktls` nie, die oordrag kan geen naakte beskrywer verkry nie, die kern het geen `tls`-module nie, of die gebruikersruimte-staatmasjien het nog ontruimde rekorddata;
- `CipherUnsupported`: die onderhandelde kriptoset het geen
- `Offloaded`: Die kern neem die opnamebeskerming oor; die gebruikersruimtestaatmasjien is reeds vrygestel;
- `Failed`: Die sleuteloorhandiging het reeds die gebruikersruimtestaatmasjien oorgeneem, maar die installasie het misluk; die verbinding rapporteer voortaan `ConnectionAborted` as fout.

`hio_trait::Cap::ktls` beskryf "beskikbaarheid tydens kompilering en opsporing", terwyl `KtlsState` beskryf "hoe ver hierdie stroom werklik gevorder het"; moenie die twee deurmekaar gebruik nie. `USER_TLS_SIZE` is die maksimum aantal bytes vir 'n gebruikersruimsteverbindingsstaatmasjien, en `user_tls_size` gee die huidige gebruik van dié stroom terug; na ontlading is dit 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` en `ktls_key_of_raw` blootstel die omskakeling van die rustls-weergawe, kriptografiese pakket en verkeer-sleutels na die kTLS-representasie; hulle word slegs gebruik by die konstruksie van drywersydelige installasieparameters.

Na die instelling van `alpn_protocols` in die rustls-konfigurasie, kan die onderhandelingsresultaat ná die handdruk nagekop word:

```rust
let proto = tls.alpn_protocol();
```

## Lees/skryf-opsplitsing

Ná die voltooiing van die handdruk kan `TlsStream` in twee helftes gesplits word, sodat lees en skryf elk op hulle eie kan vorder:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` aanvaar slegs een `FnOnce(S) -> (R, W)`, dus hang die TLS-laag nie van 'n spesifieke sokkiet-tipe af; enige sluiting wat die oordrag kan splits, kan gebruik word.

Die twee helftes deel die TLS-toestand en die enkel-kernpoorte in beide rigtings: versleutelde-inhoud-lees gebruik slegs die leespoort, rekord-uitsending gebruik slegs die skryfpoort; terwyl een kant op die netwerk wag, kan die ander kant nog steeds stuur. Elke helfte verskaf `is_ktls_offloaded`, `user_tls_size` en `alpn_protocol`. Die opgesplitste ALPN word deur 'n een-byte kas geantwoord; protokole anders as `h2` en `http/1.1` word slegs voor opsplitsing deur `TlsStream` gerapporteer.

Die onderstaande volledige uitvoerbare voorbeeld stem ooreen met `examples/tls_echo.rs`:

```rust
//! Spiegel 'n lading terug deur middel van 'n TLS-luisteraar en 'n TLS-kliënt.
//!
//! Die program loop op 'n deterministiese geheue-agterkant: die sertifikaat word binne die proses gegenereer, en die handskaking aan beide kante word deur 'n enkelkern-uitvoerder
//! gepold; die afgedrukte ladinglengte is dus op alle platforms identies.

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

/// Die bedienernaam wat deur die selfgetekende sertifikaat saamgedra word.
const SERVER_NAME: &str = "localhost";

/// Die aantal bytes wat die kliënt stuur en terug verwag.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurasie vir die kliënt en bediener om dieselfde selfgetekende sertifikaat te konstrueer.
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
    // Die bediener aanvaar 'n verbinding, lees 'n lading en stuur dit ongewys terug.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Die kliënt sluit eerste; vooraf is die teruggegee data nog steeds leesbaar.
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

    // Die kliënt se sluitingskennis gee die bediener se leeswerk 'n einde; die bediener, voordat die oordrag gesluit word,
    // gee sy eie sluitingskennis uit.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Prestasie-evaluering in besonderhede

${ ./bench/detail.md }
