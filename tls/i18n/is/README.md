# hio_tls

TLS-lagið hjá hio. Það stýrir beint álagslausu ástandsvélarskipulagi [rustls](https://docs.rs/rustls) og keyrir yfir hvaða `AsyncReadRentVec + AsyncWriteRentVec`-streymi sem er, án þess að halda fasti 16 KB móttöku- og sendingarbúf fyrir hverja tengingu.

Dulritaður texti er lesinn í blokk úr biðminnisbanka og afhentur rustls á staðnum til vinnslu; afkóðaði hreini textinn er skrifaður beint í biðminni kallandans. Blokk er skilað í bankann strax og henni er lokið. Aðgerðalausar keep-alive-tengingar halda engum biðminnisblokkum og stöðuvélin í notandarrými er um það bil 1,2 KB.

Eiginleikinn er ekki virkjaður sjálfgefið. Þegar `ktls` er virkjað á Linux eru sendi- og móttöku lyklarnir afhentir kjarnanum um leið og handshakið lýkur: skráarverndin flyst yfir í sokkinn, TLS-minnin í notendaham lækkar niður í 0 og senditæki án afritunar, svo sem `send_file`, geta beint beitt á dulkóðuðu tenginguna. `ktls_compiled()` tilkynnir á kompíleringartíma hvort núverandi smíði styðji þennan eiginleika og kannar ekki kjarnann.

## Afkastamælingar

${ ./bench.md }

## Helstu eiginleikar

- Biðminnislaus stöðuvél: tengingin heldur aðeins stöðu rustls og lyklatöflu, án tvöfalds færslubiðminnis sem getur stækkað.
- Engin minnisnotkun í hvíld: gluggi dulritaðs texta (`rx_buf`) og tímabundið geymdur hreinn texti (`PlainBuf`) eru tvær óháðar blokkir sem úthlutað er eftir þörfum. Hvorri um sig er skilað strax til `BufPool` þegar hún hefur verið tæmd eða er aðgerðalaus, og `live_block_cnt` fer aftur í 0. Gluggi dulritaðs texta byrjar á 4 KB og stækkar eftir þörfum.
- Skráarstigs streymlæsing og -skrift: Í einu lesturferli er ein skrá í senn; stór buffur skiptir sjálfkrafa skrift upp í margar skrár og sendir þær í einum hópi í einu kallinu, allt að 64 KB. Samantekna dulmálið er síðan skrifað sem eitt safnblokk með einu `write_all`-kalli, en óskipt texti sem eftir stendur úr litlum buffur er geymdur til næsta lestrar. Þegar geymslu glugginn verður einnig fullur eru skrár sem rustls hefur þegar afkóðað einnig haldið til næsta lestrar og bíða ekki eftir sendingu.
- Hrein hálf-lokun: `shutdown` á notandarrýmisleiðinni sendir fyrst `close_notify` og lokar síðan skrifstefnu undirliggjandi tengingar. Þegar hinn endinn lokar skilar lesaðgerð 0, en stytting veldur `UnexpectedEof`-villu.
- Kjarnalesting: undir `ktls`-eiginleiknum skilar flutningurinn `AsKtlsFd` greiningu á `ktls_supported()` og berri lýsingu; þegar höndun er lokið og engin afgangsgögn eru til staðar eru lykillnum afhentur drifforritinu sem `install_ktls`, og drifforritið setur kTLS upp. Ef flutningurinn eða kjarninn styður þetta ekki, heldur það óaðfinnanlega áfram í notendaham. Þessi crate er ekki beint háð `hio_linux_sys`.
- Bein miðlun og engin tenging: `TlsStream` miðlar `AsDriverSock`, og `hio_fs::send_file` getur skrifað beint á TLS-strauminn. Þessi crate er ekki beint háð hlé-hópskoðunarvirkjun; kallandinn getur við hlé náð undirliggjandi `TcpStream` og `TlsState` með `into_parts` / `from_parts` og felið þeim í `hio_tcp::idle::IdleTcpSet` til umsjoðar.
- ALPN-samningur: `alpn_protocol` skilar forritinu sem var valið við höndun; 16-stafa þétt geymsla innbyggir algeng forrit og sérsniðin forrit að hámarki 14 stafir, en of löng forrit fara sjálfkrafa yfir í smá-goymslu. `TlsStream`, `TlsSplit` og `TlsState` halda öllum gögnum eftir kjarnalestingu.
- Villugagnvörn: `TlsError::Io` ber beint `hio_trait::IoError`; tegund undirliggjandi villu og upprunalegur kóði glatast ekki við vörpun í `io::Error`, og umbreytingin krefst engins minnisbúnaðar.
- Fullt tveggja vegna sundurliðun: `into_split_with` skiptir tengingunni í `TlsReadHalf` og `TlsWriteHalf` samkvæmt lokka sem kallandinn veitir; báðir vísa til `TlsSplit<R, W>`, deila sömu TLS-stöðu, og hvers vegur hefur eina kjarnaslá, svo lestur og skrift geta farið samtímis. `TlsSplit` veitir `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`.

## Hegðun eftir aflögun á kjarna

Þegar færsluvörn hefur verið færð til kjarna þáttar notandarrýmið ekki lengur neinar TLS-færslur, sem veldur þremur munum á hegðuninni:

- Linux kTLS-leiðin greinir og tekur á móti 2-stafa TLS `close_notify`-viðvörun og breytir `EIO` vegna eðlilegrar lokunar frá mótaðila í EOF `Ok(0)` en heldur aðra raunverulega `EIO`. Aðrar óunnar stýriskrár (t.d. TLS 1.3 `NewSessionTicket`) eru enn sýndar sem `EIO`. Fjarlægð þjónn sem mótaðili les með venjuleg `recv`/`read` ætti að hafa `send_tls13_tickets = 0`.
- Kjarninn getur ekki sent `close_notify` af sjálfsdáðum, svo `shutdown` eftir aflögun framkvæmir aðeins TCP-hálf-lokun.
- KeyUpdate og sessiseðlasafn eru losuð ásamt ástandsvél í notendaham. Kjarninn afkóðar skrár; `KeyUpdate` og `NewSessionTicket` komast ekki aftur í notendaham, og kTLS hefur enga viðmót til að setja upp nýja lykla. Því fylgir fjarlægð tenging ekki `KeyUpdate` og fylgist ekki með leyndarmálsmörkum dulkóðunarstaks; langtímatengingar verða endurgerðar áður en mörkin eru náð eða halda áfram í notendaham-TLS.

## Skráruppbygging

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` og `KtlsState`. Skipt á ábyrgð í `connector.rs` (inngangur fyrir viðskiptavin og þjón), `state.rs` (ástandsvél og skrárgluggi), `record/` (dulkóðun/afkóðun skráa: `mod.rs` beinir, `decrypt.rs` afkóðar, `encrypt.rs` dulkóðar), `drive.rs` (flutningsdrifforrit), `rw.rs` (lestur- og skriftflutningur), `handshake.rs` (höndun, endurnýjun og lokun), `split.rs` (`TlsSplit` og lestur-/skrifhálft), `sni.rs` (aukandi ClientHello SNI-athugun og skiplaus greining), `ktls.rs` (kjarnalesting), `idle.rs` (`TlsState` og upp- og niðursetning).
- `src/ktls.rs`: Hrein Rust-umbreyting frá flutningslykli yfir í `KtlsKey`; fjarlesting og sokk-uppsetning tilheyra flutningssamningi `AsKtlsFd`. Þessi crate nefnir ekki vettvangspakka.
- `src/error.rs`: `TlsError` og vörpun í `io::Error`; `Io`-afbrigðið geymir `hio_trait::IoError` eins og það er.
- `examples/tls_echo.rs`: Fullkomin sýning á höndun, endurkasti og lokun; `examples/sni_resolver.rs` sýnir höndun þar sem SNI-greiningarafskall veitir stillingar.

## Notkun og viðmót

Viðskiptavinur notar `TlsConnector::connect`; þjónn notar `TlsAcceptor::accept`. Báðir taka á móti hvaða straumi sem er sem uppfyllir `TlsIo` og eru báðir klónanir. `Rc<BufPool>` sem er gefin við smíði útvegar glugga fyrir hvern straum og deilir sömu 1 Hz endurheimt og kjarnabúfa.

`TlsIo` jafngildir `AsyncReadRentVec + AsyncWriteRentVec` í venjulegri smíði; á Linux með `ktls` virkjuðu krefst hún einnig `AsKtlsFd`. `TlsStream::get_ref` lænar undirliggjandi flutning.

Notaðu `TlsAcceptor::accept_with_resolver` þegar vottorð breytast með SNI. Hún les fyrsta ClientHello inn í flokkaðan blokk, bíður eftir leitarafkalli með gagnaheitið sem viðskiptavinurinn gefur, og afhendir þá sama blokk handtakið, svo dulkóðuður texti er ekki lesinn tvisvar. Þegar afturkallið skilar `None` er tengingu lokað með `TlsError::NoCertificate`.

Eftirfarandi dæmi samsvarar `examples/sni_resolver.rs`:

```rust
//! Leitar að stillingum þjóns út frá SNI í hermdri TLS-tengingu.
//!
//! Vottorðið er búið til innan ferlisins, leitarafkallið sjá gagnaheitið sem viðskiptavinurinn gefur, og þjónurinn les eina greypiblökk
//! og loks tenginguna. Allt ferlið keyrir á ákveðinni minnisbakhlið.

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

/// Gagnaheiti þjónsins sem sjálfundirritaða vottorðið ber.
const SERVER_NAME: &str = "tenant.example.com";

/// Bítar sem viðskiptavinurinn sendir.
const PAYLOAD: &[u8] = b"ping";

/// Stillir viðskiptavin- og þjónstillingar sem búa til sama sjálfundirritaða vottorð.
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

`parse_client_hello_sni` býður sama sneiðaskiljara til endurnýtingar í `CRYPTO`-streymi QUIC: sendu inn handtaksþátta ClientHello (án eins bíta tegundar og þriggja bíta lengdar) og lesðu fyrsta DNS-nafnið.

Goðsöfnunarstefna er ábyrgð kallands, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) býður upp á goðsöfnun vottorða á einum kjarna ofan á þessum tengipunkti.

Til að virkja aflögun á kjarna skal fyrst virkja lyklaultdrátt og síðan `ktls`-eiginleikann í Linux-byggingunni:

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

## Ástand kjarnalosunar

`TlsStream::ktls_state()` sýnir hversu langt þessi tenging hefur komist, `is_ktls_offloaded()` jafngildir `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: Hluti af notendaham-TLS — `ktls` er ekki í smíð, flutningur fái ekki beran lýsingarvísir, kjarninn hafi ekki `tls`-einingu, eða stöðuvélin í notendaham hafi enn skrár sem ekki hafa verið tæmdar;
- `CipherUnsupported`: Samkomulagið um dulkóðunarpakka hefur enga skráningarsniðmát í kjarna; jafnvel þótt kjarninn geti losað aðra pakka heldur tengingin áfram í notendaham;
- `Offloaded`: Kjarninn hefur tekið við verndun skráninga, stöðuvélin í notendaham hefur verið losuð;
- `Failed`: Lyklaskiptin hafa tekið stöðuvélina úr notendaham en uppsetning mistókst; tengingin skilar frá þessu skyni villunni `ConnectionAborted`.

`hio_trait::Cap::ktls` lýsir því „hvað er tiltækt á þýðingartíma og uppgötvunartíma“, en `KtlsState` lýsir því „hversu langt þetta streymi hefur í reynd komist“ — ekki skal rugla þessu tvennu saman. `USER_TLS_SIZE` er hámarkið í bítum fyrir stöðuvél notendaham-tengingar, `user_tls_size` skilar núverandi notkun þess streymis; eftir losun er gildið 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` og `ktls_key_of_raw` birta umbreytingu úr rustls-útgáfu, dulkóðunarpakka og umferðarlykli yfir á kTLS-framsetningu; þau eru aðeins notuð við smíð á uppsetningargögnum fyrir drifhliðina.

Þegar `alpn_protocols` hefur verið stillt í rustls-stillingunum er hægt að spyrja um niðurstöðu samningaviðræðnanna um leið og handabandi er lokið:

```rust
let proto = tls.alpn_protocol();
```

## Skipting lesturs og skrifunar

Eftir handaband er hægt að skipta `TlsStream` í tvo hluta svo les og skrif geti hvort fyrir sig haldið áfram:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tekur aðeins við einni `FnOnce(S) -> (R, W)`, þannig að TLS-lagið er ekki háð tiltekinni sökkulgerð og hægt er að nota hvaða lokun sem er sem getur skipt flutningnum upp.

Helmingarnir deila TLS-stöðu og einkjarnahliðum fyrir báðar stefnur: les dulritaðs texta nýtir aðeins leshliðið, sending færslna nýtir aðeins skrifhliðið og annar endinn getur enn sent á meðan hinn bíður nets. Hvor helmingur býður upp á `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`. Eftir skiptingu er ALPN svarað úr eins bæta skyndiminni, en aðrar samskiptareglur en `h2` og `http/1.1` eru aðeins tilkynntar af `TlsStream` fyrir skiptingu.

Hér á eftir er heildstætt keyranlegt dæmi sem samsvarar `examples/tls_echo.rs`:

```rust
//! Endurspeglar greypiblökk með TLS-hlustunaraðila og TLS-viðskiptavini.
//!
//! Forritið keyrir á ákveðinni minnisbakhlið: vottorðið er búið til innan ferlisins, handtak beggja aðila er knúið af einkjarna
//! umferð með endurtekinni köllun, svo prentuð lengd greypiblokksins er sú sama á öllum vettvöngum.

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

/// Gagnaheiti þjónsins sem sjálfundirritaða vottorðið ber.
const SERVER_NAME: &str = "localhost";

/// Fjöldi bíta sem viðskiptavinurinn sendir og bíður eftir endurspeglingu.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Stillir viðskiptavin- og þjónstillingar sem búa til sama sjálfundirritaða vottorð.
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
    // Þjónurinn tekur við einni tengingu, les eina greypiblökk og sendir hana aftur óbreytta.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Viðskiptavinurinn loksir fyrst; áður en það gerist eru endurspegluðu gögnin enn lesanleg.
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

    // Lokunartilkynning viðskiptavinarins lýkur lesturi þjónsins; þjónurinn áður en flutningurinn lokast
    // sendir sína eigin lokunartilkynningu.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Ítarleg afkastamæling

${ ./bench/detail.md }
