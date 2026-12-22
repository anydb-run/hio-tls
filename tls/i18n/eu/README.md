# hio_tls

hio-ren TLS geruza. Zuzenean gidatzen du [rustls](https://docs.rs/rustls)-en txandagailu estatiko buferrik gabea, edozein `AsyncReadRentVec + AsyncWriteRentVec` fluxuren gainean dabil, eta konekzio bakoitzerako 16 KB-ko iraunkorrako bidalketa- eta jasotze-buferrik ez du gehiago mantentzen.

Testu zifratua buffer-pool bateko bloke batean irakurtzen da, eta rustls-ek bertan prozesatzen du; deszifratutako testu arrunta deitzailearen bufferrean zuzenean idazten da, eta blokea agortu bezain laster pool-era itzultzen da. Inaktibo dauden keep-alive konexioek ez dute buffer-blokerik okupatzen, eta erabiltzaile-espazioko egoera-makinak 1,2 KB inguru hartzen ditu.

Lehenetsiz, ezaugarria ez dago aktibatuta. Linuxen `ktls` aktibatzean, eskualdia amaitu bezain laster bidalketa- eta jasotze-gakoak nukleari ematen zaizkio: erregistroen babesa soketara lekualdatzen da, erabiltzaile-eremuko TLS memoria 0ra jaisten da, eta `send_file` bezalako zero-kopia bidalketariak zuzenean erabil daitezke dagoeneko zifratutako konekzioetan. `ktls_compiled()` konpilazio-unean jakinarazten du egungo konfigurazioak aukera hori duen ala ez, nuklearra detektatu gabe.

## Errendimendu-ebaluazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Bufferrarik gabeko egoera-makina: konexioek rustls-en egoera eta gako-taula baino ez dute mantentzen, eta ez dute hazi daitezkeen erregistro-buffer bikoitzik.
- Inaktibitatean okupazio nulua: testu zifratuaren leihoa (`rx_buf`) eta aldi baterako gordetako testu arrunta (`PlainBuf`) beharren arabera eskatzen diren bi bloke independente dira; bakoitza husten denean edo inaktibo dagoenean berehala itzultzen da `BufPool`-era, eta `live_block_cnt` 0ra itzultzen da; testu zifratuaren leihoa 4 KB-tik abiatzen da eta beharren arabera handitzen da.
- Erregistro-mailako fluxu-irakurketa-idazketa: irakurketa bakoitzean erregistro bat prozesatzen da; tamaina handiko bufferreko idazketak automatikoki hainbat erregistrotan banatzen dira, eta deialdi bakar batean gehienez 64 KB bidaltzen dira multzoka. Multzokatutako testu zifratua pool-bloke bakartzat idazten da `write_all` behin bakarrik erabiliz; tamaina txikiko bufferreko testu argi geratzen dena hurrengo irakurketara gorde daiteke. Gordeleku-leihoa ere betetzen denean, rustls-ek dagoeneko deskifratutako erregistroak ere hurrengo irakurketarako geratzen dira, eta ez dira transmisioaren zain geratzen.
- Erdi-itxiera garbia: erabiltzaile-espazioko bidearen `shutdown`-ek `close_notify` bidaltzen du lehenengo, eta gero azpiko idazketa-norabidea itxi; aurkako aldeak itxi ondoren, irakurketak 0 itzultzen du, eta transmisioa mozten bada `UnexpectedEof` errorea ematen du.
- Nuklearreko deskarga: `ktls` ezaugarriarekin, transmititzen duen `AsKtlsFd`-k `ktls_supported()` eta deskriptore biluzia jakinarazten ditu; eskualdia amaitu eta datu geratzen ez denean, gakoa gidariaren `install_ktls`-ri ematen zaio, eta gidariak kTLS instalatzen du. Transmisioak edo nukleoak ez badu onartzen, arazorik gabe geratzen da erabiltzaile-eremuan. Crate honek ez du zuzenean `hio_linux_sys`-en mende.
- Transparentzia eta lotura zero: `TlsStream`-ek `AsDriverSock`-a aurrera transmititzen du, eta `hio_fs::send_file` zuzenean idatz daiteke TLS fluxu batean; crate honek ez du zuzenean lotzen inaktibotasuneko taldekako entzutearen ezaugarriarekin. Deitzaileak, inaktibotasunean, `into_parts` / `from_parts` bidez berreskuratu ditzake beheko `TcpStream` eta `TlsState`, eta `hio_tcp::idle::IdleTcpSet`-i eman diezaizkio kudeatzeko.
- ALPN negoziaketa: `alpn_protocol`-ek eskualdian hautatutako aplikazio-protokoloa itzultzen du; 16 byteko biltegiratze trinko eta integratuan gordetzen ditu ohiko protokoloak eta gehienez 14 byteko protokolo pertsonalizatuak, eta protokolo luzeegiak automatikoki itzultzen ditu biltegiratme mehe batera; `TlsStream`, `TlsSplit` eta `TlsState` osorik geratzen dira nuklearreko deskarga egin ondoren.
- Erroz-prentsa: `TlsError::Io`-k zuzenean darama `hio_trait::IoError`; beheko erroreen motak eta jatorrizko kodeak ez dira galdu `io::Error`-ra mapeatzean, eta bihurketa horrek ez du memoria esleitzen.
- Bi noranzkoko banaketa: `into_split_with`-ek konekzioa `TlsReadHalf` eta `TlsWriteHalf`-etan banatzen du, deitzaileak emandako ixapen baten arabera; biak dereferentziatzean `TlsSplit<R, W>`-ra iristen dira, TLS egoera bera partekatuz, noranzko bakoitzak nukleo bakarreko atalase bat duela, eta irakurketa eta idazketa aldi berean aurrera egin dezakete. `TlsSplit`-ek `is_ktls_offloaded`, `user_tls_size` eta `alpn_protocol` eskaintzen ditu.

## Kernelera deskargatu ondorengo semantika

Erregistro-babesa kernelari eman ondoren, erabiltzaile-espazioak ez du TLS erregistorik gehiago analizatzen, eta ondorioz hiru desberdintasun daude:

- Linux kTLS bideak 2 byteko TLS `close_notify` alerta detektatu eta kontsumitzen du; urruneko aldearen itxiera normalak sortutako `EIO` garbi bat EOF `Ok(0)`-ra bideratzen du, eta gainerako `EIO` benetakoak gordetzen ditu. Prozesatu gabeko kontrol-erregistroek (adibidez, TLS 1.3 `NewSessionTicket`-ek) `EIO` bidez jarraitzen dute agerian. Deskargatu ondoren, zerbitzariak, urruneko aldeak `recv`/`read` arruntak erabiltzen baditu, `send_tls13_tickets = 0` ezarri behar du.
- Kernelak ezin du bere kabuz `close_notify` bidali, eta deskargatu ondorengo `shutdown`-ek TCP erdi-itxiera baino ez du egiten.
- `KeyUpdate` eta saio-txartelen cachea erabiltzaile-eremuko txandagailu estatikoarekin batera askatzen dira. Nukleoak erregistroak deszifratzen ditu; `KeyUpdate` eta `NewSessionTicket` ez dira erabiltzaile-eremura itzultzen, eta kTLS-k ez du gakoa berria instalatzeko interfazik. Horregatik, deskargatu ondorengo konekzioek ez dute `KeyUpdate`-a jarraitzen, ezta zifra-suitearen sekretutasun-muga ere; konekzio luzeek berregin behar dute muga iritsi aurretik, edo erabiltzaile-eremuko TLSan gorde.

## Fitxategien antolamendua

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` eta `KtlsState`. Erantzukizunen arabera banatuta: `connector.rs` (bezeroaren eta zerbitzariaren sarrerak), `state.rs` (txandagailu estatikoa eta erregistro-leihoa), `record/` (erregistroen zifratzea eta deszifratzea: `mod.rs`-k banatzen du, `decrypt.rs`-k deszifratzen du eta `encrypt.rs`-k zifratzen du), `drive.rs` (transmisio-gidaria), `rw.rs` (irakurketa- eta idazketa-transmisioa), `handshake.rs` (eskualdia, freskatzea eta itxiera), `split.rs` (`TlsSplit` eta irakurketa- eta idazketa-erdiak), `sni.rs` (ClientHello SNIaren detekzio handitua eta zatiketa-analizatzailea), `ktls.rs` (nuklearreko deskarga) eta `idle.rs` (`TlsState` eta deskonposizio-sarrerak).
- `src/ktls.rs`: trafiko-gakoetatik `KtlsKey`-ra bihurtzeko Rust hutseko kodea; deskargaren detekzioa eta soketaren instalazioa `AsKtlsFd` transmisio-kontratuaren barruan daude, eta crate honek ez du plataforma-paketerik izendatzen.
- `src/error.rs`: `TlsError` eta `io::Error`-ra egindako mapeatzea; `Io` barianteak `hio_trait::IoError` jatorrizko moduan gordetzen du.
- `examples/tls_echo.rs`: eskualdia, itzulketa eta itxiera erakusten dituen adibide osoa; `examples/sni_resolver.rs`: SNIaren bidezko bilaketa-erantzunak konfigurazioa ematen duen eskualdia erakusten du.

## Erabilera eta interfazeak

Bezeroek `TlsConnector::connect` erabiltzen dute, eta zerbitzariek `TlsAcceptor::accept`. Biak `TlsIo` inplementatzen duen edozein fluxu onartzen dute, eta biak klon daitezke; eraikuntzan emandako `Rc<BufPool>`-k fluxu bakoitzaren leihoa eskaintzen du, eta bufer nagusiarekin batera 1 Hz-ko birziklatze-sistema bera partekatzen du.

`TlsIo` konfigurazio arruntean `AsyncReadRentVec + AsyncWriteRentVec`-ren parekoa da; Linuxen eta `ktls` aktibatuta dagoenean, gainera `AsKtlsFd` behar da. `TlsStream::get_ref`-ek beheko transmisioa maileguan hartzen du.

Ziurtagiriak SNI-rekin aldatzen direnean, `TlsAcceptor::accept_with_resolver` erabili behar da. Lehen ClientHelloa bloke pool batean irakurtzen du, bezeroak emandako ostalari-izena erabiliz deskonposizioaren itzuleraren zain geratzen da, eta bloke bera eskulangintzari eskuratzen dio; horrela, ez du zifratutako testua berriz irakurri behar. Itzulerak `None` itzultzen duenean, konexioa `TlsError::NoCertificate`-rekin amaitzen da.

Hurrengo adibidea `examples/sni_resolver.rs`-ri dagokio:

```rust
//! TLS konexio simulatu baten SNI baten arabera zerbitzariaren konfigurazioa deskonposatzea.
//!
//! Ziurtagiria prozesu barruan sortzen da; deskonposizioaren itzulerak bezeroak emandako ostalari-izena ikus dezake, eta zerbitzariak karga erabilgarri baten zatia irakurri ondoren
//! konexioa ixten du. Prozesu osoa memoria atzealde deterministan exekutatzen da.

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

/// Ziurtagiri autositatuek daramaten zerbitzariaren izena.
const SERVER_NAME: &str = "tenant.example.com";

/// Bezeroak bidalitako byteak.
const PAYLOAD: &[u8] = b"ping";

/// Ziurtagiri autositatu bera erabiltzen duten bezeroaren eta zerbitzariaren konfigurazioak sortzea.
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

`parse_client_hello_sni`-k slice-deskonposatzaile bera eskaintzen du, QUICeko `CRYPTO` fluxuek berrerabili dezaten: ClientHelloaren eskulangintza-gorputza ematen zaio (byte batez mota adierazten duena eta hiru bytez luzera adierazten duena kenduta), eta lehen DNS izena irakurtzen du.

Kuxaketa-estrategia deitzailearen erantzukizuna da; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) moduluek nukleo bakarreko ziurtagiri-kuxaketa eskaintzen dute ataka honen gainean.

Kernel-deskarga gaitzeko, gaitu gakoen erauzketa lehenengo, eta gero gaitu `ktls` eginbidea Linuxerako eraikuntzetan:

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

## Kernel-eko deskarga-egoerak

`TlsStream::ktls_state()`-k adierazten du konexio honek zein urratsetara iritsi den; `is_ktls_offloaded()`-ren baliokidea da `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: oraindik erabiltzaile-egoerako TLS da; konfigurazioan `ktls` ez dago, transmisioak ezin du deskriptore biluzirik lortu, kernelak ez du `tls` modulurik, edo erabiltzaile-egoerako mausinariak oraindik kudeatu gabeko erregistroak dauzka;
- `CipherUnsupported`: negoziatutako zifratze-konbinazioak ez du kernelerako erregistro-formaturik; kernelak beste konbinazio batzuk deskarga ahal baditu ere, erabiltzaile-egoeran geratzen da;
- `Offloaded`: kernelak erregistroen babesa bere gain hartu du, eta erabiltzaile-egoerako mausinariak askatu egin da;
- `Failed`: giltza-transferentziak erabiltzaile-egoerako mausinariak kendu ditu, baina instalazioak huts egin du; konexioak, hortik aurrera, `ConnectionAborted` errorea emango du.

`hio_trait::Cap::ktls`-k "konpilazio- eta detekzio-denboran erabilgarri dagoela" deskribatzen du; `KtlsState`-k, berriz, "fluxu honek benetan iritsi den urratsa" deskribatzen du. Ez nahasi biak. `USER_TLS_SIZE` erabiltzaile-egoerako konexio-mausinari baten byte-muga da; `user_tls_size`-k fluxuak une jakin hartan okupatzen dituen byteak itzultzen ditu, eta deskarga ondoren 0 balioa du.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` eta `ktls_key_of_raw` rustls-en bertsioa, zifratze-konbinazioa eta trafiko-giltzak kTLSen adierazpenetara bihurtzeko modua eskaintzen dute; haiek instalazio-parametroen al

rustls-en konfigurazioan `alpn_protocols` ezarri ondoren, negoziazioaren emaitza kontsulta daiteke esku-ematea amaitu bezain laster:

```rust
let proto = tls.alpn_protocol();
```

## Irakurketa eta idazketa banatzea

Esku-ematea amaitu ondoren, `TlsStream` bi erditan bana daiteke, irakurketa eta idazketa independenteki aurrera eramateko:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with`-ek `FnOnce(S) -> (R, W)` bat baino ez du onartzen; horregatik, TLS geruza ez dago socket mota jakin baten mende, eta garraioa bana dezakeen edozein itxierak balio du.

Bi erdiek TLS egoera eta bi norabideetako nukleo bakarreko ateak partekatzen dituzte: testu zifratua irakurtzeak irakurketa-atea baino ez du okupatzen, eta erregistroak bidaltzeak idazketa-atea; alde batek sarea itxaroten duen bitartean, besteak bidaltzen jarrai dezake. Erdi bakoitzak `is_ktls_offloaded`, `user_tls_size` eta `alpn_protocol` eskaintzen ditu. Banatu ondoren, ALPN byte bateko cache batetik erantzuten da, eta `h2` eta `http/1.1` ez diren protokoloak banatu aurretik `TlsStream`-ek baino ez ditu jakinarazten.

Hona hemen `examples/tls_echo.rs` fitxategiari dagokion adibide oso eta exekutagarria:

```rust
//! TLS entzule baten eta TLS bezero baten bidez karga bat itzultzen da.
//!
//! Programa memoria-ateko deterministan exekutatzen da: ziurtagiriak prozesuaren barruan sortzen dira, eta bi muturretako eskukadak nukleo bakarreko exekutzaile batek
//! polling bidez aurreratzen direnez, inprimatutako kargaren luzera edozein platformatan berdina da.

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

/// Ziurtagiri autofirmatuak daraman zerbitzari-izena.
const SERVER_NAME: &str = "localhost";

/// Bezeroak bidaltzen eta itzuli nahi duen byte-kopurua.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Ziurtagiri autofirmatu bera eraikitzeko bezeroaren eta zerbitzariaren konfigurazioak.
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
    // Zerbitzariak konexio bat onartzen du, karga bat irakurtzen du eta jatorrizko moduan itzultzen du.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Bezeroa lehen ixten da; hori aurretik, itzulitako datuak oraindik irakur daitezke.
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

    // Bezeroaren ixte-abisuak zerbitzariaren irakurketa amaitzen du; zerbitzariak, transmisioa ixtea aurretik,
    // bere ixte-abisua bidaltzen du.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Errendimendu-ebaluazioaren xehetasunak

${ ./bench/detail.md }
