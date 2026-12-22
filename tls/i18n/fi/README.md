# hio_tls

hion TLS-kerros. Se ohjaa suoraan [rustls](https://docs.rs/rustls) -kirjaston puskuroimatonta tilakoneita ja toimii millä tahansa `AsyncReadRentVec + AsyncWriteRentVec` -virralla, joten jokaiselle yhteydelle ei enää varata pysyvää 16 kt:n lähetys- ja vastaanottopuskuria.

Kun salattu data luetaan puhvellipoolin lohkoon, se annetaan siirtäen rustls:n käsittelyyn; salauksen purkama avainteksti kirjoitetaan suoraan kutsujan puhveliin. Lohko palautetaan pooliin heti, kun se on täynnä. Tyhjällä olevat keep-alive-yhteydet eivät vie yhtään puhvelilohkoa; käyttötason tilakone on noin 1,2 kt.

Ominaisuus ei ole oletusarvoisesti käytössä. Kun `ktls` otetaan käyttöön Linuxissa, lähetys- ja vastaanottoavaimet luovutetaan ytimelle heti käsittelyn valmistuttua: tietueiden suojaus siirtyy pistorasiaan, TLS:n käyttäjätilamuisti pienenee nollaan, ja esimerkiksi `send_file` -tyyppiset nollakopiointilähettimet voivat toimia suoraan salatussa yhteydessä. `ktls_compiled()` ilmoittaa käännösaikana, tukeeko kyseinen koontiversio tätä ominaisuutta, eikä se tarkista ydintä.

## Suorituskykyarvio

${ ./bench.md }

## Keskeiset ominaisuudet

- Puhveliton tilakone: yhteys säilyttää ainoastaan rustls:n tilan ja räydätaulun – skaalautuvaa tallennusdubluupuhevelliä ei ole.
- Nollakustannus tyhjällä: salattu ikkuna (`rx_buf`) ja väliaikainen avainteksti (`PlainBuf`) ovat kaksi erillistä tarpeen mukaan varattavaa lohkoa. Kumpi tahansa palautetaan heti `BufPool`-pooliin, kun se on tyhjennetty tai tyhjillään, jolloin `live_block_cnt` palaa nollaan; salattu ikkuna kasvaa tarpeen mukaan 4 kt:stä alkaen.
- Tietuekohtainen suoratoistoluku ja -kirjoitus: yhdellä lukukerralla käsitellään yksi tietue. Suurten puskureiden kirjoitukset jaetaan automaattisesti useiksi tietueiksi ja lähetetään yhdellä kutsumiskerralla erissä, enintään 64 kt:n erissä. Yhdistetty salattu teksti kirjoitetaan yhdellä `write_all` -kutsulla yhtenä puskurialueena, ja pienen puskurin jäljelle jäävä salaamaton teksti säilytetään seuraavaan lukukertaan. Kun myös väliaikainen säilytysikkuna täyttyy, rustlsin jo purkamat tietueet jäävät odottamaan seuraavaa lukukertaa eivätkä sen sijaan odota lähetystä.
- Puhtaat puolikasulkemiset: käyttötason polun `shutdown` lähettää ensin `close_notify`:n ja sulkee sitten perustason kirjoitussuunnan; kun vastapuoli sulkee yhteyden, luku palauttaa 0, ja katkeama palauttaa virheen `UnexpectedEof`.
- Ytimen offload: `ktls`-ominaisuudessa siirron `AsKtlsFd` raportoi `ktls_supported()`-funktion ja raa'an tiedostokuvauksen; kun kättely on valmis eikä jäännösdataa ole, avain luovutetaan ajurin `install_ktls`-toiminnolle, ja ajuri asentaa kTLS:n. Jos siirto tai ydin ei tue tätä, pysytään saumattomasti käyttäjätilassa. Tämä crate ei riipu suoraan `hio_linux_sys`-cratesta.
- Läpivienti ja nollakytkentä: `TlsStream` välittää `AsDriverSock`:in, ja `hio_fs::send_file` voidaan kirjoittaa suoraan TLS-virtaan; tämä crate ei kytkeydy suoraan idle-eräkuunteluominaisuuteen, ja kutsuja voi joutokäynnin aikana hakea `into_parts` / `from_parts` -toimintojen kautta taustalla olevan `TcpStream`:in ja `TlsState`:n ja antaa ne `hio_tcp::idle::IdleTcpSet`:in hallinnoitavaksi.
- ALPN-neuvottelu: `alpn_protocol` palauttaa kättelyssä valitun sovellusprotokollan; 16 tavun kompaktiin tallennukseen sisällytetään yleiset ja enintään 14 tavun pituiset mukautetut protokollat, ja ylipitkät protokollat siirtyvät automaattisesti thin box -tallennukseen; `TlsStream`, `TlsSplit` ja `TlsState` säilyvät täydellisesti myös ytimen offloadin jälkeen.
- Virheiden tarkka säilyminen: `TlsError::Io` sisältää suoraan `hio_trait::IoError` -tyypin; alustason virhetyyppi ja alkuperäinen koodi eivät katoa, kun ne käännetään `io::Error` -tyypiksi, eikä muunnos allokoi.
- Täysdupleksijako: `into_split_with` jakaa yhteyden `TlsReadHalf`- ja `TlsWriteHalf`-osiin kutsujan tarjoaman sulkeuman avulla; molemmat viittaavat `TlsSplit<R, W>` -tyyppiin ja jakavat saman TLS-tilan, kummallakin suunnalla on oma yhden ytimen porttinsa, ja lukeminen ja kirjoittaminen voivat edetä samanaikaisesti. `TlsSplit` tarjoaa `is_ktls_offloaded`, `user_tls_size` ja `alpn_protocol`.

## Semantiikka ytimen offloadin jälkeen

Kun tallennussuojaus on luovutettu ytimelle, käyttötaso ei enää jäsennä TLS-tallennuksia, minkä vuoksi syntyy kolme eroa:

- Linuxin kTLS-reitti tunnistaa ja kuluttaa 2 tavun TLS `close_notify` -hälytyksen, kääntää vastapuolen normaalin sulkemisen tuottaman `EIO`-virheen siististi EOF:ksi `Ok(0)` ja säilyttää muut todelliset `EIO`-virheet; muut käsittelemättömät ohjaustietueet (kuten TLS 1.3 `NewSessionTicket`) paljastuvat edelleen `EIO`-virheenä, ja jos puretun palvelinyhteyden vastapuoli lukee tavallisilla `recv`/`read`-kutsuilla, `send_tls13_tickets = 0` on asetettava.
- Ydin ei voi aktiivisesti lähettää `close_notify`:ä; offloadatun `shutdown`:n tekemä toiminta on yksinomaan TCP-puolisulke.
- `KeyUpdate` ja istuntolippuvälimuisti vapautetaan käyttäjätilan tilakoneen mukana. Ydin salaa tietueet, `KeyUpdate` ja `NewSessionTicket` eivät palaa käyttäjätilaan, eikä kTLS:ssa ole rajapintaa uusien avainten asentamiseen, joten purettu yhteys ei seuraa `KeyUpdate`-päivityksiä eikä seuraa salausparien luottamuksellisuuden ylärajaa; pitkäikäiset yhteydet on rakennettava uudelleen ennen rajan saavuttamista tai pidettävä käyttäjätilan TLS:ssä.

## Tiedostorakenne

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ja `KtlsState`. Vastuiden mukaan jaettu tiedostoihin: `connector.rs` (asiakas- ja palvelinpäätepisteet), `state.rs` (tilakone ja tietueikkuna), `record/` (tietueiden salaus ja salauksen purku: `mod.rs` jakelu, `decrypt.rs` salauksen purku, `encrypt.rs` salaus), `drive.rs` (siirtoajuri), `rw.rs` (luku- ja kirjoitussiirto), `handshake.rs` (kättely, päivitys ja sulkeminen), `split.rs` (`TlsSplit` sekä luku- ja kirjoituspuolikkaat), `sni.rs` (inkrementaalinen ClientHello SNI -nuuskinta ja viipalejäsennin), `ktls.rs` (ytimen offload), `idle.rs` (`TlsState` sekä purku- ja kokoamispisteet).
- `src/ktls.rs`: Puhtaasti Rustissa toteutettu muunnos liikennesalausavaimesta `KtlsKey`-avaimeen; offload-tunnistus ja pistokkeen asennus kuuluvat `AsKtlsFd`-siirtosopimukseen, eikä tämä crate nimeä alustapaketteja.
- `src/error.rs`: `TlsError` ja sen kartoitus `io::Error`-virheeseen; `Io`-variantti säilyttää `hio_trait::IoError`-virheen sellaisenaan.
- `examples/tls_echo.rs`: Täydellinen esittely kättelystä, kaiku-toiminnosta ja sulkemisesta; `examples/sni_resolver.rs` esittelee kättelyn, jonka konfiguraation tarjoaa SNI-tunnistuksen takaisinsoitto.

## Käyttö ja rajapinnat

Asiakas käyttää `TlsConnector::connect`-metodia ja palvelin `TlsAcceptor::accept`-metodia. Molemmat ottavat vastaan minkä tahansa `TlsIo`-rajapinnan toteuttavan virtauksen ja ovat kloonattavissa; konstruktorille annettu `Rc<BufPool>` tarjoaa jokaiselle virtaukselle ikkunan ja jakaa ydinpuskurien kanssa saman 1 Hz:n kierrätysmekanismin.

`TlsIo` vastaa tavallisessa koontiversiossa `AsyncReadRentVec + AsyncWriteRentVec`-yhdistelmää; Linuxissa ja `ktls`-ominaisuuden ollessa käytössä se edellyttää lisäksi `AsKtlsFd`-rajapintaa. `TlsStream::get_ref` lainaa alustana olevan siirron.

Kun sertifikaatti vaihtuu SNI:n perusteella, käytä `TlsAcceptor::accept_with_resolver`. Se lukee ensimmäisen ClientHello-tervehdyksen poolatulle loholle, odottaa nimeämispalautussoittoa asiakkaan antaman isännänimen perusteella ja antaa sitten saman lohkon käsittelyprosessille, jolloin salattua dataa ei lukea uudelleen. Jos palautussoitto palauttaa `None`, yhteys päätetään virheellä `TlsError::NoCertificate`.

Seuraava esimerkki vastaa tiedostoa `examples/sni_resolver.rs`:

```rust
//! Hakee palvelimen määrityksen simuloitun TLS-yhteyden SNI-tietojen perusteella.
//!
//! Sertifikaatti luodaan prosessin sisällä, ja nimeämispalautussoitto näkee asiakkaan antaman isännänimen. Palvelin lukee yhden hyötykuorman
//! ja sulkee yhteyden. Koko prosessi suoritetaan deterministisessä muistipohjassa.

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

/// Itse allekirjoitetun sertifikaatin sisältämä palvelimen nimi.
const SERVER_NAME: &str = "tenant.example.com";

/// Asiakkaan lähettämät tavut.
const PAYLOAD: &[u8] = b"ping";

/// Saman itse allekirjoitetun sertifikaatin asiakas- ja palvelinkonfiguraatioiden luonti.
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

`parse_client_hello_sni` paljastaa saman viiltoanalysoijan QUIC:n `CRYPTO`-virran uudelleenkäyttöön: sille syötetään ClientHello-tervehdyksen käsittelytieto (ilman yhden tavun tyyppiä ja kolmen tavun pituutta), ja siitä luetaan ensimmäinen DNS-nimi.

Välimuististrategiasta vastaa kutsujapuoli. [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) tarjoaa tämän koukun päällä yhden ytimen sertifikaattivälimuistin.

Ytimen offloadin käyttöönottoon ota ensin räydänoito käyttöön, ja sitten ota `ktls`-ominaisuus käyttöön Linux-kompilaatiossa:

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

## Ytimen purkamisen tila

`TlsStream::ktls_state()` kertoo, missä vaiheessa tämä yhteys on. `is_ktls_offloaded()` vastaa ehtoa `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: Yhteys käyttää edelleen käyttäjätilan TLS:ää. Koostamisessa ei ole `ktls`-ominaisuutta, siirrossa ei saada paljaasta kuvaketta, ytimessä ei ole `tls`-moduulia tai käyttäjätilan tilakoneella on vielä tyhjentämättömiä merkintöjä;
- `CipherUnsupported`: Sovitun salauspaketin ytimen merkintämuotoa ei ole. Vaikka ydin pystyisi purkamaan muita salauspaketteja, yhteys jää käyttäjätilaan;
- `Offloaded`: Ydin on ottanut merkintöjen suojauksen haltuunsa, ja käyttäjätilan tilakone on vapautettu;
- `Failed`: Avainten luovutus on jo vienyt käyttäjätilan tilakoneen, mutta asennus epäonnistui. Tämän jälkeen yhteys ilmoittaa virheenä `ConnectionAborted`.

`hio_trait::Cap::ktls` kuvaa "käännös- ja havaintoajankohdan saatavuutta", kun taas `KtlsState` kuvaa "missä vaiheessa tämä virta on tosiasiallisesti edennyt". Älä sekoita niitä. `USER_TLS_SIZE` määrittää käyttäjätilan TLS-tilakoneen enimmäiskoon byteina, ja `user_tls_size` palauttaa virran nykyisen käytön; purkamisen jälkeen arvo on 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ja `ktls_key_of_raw` paljastavat rustls-version, salauspaketin ja liikenteen avainten muunnokset kTLS:n esitykseen. Niitä käytetään ainoastaan asennusparametreja luotaessa ajurin puolella.

Kun `alpn_protocols` on määritetty rustls:n asetukseen, neuvottelutulosta voidaan kysyä heti, kun käpistely on valmis:

```rust
let proto = tls.alpn_protocol();
```

## Lukemisen ja kirjoituksen jako

Käpistyksen jälkeen `TlsStream` voi jakaa kahden puoliksi, jotta luku ja kirjoitus voivat etennä toisistaan riippumatta:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` hyväksyy vain yhden `FnOnce(S) -> (R, W)`-sulkusarkkeen, joten TLS-kerros ei riipu tietystä sokkelityypistä – mikä tahansa siirron jakava sulkusarkki käy.

Molemmat puolet jakavat TLS-tilan sekä molempien suuntien yksiydyslukot: salatun datan lukeminen vie vain lukulukon, tallennusten lähettäminen vain kirjoituslukon, ja toinen puoli voi edelleen lähettää, vaikka toinen odottaa verkkoa. Kumpikin puoli tarjoaa menetelmät `is_ktls_offloaded`, `user_tls_size` ja `alpn_protocol`. Jokaista ALPN:ia vastaa yhden byteen välimuisti; muut protokollat kuin `h2` ja `http/1.1` raportoidaan vain `TlsStream`:n kautta ennen jakoa.

Seuraava täysin suoritettava esimerkki vastaa tiedostoa `examples/tls_echo.rs`:

```rust
//! Kaikuttaa hyötykuorman TLS-kuuntelijan ja TLS-asiakkaan välityksellä.
//!
//! Ohjelma toimii deterministisessä muistipohjassa: sertifikaatti luodaan prosessin sisällä, ja molempien osapuolten käsittelyprosessit etenevät yhden ytimen suorittimen
//! kyselytapahtumien avulla, joten tulostettu hyötykuorman pituus on sama kaikilla alustoilla.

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

/// Itse allekirjoitetun sertifikaatin sisältämä palvelimen nimi.
const SERVER_NAME: &str = "localhost";

/// Asiakkaan lähettämien ja odottamiensa takaisin saatavien tavujen määrä.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Saman itse allekirjoitetun sertifikaatin asiakas- ja palvelinkonfiguraatioiden luonti.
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
    // Palvelin hyväksyy yhteyden, lukee yhden hyötykuorman ja kaikuttaa sen ennallaan.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Asiakas sulkee yhteyden ensin; ennen sitä kaikutettu data on edelleen luettavissa.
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

    // Asiakkaan sulkemisilmoitus päättää palvelimen lukemisen, ja palvelin
    // lähettää oman sulkemisilmoituksensa ennen siirron sulkemista.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Suorituskykyarvioinnin yksityiskohdat

${ ./bench/detail.md }
