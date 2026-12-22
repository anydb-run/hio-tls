# hio_tls

hio TLS sluoksnis. Tiesiogiai veda [rustls](https://docs.rs/rustls) be buferio būsenų automatą, veikia ant bet kokios `AsyncReadRentVec + AsyncWriteRentVec` srovės ir nebelaiko nuolatinių 16 KB siuntimo/imimo buferių kiekvienam sujungimui.

Šifruoti duomenys, išskaityti į buferių baseino bloką, ten pat perduodami rustls apdorojimui, o iššifruotas atvirasis tekstas rašomas tiesiogiai į kviečiančiojo buferį; kai blokas išnaudotas, jis iškart grąžinamas į baseiną. Neaktyvūs išlaikymo sujungimai neužima jokio buferio bloko, naudotojo lygmens būsenos mašina užima apie 1,2 KB.

Funkcija iš pradžių neįjungta. Linux su įjungta `ktls` parinktimi, užbaigus rankos paspaudimą, siuntimo ir imimo raktai perduodami branduoliui: įrašų apsauga perkeliama į lizdą, vartotojo erdvės TLS atmintis sumažėja iki 0, nulio kopijavimo siuntikliai, pvz., `send_file`, gali tiesiogiai veikti šifruotu sujungimu. `ktls_compiled()` kompiliavimo metu praneša, ar dabartinė surinktis turi šią galimybę, nepatikrina branduolio.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės savybės

- Be buferio būsenos mašina: sujungimas tik saugo rustls būseną ir raktų lentelę, nėra plečiamo įrašų dvigubo buferio.
- Nulinis užimtumui atpalaidavus: šifruotų duomenų langelis (`rx_buf`) ir laikinas atvirasis tekstas (`PlainBuf`) – du nepriklausomi, pagal poreikį priskiriami blokai; ištuštėjus ar atpalaidavus, jie iškart grąžinami į `BufPool`, `live_block_cnt` grįžta į 0; šifruotų duomenų langelis auga pagal poreikį nuo 4 KB.
- Įrašų lygio srautinis skaitymas ir rašymas: vienu skaitymo ciklu apdorojamas vienas įrašas; didelio buferio rašymas automatiškai suskaidomas į kelis įrašus ir per vieną iškvietimą suruošiamas partiniu siuntimu iki 64 KB, o suruošta šifruota informacija kaip vienas baseino blokas išrašoma vienu `write_all` kvietimu; mažo buferio likusi nešifruota informacija laikinai išsaugoma iki kito skaitymo. Kai laikinojo saugojimo langas irgi prisipildo, rustls jau iššifruoti įrašai taip pat paliekami kitam skaitymui ir nėra laukiami perdavimo.
- Švari pusinė uždarimas: naudotojo lygmens kelio `shutdown` pirmiausia siunčia `close_notify`, tada uždaro žemesnį rašymo kryptį; kitai pusei uždengus, skaitymas grąžina 0, nutraukus – praneša `UnexpectedEof`.
- Branduolio iškėlimas: `ktls` funkcijos režimu transporto `AsKtlsFd` praneša apie `ktls_supported()` ir žalią deskriptorą; kai rankos paspaudimas užbaigtas ir nėra likutinių duomenų, raktai perduodami vairuotojo `install_ktls`, kuris įdiegia kTLS. Jeigu transportas ar branduolis nepalaiko – sklandžiai lieka vartotojo erdvėje. Šis crate tiesiogiai nepriklauso nuo `hio_linux_sys`.
- Tiesioginis perdavimas ir be jokio sujungimo: `TlsStream` perduoda `AsDriverSock`, `hio_fs::send_file` gali tiesiogiai rašyti ant TLS srovės; šis crate tiesiogiai neriša su laisvos eilės masinio laukymo funkcija, kviečiantis gali laisvumo metu per `into_parts` / `from_parts` atgauti pagrindinį `TcpStream` ir `TlsState` ir perduoti `hio_tcp::idle::IdleTcpSet` priežiūrai.
- ALPN derinimas: `alpn_protocol` grąžina rankos paspaudimo metu pasirinktą programos protokolą; 16 baitų kompaktiška saugykla įterpia dažniausius ir ne ilgesnius nei 14 baitų pasirinktuosius protokolus, per ilgi protokolai automatiškai pereina prie plonos dėžutės saugyklos, `TlsStream`, `TlsSplit` ir `TlsState` po branduolio iškėlimo lieka visiškai nepažeisti.
- Klaidų tikslumas: `TlsError::Io` tiesiogiai neša `hio_trait::IoError`; pagrindinės klaidos rūšis ir pradinis kodas žemėlapiojant į `io::Error` nėra prarandami; keitimas atminties nepriskiria.
- Pilnavidurių skaidymas: `into_split_with` pagal kviečiančio paskirtą uždarąjį veiksmą padalija sujungimą į `TlsReadHalf` ir `TlsWriteHalf`; abu nužiūri į `TlsSplit<R, W>`, dalijasi tuo pačiu TLS būsena, kiekviena kryptis turi suktinį rakinį, skaitymas ir rašymas gali vykdyti vienu metu. `TlsSplit` teikia `is_ktls_offloaded`, `user_tls_size` ir `alpn_protocol`.

## Semantika perkėlus į branduolį

Įrašų apsaugai perduotai branduoliui, naudotojo lygmens nebeanalizuoja jokių TLS įrašų, todėl atsiranda trys skirtumai:

- Linux kTLS kelias atpažįsta ir suvartoja 2 baitų TLS `close_notify` perspėjimą, normalaus kito pusės uždarymo sukeltą `EIO` sklandžiai sukaupia į EOF `Ok(0)`, išsaugodamas kitus tikrus `EIO`; kiti neapdoroti valdymo įrašai (pvz., TLS 1.3 `NewSessionTicket`) vis dar atskleidžiami per `EIO`; po iškėlimo serveris, jei kito pusė skaito paprastu `recv`/`read`, turėtų nustatyti `send_tls13_tickets = 0`.
- Branduolis negali aktyviai išsiųsti `close_notify`, perkėlus `shutdown` atlieka tik TCP pusinį uždarimą.
- KeyUpdate ir sesijų bilietais saugykla išleidžiami kartu su vartotojo erdvės būsenų automatą. Branduolis dešifruoja įrašus; `KeyUpdate` ir `NewSessionTicket` negrįžta į vartotojo erdvę, o kTLS neturi naujų raktų diegimo sąsajos, todėl po iškėlimo sujungimai neseka `KeyUpdate` ir nesekioja šifro sakinio konfidencialumo ribos; ilgalaikiai sujungimai turi būti perstatomi prieš pasiekus ribą arba paliekami vartotojo erdvės TLS.

## Failų išdėstymas

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ir `KtlsState`. Pagal atsakomybes padalinti į `connector.rs` (kliento ir serverio įėjimo taškai), `state.rs` (būsenų automatas ir įrašų langas), `record/` (įrašų šifravimas ir dešifravimas: `mod.rs` – skirstymas, `decrypt.rs` – dešifravimas, `encrypt.rs` – šifravimas), `drive.rs` (transporto variklis), `rw.rs` (skaitymo/rašymo transportas), `handshake.rs` (rankos paspaudimas, atnaujinimas ir uždarymas), `split.rs` (`TlsSplit` ir skaitymo/rašymo pusės), `sni.rs` (inkrementinis ClientHello SNI užduotis ir pjūvio analizatorius), `ktls.rs` (branduolio iškėlimas), `idle.rs` (`TlsState` ir skaidymo/kaitymo taškai).
- `src/ktls.rs`: srauto raktų keitimas į `KtlsKey` grynu Rustu; iškėlimo patikra ir lizdo diegimas priklauso `AsKtlsFd` transporto sutarčiai, šis crate nenurodo platformos pakuotės.
- `src/error.rs`: `TlsError` ir žemėlapis į `io::Error`; `Io` variantas išsaugo `hio_trait::IoError` nepakitę.
- `examples/tls_echo.rs`: pilnas rankos paspaudimo, atspindžio ir uždarymo pavyzdys; `examples/sni_resolver.rs` rodo rankos paspaudimą, kurį konfigūruoja SNI sprendimo atšaukiamasis veiksmas.

## Naudojimas ir sąsajos

Klientas naudoja `TlsConnector::connect`, serveris – `TlsAcceptor::accept`. Abu priima bet kokią srovę, įgyvendinančią `TlsIo`, ir abu gali būti kopijami; konstravimo metu perduodamas `Rc<BufPool>` suteikia kiekvienos srovės langą, dalindamasis to paties 1 Hz atkūrimo ciklu su pagrindiniu buferiu.

`TlsIo` įprastame surinkime yra ekvivalentiškas `AsyncReadRentVec + AsyncWriteRentVec`; Linux su įjungta `ktls` taip pat reikalauja `AsKtlsFd`. `TlsStream::get_ref` pasiskolina pagrindinį transportą.

Kai sertifikatas kinta priklausomai nuo SNI, naudojamas `TlsAcceptor::accept_with_resolver`. Jis perskaito pirmąjį ClientHello į pulo bloką, kliento nurodytu hosto vardu laukia išskaidymo grąžinamojo kvietimo, o tada tą patį bloką perduoda rankos dalybai, todėl šifruotų duomenų pakartotinai neperskaito. Kai grąžinamasis kvietimas grąžina `None`, ryšys užbaigiamas klaida `TlsError::NoCertificate`.

Toliau pateiktas pavyzdys atitinka `examples/sni_resolver.rs`:

```rust
//! Iš imituoto TLS ryšio SNI išskaidoma serverio konfigūracija.
//!
//! Sertifikatas generuojamas proceso viduje, išskaidymo grąžinamajame kviete galima gauti kliento nurodytą hosto vardą, serveris perskaito vienos naudingosios apkrovos dalį ir
//! užverčia ryšį. Visas procesas vykdomas deterministinėje atminties aplinkoje.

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

/// Serverio vardas, nurodytas savarankiškai pasirašytame sertifikate.
const SERVER_NAME: &str = "tenant.example.com";

/// Kliento siunčiami baitai.
const PAYLOAD: &[u8] = b"ping";

/// Kliento ir serverio konfigūracijos, naudojant tą patį savarankiškai pasirašytą sertifikatą.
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

`parse_client_hello_sni` atskleidžia tą patį skilties išskaidymą, kad jį galėtų pakartotinai naudoti QUIC `CRYPTO` srautas: perduodama ClientHello rankos dalybos dalis (be vieno baito tipo ir trijų baitų ilgio), o skaitomas pirmasis DNS vardas.

Už talpyklos strategiją atsako kviečiantysis kodas; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ant šios sąsajos teikia vieno branduolio sertifikatų talpyklą.

Įjungti perkėlimą į branduolį, pirmiausia atidarykite rakto išgavimą, tada Linux surinkime įjunkite `ktls` ypatybę:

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

## Branduolio atleidimo būsena

`TlsStream::ktls_state()` nurodo, iki kurio etapo pasiekė šis ryšys; `is_ktls_offloaded()` yra lygiavertis `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: šiuo metu vis dar naudojamas naudotojo režimo TLS – kompiliacijoje nėra `ktls`, perdavimo sluoksnis negali gauti neapdoroto deskriptoriaus, branduolyje nėra `tls` modulio arba naudotojo režimo būsenos mašina vis dar turi neišspręstų įrašų;
- `CipherUnsupported`: suderintas šifravimo rinkinys neturi branduolio įrašų formato, todėl, net jei branduolys gali atleisti kitus rinkinius, ryšys lieka naudotojo režime;
- `Offloaded`: branduolys perima įrašų apsaugą, naudotojo režimo būsenos mašina jau atleista;
- `Failed`: raktų perdavimas jau atėmė naudotojo režimo būsenos mašiną, tačiau diegimas nepavyko, todėl nuo šiol ryšys sugeneruoja `ConnectionAborted` klaidą.

`hio_trait::Cap::ktls` apibūdina, kas „galima kompiliacijos ir aptikimo metu", o `KtlsState` – „iki kurio etapo faktiškai pasiekė šis srautas"; šių dviejų negalima painioti. `USER_TLS_SIZE` yra naudotojo režimo ryšio būsenos mašinos baitų dydžio viršutinė riba, o `user_tls_size` grąžina dabartinį šio srauto užimamą dydį; atleidus jis tampa 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ir `ktls_key_of_raw` atskleidžia rustls versijos, šifravimo rinkinio ir srauto raktų konvertavimą į kTLS reprezentaciją; jie naudojami tik diegimo parametrų, skirtų valdymo pusei, kūrimo metu.

rustls konfigūracijoje nustatę `alpn_protocols`, rankų suderinimas baigus galima užklausyti derimo rezultatą:

```rust
let proto = tls.alpn_protocol();
```

## Skaitymo ir rašymo skaidymas

Rankų suderinimas baigus galima suskaidyti `TlsStream` į dvi puses, kad skaitymas ir rašymas eigtųsi atskirai:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` priima tik vieną `FnOnce(S) -> (R, W)`, todėl TLS sluoksnis nepriklauso nuo konkretaus ligklidės tipo, bet kuri skaidanti perdavimą funkcija tinka.

Abi pusės dalijasi TLS būsena ir dviejų krypčių sūkneliais: šifruotų duomenų skaitymas užima tik skaitymo sūknelį, įrašų siuntimas – tik rašymo sūknelį, vienos pusės laukiant tinklo kita gali tęsti siuntimą. Kiekviena pusė teikia `is_ktls_offloaded`, `user_tls_size` ir `alpn_protocol`. Skaidžios ALPN atsako vieno baito kešas, `h2` ir `http/1.1` išorės protokoliai skaidant atliekami tik per `TlsStream`.

Štai pilnas paleidžiamas pavyzdys, atitinkantis `examples/tls_echo.rs`:

```rust
//! Per TLS klausytoją ir TLS klientą atkartojama vienos naudingosios apkrovos dalis.
//!
//! Programa vykdoma deterministinėje atminties aplinkoje: sertifikatas generuojamas proceso viduje, o abiejų pusių rankos dalybą
//! apskrieja vieno branduolio vykdytojas, todėl bet kurioje platformoje išspausdintas naudingosios apkrovos dydis yra vienodas.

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

/// Serverio vardas, nurodytas savarankiškai pasirašytame sertifikate.
const SERVER_NAME: &str = "localhost";

/// Baitų skaičius, kurį klientas siunčia ir tikisi gauti atgal.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Kliento ir serverio konfigūracijos, naudojant tą patį savarankiškai pasirašytą sertifikatą.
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
    // Serveris priima ryšį, perskaito vienos naudingosios apkrovos dalį ir atsiunčia ją nepakeistą.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klientas pirmas užverčia ryšį; iki tol atkartoti duomenys vis dar yra skaitomi.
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

    // Kliento užvėrimo pranešimas baigia serverio skaitymą, o prieš užverčiant ryšį serveris
    // išsiunčia savo užvėrimo pranešimą.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Išsamūs našumo vertinimo duomenys

${ ./bench/detail.md }
