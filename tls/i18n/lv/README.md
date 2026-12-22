# hio_tls

hio TLS slānis. Tas tieši vada [rustls](https://docs.rs/rustls) bezbufera stāvokļa mašīnu un darbojas jebkuras `AsyncReadRentVec + AsyncWriteRentVec` plūsmas virs, vairs neatstājot 16 KB sūtīšanas un saņemšanas buferus aktīvus katrai savienojumam.

Šifrētie dati, ielasīti vienā bufera pulka blokā, uz vietas tiek nodoti rustls apstrādei, atšifrētie dati tieši rakstāmi izsaucēja buferā; tiklīdz bloks ir izmantots, tas tūlīt atgriežas pulkā. Bezdarbībā esošas glābšanas savienojumi neaizņem nekādu bufera pulka bloku; lietotāja režīma stāvvilktājs ir aptuveni 1.2 KB.

Iespēja pēc noklusējuma nav ieslēgta. Linux sistēmā, iespējojot `ktls`, tiklīdz savienojums ir pabeigts, sūtīšanas un saņemšanas atslēgas tiek nodotas kodolam: datuierakstu aizsardzība pāriet uz ligzdu, lietotāja režīma TLS atmiņa samazinās līdz 0, un tādi bezkopēšanas nosūtītāji kā `send_file` var tieši darboties ar jau šifrēto savienojumu. `ktls_compiled()` kompilācijas laikā norāda, vai šī iespēja ir pieejama attiecīgajā būvējumā, neizpētot kodolu.

## Veiktspējas novērtējums

${ ./bench.md }

## Galvenās īpašības

- Bezbufera stāvvilktājs: savienojums saglabā tikai rustls stāvokli un atslēgu tabulu, bez pieaugoša ierakstu dubultbufera.
- Nulles aizslodze bezdarbībā: šifrēto datu logiņš (`rx_buf`) un pagaidu atšifrētie dati (`PlainBuf`) ir divi neatkarīgi pieprasījuma bloki, kas katrs, tiklīdz iztukšoti vai bezdarbojoši, tūlīt atgriežas `BufPool`; `live_block_cnt` atgriežas pie 0; šifrēto datu logiņš aug no 4 KB pēc pieprasījuma.
- Ierakstu līmeņa straumes lasīšana un rakstīšana: katrā lasījumā tiek apstrādāts viens ieraksts; lieli buferi rakstot automātiski tiek sadalīti vairākos ierakstos, un viena izsaukuma laikā tie tiek grupēti un nosūtīti līdz 64 KB apjomā. Grupētais šifrētais teksts kā viens pulka bloks tiek pierakstīts ar vienu `write_all` izsaukumu, bet neliela bufera atlikušais neatšifrētais teksts tiek pagaidām saglabāts nākamajam lasījumam; ja arī pagaidu glabāšanas logs piepildās, rustls jau atšifrētie ieraksti tiek atstāti nākamajam lasījumam un netiek gaidīti pārraides pabeigšanai.
- Tīra daļēja slēgšana: lietotāja režīma ceļa `shutdown` vispirms nosūta `close_notify`, pēc tam aizver apakšējā līmeņa rakstīšanas virzienu; pretendentu pusei aizverot, lasīšana atgriež 0, nogrieztos gadījumā tiek ziņots par `UnexpectedEof`.
- Izslodzes nodošana kodolam: iespējas `ktls` gadījumā pārraides `AsKtlsFd` atgriež `ktls_supported()` un neapstrādātu deskriptoru; kad savienojums ir pabeigts un nav atlikušo datu, atslēgas tiek nodotas draivera funkcijai `install_ktls`, kas instalē kTLS. Ja pārraide vai kodols to neatbalsta, darbība netraucēti turpinās lietotāja režīmā. Šis crate nav tieši atkarīgs no `hio_linux_sys`.
- Caurlaide un nulle saistīšanas: `TlsStream` pārraida `AsDriverSock`, un `hio_fs::send_file` var rakstīt tieši TLS plūsmā; šis crate nav tieši saistīts ar bezdarbības masveida klausīšanās iespēju — izsaukējs bezdarbības laikā ar `into_parts` / `from_parts` var atgūt zemāko līmeņa `TcpStream` un `TlsState` un nodot tos pārvaldībā `hio_tcp::idle::IdleTcpSet`.
- ALPN saskaņošana: `alpn_protocol` atgriež savienojuma izveidē izvēlēto lietojumprogrammas protokolu; 16 baitu kompaktajā glabāšanā iekšlīnijā tiek glabāti izplatītie protokoli un pielāgotie protokoli ar garumu līdz 14 baitiem, bet pārāk garus protokolu nosaukumus automātiski pārcēļ uz taupīgu glabāšanu; pēc izslodzes nodošanas kodolam `TlsStream`, `TlsSplit` un `TlsState` joprojām tiek pilnībā saglabāti.
- Kļūdu precizitāte: `TlsError::Io` tieši satur `hio_trait::IoError`; zemākā līmeņa kļūdu veidi un sākotnējie kodi netiek zaudēti, tos kartējot uz `io::Error`, un konvertēšana neprasa atmiņas allokāciju.
- Pilndupleksa sadalīšana: `into_split_with` saskaņā ar izsaukēja norādīto slēgumu sadala savienojumu `TlsReadHalf` un `TlsWriteHalf`; abas puses atreferencējoties atgriež `TlsSplit<R, W>`, kopīgo vienu un to pašu TLS stāvokli un katram virzienam vienu kodola durvis, ļaujot lasīšanai un rakstīšanai notikt vienlaikus. `TlsSplit` nodrošina `is_ktls_offloaded`, `user_tls_size` un `alpn_protocol`.

## Semantika pēc kodola pārnēsāšanas

Ierakstu aizsardzībai nododot kodolam, lietotāja režīmā vairs netiek analizēts neviens TLS ieraksts, kā rezultātā rodas trīs atšķirības:

- Linux kTLS ceļš atpazīst un apstrādā 2 baitu TLS `close_notify` paziņojumu, tādējādi pretējās puses normālu aizvēršanu, kas rada `EIO`, tīri pārveidojot par EOF `Ok(0)`, bet saglabājot pārējos reālos `EIO` gadījumus; citi neapstrādāti vadības datuieraksti, piemēram, TLS 1.3 `NewSessionTicket`, joprojām tiek atklāti caur `EIO`. Ja pēc izslodzes nodošanas serveris saņem parastu `recv`/`read` no pretējās puses, tam jāiestata `send_tls13_tickets = 0`.
- Kodols nespēj aktīvi nosūtīt `close_notify`, pārnēsāta `shutdown` veic tikai TCP daļēju slēgšanu.
- KeyUpdate un sesijas biļešu kešatmiņa tiek atbrīvota kopā ar lietotāja režīma stāvokļa mašīnu. Kodols atšifrē datuierakstus, tāpēc `KeyUpdate` un `NewSessionTicket` neatgriežas lietotāja režīmā, turklāt kTLS nepiedāvā saskarni jaunu atslēgu instalēšanai; tādēļ pēc izslodzes nodošanas savienojums vairs neseko `KeyUpdate` un neizseko šifrējuma komplektu slepenības robežu. Ilgstošam savienojumam tas pirms robežas sasniegšanas pašam jāpārbūvē vai arī jāatstāj TLS lietotāja režīmā.

## Failu struktūra

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` un `KtlsState`. Pēc atbildības jomas tie ir sadalīti šādos failos: `connector.rs` (klienta un servera ieejas punkti), `state.rs` (stāvokļa mašīna un datuierakstu logs), `record/` (datuierakstu šifrēšana un atšifrēšana: `mod.rs` veic sadalījumu, `decrypt.rs` — atšifrēšanu, `encrypt.rs` — šifrēšanu), `drive.rs` (pārraides draiveris), `rw.rs` (lasīšanas un rakstīšanas pārraide), `handshake.rs` (savienojuma izveide, atjaunināšana un aizvēršana), `split.rs` (`TlsSplit` un lasīšanas/rakstīšanas puses), `sni.rs` (pakāpeniska ClientHello SNI novērošana un šķēlumu parsētājs), `ktls.rs` (izslodzes nodošana kodolam) un `idle.rs` (`TlsState` un tā izveides/izjaukšanas ieejas punkti).
- `src/ktls.rs`: tīra Rust koda konvertēšana no datplūsmas atslēgām uz `KtlsKey`; izslodzes nodošanas noteikšana un ligzdas instalēšana pieder `AsKtlsFd` pārraides līgumam, un šis crate neizdala atsevišķu platformas pakotni.
- `src/error.rs`: `TlsError` un tā kartēšana uz `io::Error`; `Io` variants saglabā `hio_trait::IoError` nemainītu.
- `examples/tls_echo.rs`: pilnīgs savienojuma izveides, atbalss un aizvēršanas paraugs; `examples/sni_resolver.rs` demonstrē savienojuma izveidi, kurai konfigurāciju nodrošina pēc SNI veiktas meklēšanas atgriezeniskais izsaukums.

## Izmantošana un saskarnes

Klients izmanto `TlsConnector::connect`, bet serveris — `TlsAcceptor::accept`. Abi pieņem jebkuru plūsmu, kas īsteno `TlsIo`, un abus var klonēt; konstrukcijas laikā norādītais `Rc<BufPool>` nodrošina katrai plūsmai logu, koplietojot ar galveno buferi vienu un to pašu 1 Hz atgūšanas sistēmu.

Parastā būvējumā `TlsIo` ir ekvivalenti `AsyncReadRentVec + AsyncWriteRentVec`; Linux sistēmā ar iespējotu `ktls` tiek prasīts arī `AsKtlsFd`. `TlsStream::get_ref` aizņemas zemākā līmeņa pārraides objektu.

Ja sertifikāts mainās atkarībā no SNI, izmantojiet `TlsAcceptor::accept_with_resolver`. Tas pirmo ClientHello nolasīta pulētā blokā, ar klienta norādīto domēna vārdu gaida atšifrēšanas atgriezenisko saiti un pēc tam to pašu bloku nodod rokasspiedienam, tādējādi neizraisot šifrētā teksta atkārtotu nolasīšanu. Ja atgriezeniskā saite atgriež `None`, savienojums tiek pārtraukts ar `TlsError::NoCertificate`.

Šeit dotais piemērs atbilst failam `examples/sni_resolver.rs`:

```rust
//! No simulētas TLS savienojuma SNI tiek atšifrēta servera konfigurācija.
//!
//! Sertifikāts tiek ģenerēts procesā; atšifrēšanas atgriezeniskajā saitē ir redzams klienta norādītais domēna vārds, un, serverim nolasīju vienu slodzi,
//! savienojums tiek aizvērts. Viss process notiek deterministiskā atmiņas aizmugurē.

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

/// Pašparakstītā sertifikātā ietvertais servera nosaukums.
const SERVER_NAME: &str = "tenant.example.com";

/// Klienta nosūtītie baiti.
const PAYLOAD: &[u8] = b"ping";

/// Klienta un servera konfigurācijas, kas veidotas ar to pašu pašparakstīto sertifikātu.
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

`parse_client_hello_sni` nodrošina to pašu šķēluma atšifrētāju, ko var atkārtoti izmantot QUIC `CRYPTO` plūsmā: tam tiek nodots ClientHello rokasspiediena saturs (izņemot viena baita veida lauku un trīs baitu garuma lauku), un tas nolasītu pirmo DNS nosaukumu.

Par kešatmiņas stratēģiju atbild izsaukējs; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) šī āķa pamatā nodrošina viena kodola sertifikātu kešatmiņu.

Lai aktivizētu kodola pārnēsāšanu, vispirms jāieslēg atslēgu ekstrakcija, pēc tam Linux kompilācijā jāaktivizē `ktls` īpašība:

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

## Kodola atslodzes stāvoklis

`TlsStream::ktls_state()` norāda, kurā posmā nonācis šis savienojums; `is_ktls_offloaded()` ir ekvivalents `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: pašlaik joprojām tiek izmantots lietotāja režīma TLS — kompilācijā nav iekļauts `ktls`, pārraide nesaņem neapstrādātu desriptoru, kodolā nav moduļa `tls` vai lietotāja režīma stāvokļa automāts vēl satur neiztukšotus ierakstus;
- `CipherUnsupported`: saskaņotajam šifrēšanas komplektam nav kodola ieraksta formāta; pat ja kodols spēj atslodzet citus komplektus, savienojums paliek lietotāja režīmā;
- `Offloaded`: kodols pārņem ierakstu aizsardzību, un lietotāja režīma stāvokļa automāts ir atbrīvots;
- `Failed`: atslēgu nodošana jau ir pārņēmusi lietotāja režīma stāvokļa automātu, taču instalēšana neizdevās; turpmāk savienojums ziņo par kļūdu `ConnectionAborted`.

`hio_trait::Cap::ktls` raksturo to, kas ir pieejams kompilācijas un noteikšanas laikā, savukārt `KtlsState` raksturo, kurā posmā faktiski nonākusi šī plūsma; šos divus jēdzienus nevajadzētu sajaukt. `USER_TLS_SIZE` ir viena lietotāja režīma savienojuma stāvokļa automāta baitu maksimālais apjoms, bet `user_tls_size` atgriež šīs plūsmas pašreizējo patēriņu; pēc atslodzes tas ir 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` un `ktls_key_of_raw` atklāj rustls versijas, šifrēšanas komplekta un datplūsmas atslēgas pārvērtības uz kTLS reprezentāciju; tās tiek izmantotas tikai instalācijas parametru izveidei draivera pusē.

Pēc `alpn_protocols` iestatīšanas rustls konfigurācijā, rokasspiedienam beidzoties, var izprast sarunas rezultātu:

```rust
let proto = tls.alpn_protocol();
```

## Lasīšanas un rakstīšanas sadalīšana

Pēc rokasspiediena pabeigšanas `TlsStream` var sadalīt divās pusēs, lai lasīšana un rakstīšana varētu atsevišķi turpināties:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` pieņem tikai vienu `FnOnce(S) -> (R, W)`, tāpēc TLS slānis nav atkarīgs no konkrētas ligzdas tipa, jebkura slēdzes funkcija, kas spēj sadalīt pārsūtīšanas kanalu, ir piemērota.

Abas puses dalās ar TLS stāvokli un vienkodola durvju pāri divos virzienos: šifrēto datu lasīšana aizņem tikai lasīšanas durvis, ierakstu sūtīšana aizņem tikai rakstīšanas durvis, kamēr viena puse gaida tīkla, otra puse var turpināt sūtīt. Katra puse nodrošina `is_ktls_offloaded`, `user_tls_size` un `alpn_protocol`. Pēc sadalīšanas ALPN atbilst no viena bītes kešatmiņas, protokoli ārpus `h2` un `http/1.1` tiek ziņoti tikai pirms sadalīšanas no `TlsStream`.

Šeit ir pilns izpildāms piemērs, kas atbilst `examples/tls_echo.rs`:

```rust
//! Izmantojot TLS klausītāju un TLS klientu, atkārtoti nosūtīt vienu slodzi.
//!
//! Programma darbojas deterministiskā atmiņas aizmugurē: sertifikāts tiek ģenerēts procesā, un abu pušu rokasspiedienus
//! virza uz priekšu viens koda lapas izpildītājs; tāpēc visās platformās tiek izdrukāts vienāds slodzes garums.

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

/// Pašparakstītā sertifikātā ietvertais servera nosaukums.
const SERVER_NAME: &str = "localhost";

/// Baitu skaits, ko klients nosūta un gaida atpakaļ.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Klienta un servera konfigurācijas, kas veidotas ar to pašu pašparakstīto sertifikātu.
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
    // Serveris pieņem vienu savienojumu, nolasītu vienu slodzi un to atkārtoti nosūtītu.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klients savienojumu aizver pirmais; pirms tam atkārtotie dati joprojām ir nolasāmi.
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

    // Klienta aizvēršanas paziņojums pabeidz servera nolasīšanu; pirms pārraides aizvēršanas
    // serveris nosūta savu aizvēršanas paziņojumu.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
