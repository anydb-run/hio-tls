# hio_tls

TLS-lagret i hio. Det driver direkt den buffertfria tillståndsmaskinen i [rustls](https://docs.rs/rustls) och körs över godtycklig `AsyncReadRentVec + AsyncWriteRentVec`-ström, utan att längre reservera permanenta 16 KB mottagnings- och sändningsbuffertar per anslutning.

Kryptotext läses in i ett block från buffertpoolen och bearbetas på plats av rustls, medan den dekrypterade klartexten skrivs direkt till anroparens buffert. Blocket återlämnas till poolen så snart det är förbrukat. Vilande keep-alive-anslutningar använder inga buffertblock alls, och tillståndsmaskinen i användarläget upptar cirka 1,2 kB.

Funktionen är inaktiverad som standard. På Linux, när `ktls` är aktiverad, överlämnas mottagnings- och sändningsnycklarna till kärnan så snart handskakningen är klar: postskyddet flyttas till soketten, TLS-minnet i användarläge reduceras till 0, och nollkopieringsbaserade sändare som `send_file` kan aktiveras direkt på den krypterade anslutningen. `ktls_compiled()` rapporterar vid kompileringstid om den aktuella byggningen har denna förmåga, utan att detektera kärnan.

## Prestandautvärdering

${ ./bench.md }

## Kärnegenskaper

- Obuffrad tillståndsmaskin: anslutningen behåller endast rustls tillstånd och nyckelschema, utan någon dubbelbuffert för poster som kan växa.
- Noll buffertanvändning i vila: kryptotextfönstret (`rx_buf`) och den tillfälliga klartextbufferten (`PlainBuf`) är två oberoende block som allokeras vid behov. Vart och ett återlämnas omedelbart till `BufPool` när det töms eller blir inaktivt, varpå `live_block_cnt` återgår till 0; kryptotextfönstret börjar på 4 kB och växer efter behov.
- Strömläsning och -skrivning på postnivå: En post läses och bearbetas per anrop. Vid skrivning med stor buffert delas data automatiskt upp i flera poster och skickas i batch om högst 64 KB inom ett enda anrop. Den sammanfogade krypterade texten skrivs ut som en enda poolblock med ett enda `write_all`. Resterande klartext från en liten buffert sparas till nästa läsning. När även sparningsfönstret blir fullt lämnas även redan dekrypterade poster i rustls kvar till nästa läsning och väntar inte på överföring.
- Ren halvstängning: på kodvägen i användarläget skickar `shutdown` först `close_notify` och stänger sedan den underliggande skrivriktningen. När motparten stänger returneras 0 vid läsning, medan trunkering ger `UnexpectedEof`.
- Kärnavlastning: med `ktls`-funktionen rapporterar den underliggande `AsKtlsFd` om `ktls_supported()` och den råa filbeskrivaren. När handskakningen är klar och inga resterande data finns överlämnas nycklarna till drivrutinens `install_ktls`, som installerar kTLS. Om överföringen eller kärnan inte stöder detta stannar lösningen sömlöst i användarläge. Detta crate har inget direkt beroende av `hio_linux_sys`.
- Transparent vidarebefordran och nollkoppling: `TlsStream` vidarebefordrar `AsDriverSock`, och `hio_fs::send_file` kan skriva direkt till TLS-strömmen. Detta crate är inte direkt kopplat till funktionen för inaktiv batchlyssning; anroparen kan vid inaktivitet hämta den underliggande `TcpStream` och `TlsState` via `into_parts` / `from_parts` och överlämna dem till `hio_tcp::idle::IdleTcpSet` för förvaring.
- ALPN-överenskommelse: `alpn_protocol` returnerar det applikationsprotokoll som valdes under handskakningen. Vanliga protokoll och anpassade protokoll på högst 14 byte lagras inline i en kompakt 16 bytes utrymme; längre protokoll faller automatiskt tillbaka till en smalare lagringslösning. `TlsStream`, `TlsSplit` och `TlsState` bevaras i sin helhet även efter kärnavlastning.
- Exakt felrapportering: `TlsError::Io` bär direkt på `hio_trait::IoError`. Underliggande feltyp och ursprunglig kod går inte förlorade vid mappning till `io::Error`, och omvandlingen kräver ingen allokering.
- Full-duplex-delning: `into_split_with` delar anslutningen i en `TlsReadHalf` och en `TlsWriteHalf` enligt en stängning som anroparen tillhandahåller. Båda derefereras till `TlsSplit<R, W>` och delar samma TLS-tillstånd, med en kärnspärr per riktning, så att läsning och skrivning kan fortskrida samtidigt. `TlsSplit` tillhandahåller `is_ktls_offloaded`, `user_tls_size` och `alpn_protocol`.

## Semantik efter avlastning till kärnan

När postskyddet har överlämnats till kärnan tolkar användarläget inte längre några TLS-poster, vilket ger upphov till tre skillnader:

- Linux kTLS-svägen identifierar och hanterar TLS `close_notify`-larmet på 2 byte. `EIO` orsakad av en normal stängning från motparten omvandlas till EOF `Ok(0)`, medan övriga äkta `EIO`-fel bevaras. Övriga ohanterade kontrollposter (t.ex. TLS 1.3 `NewSessionTicket`) exponeras fortfarande via `EIO`. En avlastad server där motparten läser med vanlig `recv`/`read` bör sätta `send_tls13_tickets = 0`.
- Kärnan kan inte själv skicka `close_notify`, så `shutdown` efter avlastning utför endast en TCP-halvstängning.
- KeyUpdate och cache av sessionsbiljetter frigörs tillsammans med tillståndsmaskinen i användarläge. Kärnan dekrypterar poster, och `KeyUpdate` samt `NewSessionTicket` återvänder inte till användarläge. Eftersom kTLS inte har något gränssnitt för att installera nya nycklar följer en avlastad anslutning inte `KeyUpdate` och spårar inte heller sekretessgränsen för chifferpaket. Långvariga anslutningar måste återskapas innan gränsen nås, alternativt kvarhållas i TLS i användarläge.

## Filstruktur

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` och `KtlsState`. Uppdelat efter ansvar: `connector.rs` (ingångspunkter för klient och server), `state.rs` (tillståndsmaskin och postfönster), `record/` (postkryptering och -dekryptering: `mod.rs` för dispatching, `decrypt.rs` för dekryptering, `encrypt.rs` för kryptering), `drive.rs` (överföringsdrivning), `rw.rs` (läs- och skrivöverföring), `handshake.rs` (handskakning, uppdatering och stängning), `split.rs` (`TlsSplit` och läs-/skrivhalvor), `sni.rs` (inkrementell ClientHello SNI-avlyssning och snittbaserad parser), `ktls.rs` (kärnavlastning), `idle.rs` (`TlsState` och ingångspunkter för upp- och nedmontering).
- `src/ktls.rs`: ren Rust-omvandling av trafiknycklar till `KtlsKey`. Detektering av avlastning och installation i soketten tillhör överföringskontraktet `AsKtlsFd`; detta crate namnger inga plattformsspecifika paket.
- `src/error.rs`: `TlsError` och mappning till `io::Error`; varianten `Io` bevarar `hio_trait::IoError` oförändrad.
- `examples/tls_echo.rs`: komplett demonstration av handskakning, eko och stängning. `examples/sni_resolver.rs` demonstrerar handskakning där konfigurationen tillhandahålls via en SNI-resolveringskallback.

## Användning och gränssnitt

Klienter använder `TlsConnector::connect`, servrar använder `TlsAcceptor::accept`. Båda accepterar godtycklig ström som implementerar `TlsIo` och kan klonas. Den `Rc<BufPool>` som skickas vid konstruktion tillhandahåller fönster för varje ström och delar samma 1 Hz-återvinningsmekanism som kärnans buffertar.

`TlsIo` är ekvivalent med `AsyncReadRentVec + AsyncWriteRentVec` i en standardbyggning. På Linux med `ktls` aktiverat krävs dessutom `AsKtlsFd`. `TlsStream::get_ref` lånar den underliggande överföringen.

När certifikatet varierar med SNI används `TlsAcceptor::accept_with_resolver`. Den läser in den första ClientHello i ett poolat block, väntar på resolver-callbacken med värdnamnet som klienten angivit och skickar sedan samma block vidare till handskakningen, så att chifferdata inte behöver läsas in på nytt. När callbacken returnerar `None` avslutas anslutningen med `TlsError::NoCertificate`.

Följande exempel motsvarar `examples/sni_resolver.rs`:

```rust
//! Parsar serverkonfiguration från SNI i en simulerad TLS-anslutning.
//!
//! Certifikatet genereras inom processen, resolver-callbacken kan se värdnamnet som klienten angav, och servern läser in en nyttolast
//! innan anslutningen stängs. Hela flödet körs mot en deterministisk minnesbackend.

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

/// Servernamnet som ingår i det självsignerade certifikatet.
const SERVER_NAME: &str = "tenant.example.com";

/// Byte som klienten skickar.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurationer för klient och server som bygger på samma självsignerade certifikat.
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

`parse_client_hello_sni` exponerar samma skiva-parser för återanvändning i QUIC:s `CRYPTO`-flöde: den tar emot handskakningskroppen för en ClientHello (utan en bytes typ och tre bytes längd) och läser det första DNS-namnet.

Cachelagringsstrategin hanteras av anroparen. [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) tillhandahåller en enkärnig certifikatcachelagring ovanpå denna hook.

För att aktivera avlastning till kärnan aktiverar du först nyckelextrahering och sedan funktionen `ktls` i Linux-bygget:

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

## Status för kärnavlastning

`TlsStream::ktls_state()` anger vilken steg anslutningen nått. `is_ktls_offloaded()` är ekvivalent med `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: TLS körs fortfarande i användarläge – antingen saknas `ktls` i builden, transporten kan inte erhålla en rå filbeskrivare, kärnan saknar `tls`-modulen, eller så har användarlägesmaskinen kvar outtömda poster i kön;
- `CipherUnsupported`: Det förhandlade chifferpaketet har inget kärnformat för poster. Även om kärnan kan avlasta andra paket stannar anslutningen i användarläge;
- `Offloaded`: Kärnan har tagit över postskyddet och användarlägesmaskinen har frigjorts;
- `Failed`: Nyckelöverlämningen har tagit över användarlägesmaskinen men installationen misslyckades. Anslutningen rapporterar därefter fel som `ConnectionAborted`.

`hio_trait::Cap::ktls` beskriver tillgänglighet vid kompilerings- och detekteringsfas, medan `KtlsState` beskriver vilket steg ett specifikt flöde faktiskt har nått – bland aldrig ihop dem. `USER_TLS_SIZE` är den maximala storleken i byte för en användarläges TLS-anslutningsmaskin, och `user_tls_size` returnerar flödets aktuella upptäckt; efter avlastning är värdet 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` och `ktls_key_of_raw` exponerar konverteringar från rustls-version, chifferpaket och trafiknycklar till kTLS-representationer; de används enbart vid konstruktion av installationsparametrar på drivarsidan.

När `alpn_protocols` har angetts i rustls-konfigurationen kan du hämta resultatet av förhandlingen så snart handskakningen är klar:

```rust
let proto = tls.alpn_protocol();
```

## Uppdelning av läsning och skrivning

När handskakningen är klar kan `TlsStream` delas upp i två halvor så att läsning och skrivning kan fortskrida oberoende av varandra:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tar endast emot en `FnOnce(S) -> (R, W)`, så TLS-lagret är inte beroende av någon specifik sockettyp; vilken closure som helst som kan dela upp transporten fungerar.

Halvorna delar TLS-tillståndet och de två riktningarnas enkelkärniga spärrar: läsning av kryptotext håller endast lässpärren och sändning av poster endast skrivspärren, så ena sidan kan fortsätta sända medan den andra väntar på nätverket. Varje halva tillhandahåller `is_ktls_offloaded`, `user_tls_size` och `alpn_protocol`. ALPN-förfrågningar efter uppdelningen besvaras via en cache på en byte; andra protokoll än `h2` och `http/1.1` rapporteras endast av `TlsStream` före uppdelningen.

Följande kompletta och körbara exempel motsvarar `examples/tls_echo.rs`:

```rust
//! Echoar en nyttolast via en TLS-lyssnare och en TLS-klient.
//!
//! Programmet körs mot en deterministisk minnesbackend: certifikatet genereras inom processen, och handskakningen på båda sidor drivs av en
//! enkärnig executor genom polling, så den utskrivna nyttolastlängden är identisk på alla plattformar.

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

/// Servernamnet som ingår i det självsignerade certifikatet.
const SERVER_NAME: &str = "localhost";

/// Antalet byte klienten skickar och förväntar sig att få tillbaka.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurationer för klient och server som bygger på samma självsignerade certifikat.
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
    // Servern accepterar en anslutning, läser en nyttolast och skickar tillbaka den oförändrad.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klienten stänger först; innan dess är den echoade datan fortfarande läsbar.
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

    // Klientens stängningsmeddelande avslutar serverns läsning. Servern skickar
    // sitt eget stängningsmeddelande innan transporten stängs.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detaljerad prestandautvärdering

${ ./bench/detail.md }
