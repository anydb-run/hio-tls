# hio_tls

hio TLS-kiht. See juhhib otseselt [rustls](https://docs.rs/rustls) puhvriteta olekumasinat, töötab mis tahes `AsyncReadRentVec + AsyncWriteRentVec` voogude peal ning ei hoiata enam iga ühenduse jaoks pidevalt 16 KB saatmis- ja vastuvõtupuhvreid.

Šifritekst loetakse puhvripulgi plokki ja antakse kohapeal rustlsile töötlemiseks; dekrüpteeritud lihttekst kirjutatakse otse väljakutsuja puhvrisse. Niipea kui plokk on ära kasutatud, tagastatakse see kohe pulgisse. Jõudeolekus olevad keep-alive-ühendused ei hõlma ühtegi puhvriplokki ja kasutajaruumi olekumasina suurus on umbes 1,2 KB.

Vaikimisi pole lubatud. Linuxis `ktls`-i aktiveerimisel antakse kohe pärast käsitsemise lõppu saatmis- ja vastuvõtuvõtmed tuumale: salvestiste kaitse viiakse soketti, kasutajarežiimi TLS mälu väheneb nullini ning `send_file` ja muud nullkoopiaga saatjad saavad otse mõjuda juba krüpteeritud ühendusele. `ktls_compiled()` teatab kompilatsiooniajaks, kas käesolev ehitus seda võimalust toetab, ilma tuuma tuvastamata.

## Tootlikkuse hindamine

${ ./bench.md }

## Põhiomadused

- Puhvrideta olekumasin: ühendus säilitab ainult rustlsi oleku ja võtmetabeli, kasvavat topeltpuhvrit kirjete jaoks pole.
- Nullkasutus jõudeolekus: šifriteksti aken (`rx_buf`) ja ajutiselt hoitav lihttekst (`PlainBuf`) on kaks eraldi vajaduspõhiselt eraldatavat plokki. Kumbki tagastatakse tühjenemisel või jõudeolekusse jäämisel kohe `BufPool`-ile, `live_block_cnt` langeb tagasi nullini; šifriteksti aken hakkab 4 KB-st ja kasvab vajaduse järgi.
- Salvestustaseme vooglugemine ja -kirjutamine: iga lugemiskäiguga töödeldakse üht salvestust; suured kirjutamispuhvrid jagatakse automaatselt mitmeks salvestuseks ja saadetakse ühe kõne käigus partii kaupa kuni 64 KB ulatuses. Partii salastatud tekst kirjutatakse ühe `write_all`-kõnega ühe puhverplokkina, väikese puhvri jäänud avatud tekst säilitatakse järgmiseks lugemiseks. Kui ka ajutine salvestusakent täitub, jäetakse rustlisis juba dekrüpteeritud salvestused samuti järgmiseks lugemiseks ega oodata nende edastamist.
- Puhas poolsulgemine: kasutajaruumi teel saadab `shutdown` kõigepealt `close_notify` ja sulgeb seejärel alusvoo kirjutamissuuna; pärast partneri sulgemist tagastab lugemine 0 ja andmete kärpimise korral antakse viga `UnexpectedEof`.
- Tuumakoormuse mahaandmine: `ktls` funktsionaalsuse korral teatab edastuse `AsKtlsFd` `ktls_supported()` ja paljastatud kirjeldest; kui käsitsamine on lõpetatud ja jääkuid andmeid pole, antakse võti draiveri `install_ktls`-ile, kes paigaldab kTLS-i. Kui edastus või tuum ei toeta, jääb süsteem sujuvalt kasutajarežiimi. Käesolev crate ei sõltu otseselt `hio_linux_sys`-ist.
- Läbipaistev edastus ja nullsides: `TlsStream` edastab `AsDriverSock`-i ning `hio_fs::send_file` saab kirjutada otse TLS-voo peale. Käesolev crate ei ole sidunud kasutamata partiikuulamisfunktsiooniga; kõnelejatel on võimalik vabade perioodide jooksul `into_parts` / `from_parts` kaudu alus `TcpStream` ja `TlsState` tagasi saada ning anda nad `hio_tcp::idle::IdleTcpSet`-i hallata.
- ALPN läbirääkimine: `alpn_protocol` tagastab käsitsemisel valitud rakendusprotokolli. 16-baidne kompaktne salvestus mahutab otse levinud ja kuni 14 märgi pikkused kohandatud protokolli; liiga pikad protokolli nimed suunatakse automaatselt lahja salvestuse juurde. Pärast tuumakoormuse mahaandmist säilitavad `TlsStream`, `TlsSplit` ja `TlsState` oma täieliku seisundi.
- Vearaporteeringu täpsus: `TlsError::Io` kannab otse `hio_trait::IoError`-i. Alusveade liigid ja algkoodid ei kao `io::Error`-i kaardistamisel ning teisendamine ei eralda mälu.
- Täisdupleksne jagamine: `into_split_with` jagab ühenduse kõneleja pakku sulgue põhjal `TlsReadHalf`-iks ja `TlsWriteHalf`-iks. Mõlemad delegeerivad `TlsSplit<R, W>`-le, jagavad sama TLS olekut ning igale suunale on üks ühetuumaline lukk, mistõttu lugemine ja kirjutamine võivad edeneda paralleelselt. `TlsSplit` pakub `is_ktls_offloaded`, `user_tls_size` ja `alpn_protocol`.

## Semantika pärast tuumale delegeerimist

Kui kirjete kaitse on antud tuumale, ei töötle kasutajaruum enam ühtegi TLS-i kirjet, millest tuleneb kolm erinevust:

- Linuxi kTLS tee tuvastab ja töötleb 2-baidise TLS `close_notify` häire, teisendades vastaspoole tavapärasest sulgemisest tuleneva `EIO` puhtalt EOF-iks `Ok(0)` ning säilitades samal ajal kõik muud tegelikud `EIO`-d. Ülejäänud töötlemata kontrollsalvestised (näiteks TLS 1.3 `NewSessionTicket`) jäävad `EIO` kaudu kättesaadavaks. Kui mahaantud serveris loeb vastaspool tavaliste `recv`/`read`-ga, tuleb seada `send_tls13_tickets = 0`.
- Tuum ei saa ise `close_notify`-d saata, seega teeb pärast delegeerimist `shutdown` ainult TCP poolsulgemise.
- `KeyUpdate` ja sessiooni piletite vahemälu vabastatakse koos kasutajarežiimi olekumasinaga. Tuum dekrüpteerib salvestised, mistõttu `KeyUpdate` ja `NewSessionTicket` ei naase kasutajarežiimi; kTLS-il puudub ka uute võtmete paigaldamise liides. Seetõttu ei järgi mahaantud ühendus `KeyUpdate`-sid ega jälgi krüptosüsteemide salajasuse piire. Pikaajalised ühendused tuleb enne piiri saavutamist ise ümber luua või jätta kasutajarežiimi TLS-i.

## Failide paigutus

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ja `KtlsState`. Vastavalt ülesannetele jaotatud failideks `connector.rs` (kliendi ja serveri sissepääsud), `state.rs` (olekumasin ja salvestiste aken), `record/` (salvestiste krüpteerimine ja dekrüpteerimine: `mod.rs` suunab, `decrypt.rs` dekrüpteerib, `encrypt.rs` krüpteerib), `drive.rs` (edastusdraiver), `rw.rs` (lugemine ja kirjutamine edastuses), `handshake.rs` (käsitsamine, värskendamine ja sulgemine), `split.rs` (`TlsSplit` ning lugemis- ja kirjutamispooled), `sni.rs` (ClientHello SNI järkjärguline tuvastamine ja lõikur), `ktls.rs` (tuumakoormuse mahaandmine), `idle.rs` (`TlsState` ja selle ümberkujundamise sissepääsud).
- `src/ktls.rs`: voogvõtmete puhast Rusti teisendus `KtlsKey`-ks. Tuvastamine ja soketi paigaldus kuuluvad `AsKtlsFd` edastuslepingusse; käesolev crate ei nimeta platvormipakette.
- `src/error.rs`: `TlsError` ja selle kaardistamine `io::Error`-iks; `Io` variant säilitab `hio_trait::IoError`-i muutumatuna.
- `examples/tls_echo.rs`: täielik näide käsitsemisest, kajastamisest ja sulgemisest; `examples/sni_resolver.rs` näitab käsitsemist, mille konfiguratsiooni pakub SNI-l põhinev tagasiside.

## Kasutamine ja liidesed

Klient kasutab `TlsConnector::connect`-i, server aga `TlsAcceptor::accept`-i. Mõlemad võtavad vastu mis tahes `TlsIo` rakendava voogu ja on kloonitavad. Konstruktorile antud `Rc<BufPool>` pakub igale voole akna ning jagab tuumapuhvriga sama 1 Hz taaskasutust.

Tavalises ehituses on `TlsIo` samaväärne `AsyncReadRentVec + AsyncWriteRentVec`-ga; Linuxis ja `ktls`-i lubamise korral nõutakse lisaks `AsKtlsFd`. `TlsStream::get_ref` laenab alus-edastust.

Sertifikaadi muutumisel SNI järgi kasutage `TlsAcceptor::accept_with_resolver`. See loeb esimese ClientHello puleeritud plokki, ootab lahendamise tagasisidet kasutades klienti esitatud võrguhosti nime ning edastab seejärel sama ploki käsitlemisele, mistõttu krüpteeritud andmeid ei loeta korduvalt. Kui tagasiside tagastab `None`, lõpetatakse ühendus veaga `TlsError::NoCertificate`.

Järgmine näide vastab failile `examples/sni_resolver.rs`:

```rust
//! Simuleeritud TLS-ühenduse SNI põhjal serverikonfiguratsiooni lahendamine.
//!
//! Sertifikaat genereeritakse protsessi sees; lahendamise tagasiside näeb klienti esitatud võrguhosti nime ja server loeb ühe koormuse,
//! seejärel sulgeb ühenduse. Kogu protsess toimub deterministliku mälutaguse peal.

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

/// Isesallkirjastatud sertifikaadiga kaasnev serverinimi.
const SERVER_NAME: &str = "tenant.example.com";

/// Kliendi saadetud baitid.
const PAYLOAD: &[u8] = b"ping";

/// Sama isesallkirjastatud sertifikaadi kliendi- ja serverikonfiguratsiooni loomine.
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

`parse_client_hello_sni` pakub üht ja sama lõigul põhinevat lahendajat, mida saavad QUIC-i `CRYPTO`-voogud taaskasutada: edastatakse ClientHello käsitlemise keha (ilma ühebaidilise tüübimarkeri ja kolmebaidilise pikkusväljata) ning loetakse esimene DNS-nimi.

Vahemälu strateegia eest vastutab kutse tegija; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) pakub selle pistiku põhjal ühetuumalist sertifikaatide vahemälu.

Tuumale delegeerimise lubamiseks luba kõigepealt võtmete eraldamine ja seejärel luba Linuxi ehituses funktsioon `ktls`:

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

## Tuumaaluse väljastamise olekud

`TlsStream::ktls_state()` näitab, millisesse etappi see ühendus on jõudnud, ning `is_ktls_offloaded()` on samaväärne väljendiga `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: praegu kasutatakse endiselt kasutaja-režiimi TLS-i — ehituses puudub `ktls`, ülekande kaudu pole võimalik saada toordeskriptorit, tuumas puudub `tls`-moodul või kasutaja-režiimi olekumasin hoiab veel tühjendamata kirjeid;
- `CipherUnsupported`: kokkulepitud krüptoskeemil puudub tuuma kirjeformaadi tugi, mistõttu jääb ühendus kasutaja-režiimi isegi siis, kui tuum suudaks muid skeeme tuumaalusesse režiimi viia;
- `Offloaded`: tuum võtab kirje kaitse üle ja kasutaja-režiimi olekumasin on vabastatud;
- `Failed`: võtmevahetus on kasutaja-režiimi olekumasina juba ära võtnud, kuid installimine ebaõnnestus; alates sellest hetkest teatab ühendus veast `ConnectionAborted`.

`hio_trait::Cap::ktls` kirjeldab „kompileerimis- ja avastusajal saadavust", `KtlsState` aga „selle voo tegelikku edasiminekut" — neid ei tohi segi ajada. `USER_TLS_SIZE` tähistab kasutaja-režiimi ühenduse olekumasina baitide maksimaalset suurust; `user_tls_size` tagastab voo praeguse kasutuse, mis pärast tuumaalust väljastamist on 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ja `ktls_key_of_raw` paljastavad rustlsi versiooni, krüptoskeemi ning liiklusvõtmete teisendused kTLS-i esituseks; neid kasutatakse ainult draiveri poolt asuvate installiparameetrite loomisel.

Pärast `alpn_protocols` määramist rustlsi konfiguratsioonis saab kohe pärast käepigistuse lõppu pärida läbirääkimiste tulemust:

```rust
let proto = tls.alpn_protocol();
```

## Lugemise ja kirjutamise poolitamine

Pärast käepigistuse lõppu saab `TlsStream`-i jagada kaheks pooeks, et lugemine ja kirjutamine saaksid edeneda eraldi:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` võtab vastu ainult ühe `FnOnce(S) -> (R, W)`, mistõttu TLS-kiht ei sõltu konkreetsest soklitüübist ja sobib iga sulgur, mis suudab ülekande poolitada.

Mõlemad pooled jagavad TLS-i olekut ja mõlema suuna ühetuumalisi väravasid: šifriteksti lugemine hõivab ainult lugemisvärava, kirjete saatmine ainult kirjutusvärava ja kui üks pool ootab võrku, saab teine siiski saata. Mõlemal poolel on `is_ktls_offloaded`, `user_tls_size` ja `alpn_protocol`. Pärast poolitamist vastatakse ALPN-i päringutele ühebaidisest vahemälust; muid protokolle peale `h2` ja `http/1.1` teatab ainult `TlsStream` enne poolitamist.

Allpool olev täielikult käivitatav näide vastab failile `examples/tls_echo.rs`:

```rust
//! Koormuse kajastamine TLS-kuulaja ja TLS-kliendi kaudu.
//!
//! Programm töötab deterministliku mälutaguse peal: sertifikaat genereeritakse protsessi sees ja mõlema poole käsitlemise
//! viib läbi ühetuumaline täitja, mistõttu väljastatud koormuse pikkus on igal platvormil identne.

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

/// Isesallkirjastatud sertifikaadiga kaasnev serverinimi.
const SERVER_NAME: &str = "localhost";

/// Baitide arv, mille klient saadab ja ootab tagasi.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Sama isesallkirjastatud sertifikaadi kliendi- ja serverikonfiguratsiooni loomine.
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
    // Server võtab vastu ühenduse, loeb ühe koormuse kajastab selle muutumatuna tagasi.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klient sulgeb ühenduse esimesena; enne seda on kajastatud andmed endiselt loetavad.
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

    // Kliendi sulgemisteade lõpetab serveri lugemise ja server saadab enne ülekande sulgemist
    // ka oma sulgemisteate.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Jõudlus hindamise üksikasjad

${ ./bench/detail.md }
