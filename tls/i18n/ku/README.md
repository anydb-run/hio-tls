# hio_tls

Qata TLS a hio. Ew rasterast makîneya rewşê ya bêbuffer a [rustls](https://docs.rs/rustls) dixebitîne û li ser her herikîna `AsyncReadRentVec + AsyncWriteRentVec` dimeşe; êdî ji bo her girêdanê 16 KB buffera wergirtin û şandinê bi awayekî herdemî nayê veqetandin.

Cîfret li blokê buffer poolê tê girtin û li cihê xwe ji rustls re tê berdan; nûvekirî rasterî li buffera bixwînerê tê nivîsîn; gava blok bi qerax be rasterî vedigere poolê. Girêdanên saxlemandina bêkar ti blokê buffer nagirin, otomata aliyê user nêzîkî 1.2 KB ye.

Bi awayê bingehîn taybetmendî neyê çalak kirin. Li ser Linuxê piştî çalak kirina `ktls`, piştî qedandina destpêkirinê mifteyên wergirtin û şandinê tên radestkirina navokê: parastina tomaran dikeve soketê, bîra TLS-ê ya di asta bikarhêner de dadikeve 0, û amûrên şandina bêkopî yên wekî `send_file` dikarin rasterast li ser girêdana şîfrekirî bixebitin. `ktls_compiled()` di dema derxistnê de ragihîne ka avakirina heyî vê kapasîteyê heye an na; ew navokê napol dikişîne.

## Nirxandina performansê

${ ./bench.md }

## Taybetmendiyên sereke

- Otomata bê-buffer: girêdan tenê rewşa rustls û tabloya kiltan diparêze, buffer du-alî ya tomaran a mezin-dibe tune.
- Bikaranîna sifir dema bêkar: pincika cîfretê (`rx_buf`) û nûvekirî ya biqetandî (`PlainBuf`) du blokan in yên serbixwe yên li gorî daxwazê, gava her yek vala bibe an bêkar be rasterî vedigere `BufPool`ê, `live_block_cnt` dibe 0; pincika cîfretê ji 4 KB ve li gorî daxwazê mezin dibe.
- Xwendin û nivîsandina herikînê li astê tomaran: xwendina yekcar tenê yek tomarê dixe kar; nivîsandina bufferê mezin bi xweber dibe çend tomar û di nav yek bixweyîyê de komekê nûsîna veşartî ya herî zêde 64 KB dişîne; nûsîna veşartî ya komî wek blokê hewzê yekane bi yek `write_all` tê nivîsandin; nûsa asayî ya mayî ya bufferê biçûk ji bo xwendina din tê hilanîn; dema pencereya hilanînê jî tije be, tomarên di nav rustls de hatî nûvekirin jî ji bo xwendina din tên girtin, na veguherin çaverkirina veguhestinê.
- Nîv-girtina paş: `shutdown` ya riya aliyê user pêşî `close_notify` dişîne paşî aliyê nivîsandina binê digire; piştî ku aliya din bigire, girtin 0 vedigere, gava qut bike `UnexpectedEof` nîşan dide.
- Barvekirina navokê: di bin taybetmendiya `ktls` de, `AsKtlsFd` ya veguhêzkar `ktls_supported()` û desendeyên bareng ragihîne; dema destpêkirin qediya û tu daneyên mayî nemînin, mifteyên şîfrekirinê tên radestkirina `install_ktls` ya ajokerê û kTLS ji aliyê ajokerê ve tê sazkirin. Ger veguhêzkar an navok piştgirî nedin, bi awayekî nerm di asta bikarhêner de dimîne. Ev crate rasterast bi `hio_linux_sys` ve girêdayî nîne.
- Derbasbûna şeffaf û bêgiranî: `TlsStream` `AsDriverSock` derbas dike, û `hio_fs::send_file` dikare rasterast li ser herikîna TLS-ê binivîse; ev crate rasterast bi taybetmendiya guhertina komkirî ya bêkêfxweşî ve girêdayî nîne. Bangker dikare dema bêkêfxweşiyê bi `into_parts` / `from_parts` `TcpStream` û `TlsState` ya binerdî vegerîne û wan radestî `hio_tcp::idle::IdleTcpSet` bike da ku ew wan bi rêve bibe.
- Danûstandina ALPN: `alpn_protocol` protokola sepandinê ya di destpêkirinê de hatiye hilbijartin vedigere; di depokirina kompakt a 16-byte de protokolên gelemperî yên inline û protokolên taybet ên heta 14-byte tên hilanîn. Protokolên ji vê dirêjtir xweber vedigerin depokirina tenik; `TlsStream`, `TlsSplit` û `TlsState` piştî barvekirina navokê jî bi tevahî tên parastin.
- Rastbûna xeletiyan: `TlsError::Io` rasterast `hio_trait::IoError` hilgir e; cureyên xeletiyên binerdî û kodên wan ên orîjînal dema ku tên veguherandin bo `io::Error` winda nabin, û ev veguherandin tu veqetandinekê nake.
- Dabeşkirina du-alî: `into_split_with` bi gorî fonksiyona girtî ya ku bangker peyda dike, girêdanê dabeşî `TlsReadHalf` û `TlsWriteHalf` dike; her du jî bi dereferansê digihîjin `TlsSplit<R, W>` û heman rewşa TLS-ê parve dikin. Ji bo her aliyekî deriyek yek-navokî heye, ji ber vê yekê xwendin û nivîsandin dikarin di heman demê de pêşve biçin. `TlsSplit` fonksiyonên `is_ktls_offloaded`, `user_tls_size` û `alpn_protocol` pêşkêş dike.

## Wateya piştî valakirina kernalê

Piştî ku parastina tomaran ji bo kernalê hate berdan, aliyê user tu tomarka TLS-ê nadin şirovekirin, ji vir sê cuda bûn derdikevin:

- Li ser Linuxê, rêya kTLS agahdariya 2-byte ya TLS `close_notify` dinasibe û wê dixwe. `EIO` ya ji girtina normal a aliyê din bi awayekî paqij dibe EOF `Ok(0)`, lê `EIO` yên rastîn ên din tên parastin. Tomarên kontrolê yên din ên nehatine birêvebirin (wekî `NewSessionTicket` a TLS 1.3) hîn jî bi `EIO` tên eşkerekirin. Ger aliyê xizmetkar ê piştî barvekirinê aliyê din bi `recv`/`read`-a asayî bixwîne, divê `send_tls13_tickets = 0` were danîn.
- Kernal nikare bi xwe `close_notify` bide şandin, `shutdown` piştî valakirinê tenê nîv-girtina TCP dike.
- KeyUpdate û depoya tîketên rûniştinê bi makîneya rewşa asta bikarhêner re tên berdan. Navok tomaran şîfrekêşe; `KeyUpdate` û `NewSessionTicket` venagerrin asta bikarhêner, û kTLS jî ji bo sazkirina mifteyên nû navgînek nîne. Ji ber vê yekê, girêdanên piştî barvekirinê KeyUpdate nêşopînin û sînorê veşartî yê kîteyên şîfrekirinê jî naperve bikin. Girêdanên demdirêj divê berî gihîştina sînorê bi xwe ji nû ve bên avakirin, an jî di TLS-ê ya asta bikarhêner de bên parastin.

## Rêxistina pelan

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` û `KtlsState`. Li gorî erkên wan wekî `connector.rs` (dergehên xerîdar û xizmetkar), `state.rs` (makîneya rewşê û pencereya tomaran), `record/` (şîfrekirin û şîfrekêşana tomaran: `mod.rs` belav dike, `decrypt.rs` şîfrekêşe, `encrypt.rs` şîfre dike), `drive.rs` (ajokera veguhêzkar), `rw.rs` (veguhêztina xwendin û nivîsandinê), `handshake.rs` (destpêkirin, nûkirin û girtin), `split.rs` (`TlsSplit` û nîvên xwendin û nivîsandinê), `sni.rs` (dîtin û şîrovekirina parçeyan a SNI-ya ClientHello ya zêdekirî), `ktls.rs` (barvekirina navokê) û `idle.rs` (dergehên `TlsState` û avakirin/vebirin) hatine dabeşkirin.
- `src/ktls.rs`: veguherandina bi Rustê ya mifteyên herikînê bo `KtlsKey`; tespîtkirina barvekirinê û sazkirina soketê beşek ji peymana veguhêzkar a `AsKtlsFd` ne, û ev crate navê pakêta platformê nade.
- `src/error.rs`: `TlsError` û veguherandina wê bo `io::Error`; guhertoya `Io` `hio_trait::IoError` bi awayekî orîjînal diparêze.
- `examples/tls_echo.rs`: nîşandana temam a destpêkirin, vegerandin û girtinê; `examples/sni_resolver.rs` destpêkirineke nîşan dide ku konfigurasyonê bi fonksiyoneka vegerandinê ya ji SNI tê peydakirin.

## Bikaranîn û navgîn

Xerîdar `TlsConnector::connect` bi kar tînin, xizmetkar jî `TlsAcceptor::accept`. Her du jî dikarin herikînekê qebûl bikin ku `TlsIo` pêk bîne, û her du jî dikarin bên kopîkirin; `Rc<BufPool>` ku di dema avakirinê de tê dayîn, pencereya her herikînê peyda dike û bi buffera bingehîn re heman pergala vegerandina 1 Hz parve dike.

Di avakirina asayî de, `TlsIo` bi `AsyncReadRentVec + AsyncWriteRentVec` re wekhev e; li ser Linuxê û dema `ktls` çalak be, herwiha `AsKtlsFd` jî pêwîst e. `TlsStream::get_ref` veguhêzkara binerdî bi carûbarê deyn dide.

Dema sertîfîka li gorî SNI diguhere, `TlsAcceptor::accept_with_resolver` tê bikaranîn. Ew ClientHello ya yekem di blokê poolkirî de dixwîne, bi navê hostê ku xerîdar pêşkêş kiriye li benda vegera analîzê dimîne, paşê heman blokê radestî destpêkirinê dike; ji ber vê yekê şîrkirî careke din nayê xwendin. Dema vegera analîzê `None` vedigere, têkiliyê bi `TlsError::NoCertificate` bi dawî dike.

Mînaka li jêr bi `examples/sni_resolver.rs` re têkildar e:

```rust
//! Ji SNI-ya têkiliyeke TLS-ya simulasyonkirî, mîhengên aliyê serverê analîz dike.
//!
//! Sertîfîka di hundirê pêvajoyê de tê çêkirin; vegera analîzê dikare navê hostê ku xerîdar pêşkêş kiriye bibîne, û server piştî ku yek beşa barê xwe dixwîne
//! têkiliyê digire. Hemû pêvajo li ser paşxaneya bîra diyarkirî dimeşe.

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

/// Navê serverê ku sertîfîka bi-xwe-îmzekirî hilgir e.
const SERVER_NAME: &str = "tenant.example.com";

/// Byteên ku xerîdar dişîne.
const PAYLOAD: &[u8] = b"ping";

/// Mîhengên xerîdar û serverê ji bo çêkirina heman sertîfîka bi-xwe-îmzekirî.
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

`parse_client_hello_sni` heman analîzkera parçeyan eşkere dike, da ku herikîna `CRYPTO` ya QUIC jî bikar bîne: laşê destpêkirinê yê ClientHello (bêyî bytea cureyê û sê byteên dirêjahiyê) wekî têketinê digire û navê DNS-ê yê yekem dixwîne.

Stratejiya depokirinê ji aliyê bangker ve tê birêvebirin; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) li ser vê xalê depoya sertîfîkayê ya yek-kokeyî pêşkêş dike.

Ji bo valakirina kernalê, pêşî derxistina kiltan veke, paşî di çêkirina Linux de taybetmendiya `ktls` bike:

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

## Rewşa rakirina barê ji navgînê

`TlsStream::ktls_state()` nîşan dide ku ev têkiliyê gihîştiye kîjan qonaxê; `is_ktls_offloaded()` bi `ktls_state() == KtlsState::Offloaded` re wekhev e:

- `Unsupported`: Niha hîn jî TLS-ya asta bikarhênerê ye—di avakirinê de `ktls` tune ye, veguhastin nikare desendayên temen bistîne, navgîn modula `tls` tune ye, an jî makîneya rewşê ya asta bikarhênerê hîn jî tomarên nevalakirî digire;
- `CipherUnsupported`: Koma şîfrê ya ku hatibû hevahengkirin forma tomarê ya navgînê tune ye; heta ger navgîn bikaribe komên din rakişîne jî, li asta bikarhênerê dimîne;
- `Offloaded`: Navgîn parastina tomaran digire ser xwe, makîneya rewşê ya asta bikarhênerê jixwe berdaye;
- `Failed`: Veguhastina mifteyê makîneya rewşê ya asta bikarhênerê girtiye lê sazkirin têk çûye; ji vir û pê ve têkiliyê bi `ConnectionAborted` re xeletiyê dide.

`hio_trait::Cap::ktls` "di dema wergerandinê û keşifkirinê de berdest e" diyar dike; `KtlsState` jî "ev herikîn bi rastî gihîştiye kîjan qonaxê" diyar dike. Ev her du nekin tevlihev. `USER_TLS_SIZE` sînorê bytean ê makîneya rewşê ya têkiliyeke asta bikarhênerê ye; `user_tls_size` cihê ku ev herikîn niha digire vedigere, û piştî rakirina barê 0 dibe.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` û `ktls_key_of_raw` guhertoya rustls, koma şîfrê û mifteyên herikînê ji bo nîşandana kTLS vediguherînin; ew tenê dema ku parametreyên sazkirinê ji aliyê ajokar ve tên avakirin tên bikaranîn.

Piştî ku `alpn_protocols` di ayarên rustls de hatin danîn, gava destpêketinê qediya, encamên kirinê dikarin bên pirsîn:

```rust
let proto = tls.alpn_protocol();
```

## Parvekirina girtin/vekirinê

Piştî destpêketinê dikare `TlsStream` bide parvekirin du nîv, girtin û nivîsandin bi xwe pêşve biçin:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tenê yek `FnOnce(S) -> (R, W)` qebûl dike, ji ber vê yekê qata TLS ji cureyê socketê diyar bi nav neteng e, her closure ku derbasbûnê parçe dike dikare were bikaranîn.

Her du nîv rewşa TLS û kilidên yek-kernekî ji bo her du aliyan parve dikin: girtina cîfretê tenê kilida girtinê digire, şandina tomarê tenê kilida nivîsandinê digire, gava yek alî li torê çavekiriye aliya din dîsa dikare bide şandin. Her nîv `is_ktls_offloaded`, `user_tls_size` û `alpn_protocol` dide. ALPN ya parçeyê bi cachea ye-heyetê bersiv dide, protokolên ji derveyî `h2` û `http/1.1` tenê berî parvekirinê ji hûra `TlsStream` tên ragihandin.

Nerînawên temam ên ku dikarin bixebitin li jêr li gorî `examples/tls_echo.rs` ne:

```rust
//! Bi alîkariya guhdarê TLS û xerîdarê TLS, yek beşa barê vedigere.
//!
//! Bername li ser paşxaneya bîra diyarkirî dimeşe: sertîfîka di hundirê pêvajoyê de tê çêkirin, û destpêkirina her du aliyan jî ji aliyê pêkxerê yek-kokeyî ve
//! bi pêşveçûna çerxî tê pêşxistin; ji ber vê yekê, dirêjahiya barê ku tê çapkirin li ser hemû platforman yek e.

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

/// Navê serverê ku sertîfîka bi-xwe-îmzekirî hilgir e.
const SERVER_NAME: &str = "localhost";

/// Hejmara bytean ku xerîdar dişîne û hêvî dike vegerin.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Mîhengên xerîdar û serverê ji bo çêkirina heman sertîfîka bi-xwe-îmzekirî.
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
    // Server têkiliyekê qebûl dike, yek beşa barê dixwîne û wê wek xwe vedigere.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Xerîdar pêşî têkiliyê digire; berî vê yekê, daneyên vegerandî hîn jî dikarin bên xwendin.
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

    // Agahdariya girtinê ya xerîdar xwendina serverê bi dawî dike; server berî ku girtina veguhastinê biqedîne
    // agahdariya xwe ya girtinê dişîne.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Hûrguliyên nirxandina performansê

${ ./bench/detail.md }
