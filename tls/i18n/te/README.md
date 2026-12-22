# hio_tls

hio యొక్క TLS పొర. ఇది [rustls](https://docs.rs/rustls) యొక్క బఫర్‌లేని స్టేట్ మెషిన్‌ను నేరుగా నడుపుతుంది, ఏదైనా `AsyncReadRentVec + AsyncWriteRentVec` స్ట్రీమ్‌పై పనిచేస్తుంది, ప్రతి కనెక్షన్‌కు స్థిరంగా 16 KB పంపింపు-తీసుకోవడం బఫర్‌లను కేటాయించదు.

గుప్త అక్షరాలు ఒక బఫర్ పూల్ బ్లాక్‌లోకి ప్రవేశించిన తర్వాత, అదే స్థానంలో rustls ప్రక్రియకు అందించబడతాయి, మరియు డిక్రిప్ట్ చేయபడ్డ స్పష్ట అక్షరాలు కాల్సినవానికి అందించే బఫర్‌లోకి నేరుగా రాయబడతాయి; బ్లాక్ ఉపయోగం ముగిసిన వెంటనే అది పూల్‌లోకి తిరిగి ఇవ్వబడుతుంది. నిష్క్రియాత్మంగా ఉండే కీప్ అలివ్ కనెక్షన్‌లు ఏ బఫర్ బ్లాక్‌ను కూడా ఆక్రమించవు, మరియు యూజర్ స్టేట్ మెషీన్ సుమారు 1.2 KB మాత్రమే ఉంటుంది.

డిఫాల్ట్‌గా ఈ ఫీచర్ సక్రియం కాదు. Linuxలో `ktls`ను ఆన్ చేసిన తర్వాత, హ్యాండ్‌షేక్ పూర్తయ్యగానే పంపింపు-తీసుకోవడం కీలు కెర్నెల్‌కు అప్పగించబడతాయి: రికార్డ్ సంరక్షణ సాకెట్‌లోకి తరలించబడుతుంది, యూజర్-స్పేస్ TLS మెమరీ 0కి తగ్గుతుంది, `send_file` వంటి జీరో-కాపీ పంపిణీదారులు నేరుగా ఎన్‌క్రిప్ట్ చేసిన కనెక్షన్‌పై పనిచేయగలరు. `ktls_compiled()` కెర్నెల్‌ను పరిశీలించకుండా, కంపైల్ సమయంలోనే ప్రస్తుత బిల్డ్‌కు ఈ సామర్థ్యం ఉందో లేదో నివేదిస్తుంది.

## పనితీరు మూల్యాంకనం

${ ./bench.md }

## ముఖ్య లక్షణాలు

- బఫర్‌లేని స్టేట్ మెషీన్: కనెక్షన్ rustls యొక్క స్టేట్ మరియు రహస్యాల టేబుల్‌ను మాత్రమే నిలబెట్టుకుంటుంది, పెరిగే రికార్డ్ డబుల్-బఫర్ ఏదైనా ఉండదు.
- నిష్క్రియ సమయంలో చౌక శైలి ఆక్రమణ: గుప్తమైన అక్షరాలు వేడుక (`rx_buf`) మరియు తాత్కాలిక స్పష్ట అక్షరాలు (`PlainBuf`) అనేవి ప్రయోజనాన్ని బట్టి కోరే రెండు స్వతంత్ర బ్లాక్‌లు, వాటిలో ఏదైనా ఖాళీ అయిన వెంటనే `BufPool`‌లోకి తిరిగి ఇవ్వబడతాయి, `live_block_cnt` మళ్లీ 0 కి వెళుతుంది; గుప్తమైన అక్షరాలు వేడుక 4 KB నుండి ప్రయోజనాన్ని బట్టి పెరుగుతుంది.
- రికార్డ్-స్థాయి స్ట్రీమింగ్ చదివి రాత: ఒక్కసారి చదివినప్పుడు ఒక్క రికార్డును మాత్రమే ప్రాసెస్ చేస్తుంది; పెద్ద బఫర్‌లో రాసేటప్పుడు స్వయంచాలకంగా అనేక రికార్డులుగా విభజించి, ఒకే కాల్‌లో గరిష్ఠంగా 64 KB వరకు బ్యాచ్‌గా పంపుతుంది. బ్యాచ్‌గా ఏర్పడిన ఎన్‌క్రిప్టెడ్ డేటాను ఒకే పూల్ బ్లాక్‌గా పరిగణించి, ఒక్క `write_all` ద్వారా రాస్తుంది; చిన్న బఫర్‌లో మిగిలిన ప్లెయిన్‌టెక్స్ట్‌ను తదుపరి చదివే సమయం వరకు తాత్కాలికంగా నిల్వ చేస్తుంది. ఆ తాత్కాలిక విండో కూడా నిండిపోయినప్పుడు, rustls లోపల ఇప్పటికే డీక్రిప్ట్ చేసిన రికార్డులు కూడా తదుపరి చదివే సమయం వరకు అలాగే ఉంటాయి; వాటిని పంపడానికి వేచి ఉండదు.
- స్వచ్ఛమైన అర్ధ-నిలుపు: యూజర్-స్టేట్ మార్గంలో `shutdown` ముందుగా `close_notify` పంపిన తర్వాత అంతర్లీన రాయడ దిశను నిలిపిస్తుంది; ఎదుటి పక్షం మూసివేయడంతో చదవడం 0 ని తిరిగి ఇస్తుంది, ఆపివేయడం సంభవించినప్పుడు `UnexpectedEof` ని ప్రకటిస్తుంది.
- కెర్నెల్ అన్‌లోడింగ్: `ktls` ఫీచర్ కింద, ట్రాన్స్‌మిషన్‌లో ఉన్న `AsKtlsFd` `ktls_supported()`ను మరియు నగ్న డిస్క్రిప్టర్‌ను నివేదిస్తుంది; హ్యాండ్‌షేక్ పూర్తయ్యి మిగిలిన డేటా లేనప్పుడు, కీలు డ్రైవర్‌లోని `install_ktls`కు అప్పగించబడి, డ్రైవర్ ద్వారా kTLS ఇన్‌స్టాల్ చేయబడుతుంది. ట్రాన్స్‌మిషన్ లేదా కెర్నెల్ మద్దతు ఇవ్వకపోతే, అది సమస్య లేకుండా యూజర్-స్పేస్‌లోనే కొనసాగుతుంది. ఈ crate నేరుగా `hio_linux_sys`పై ఆధారపడదు.
- ట్రాన్స్‌పారెన్సీ మరియు జీరో-కప్లింగ్: `TlsStream` `AsDriverSock`ను ఫార్వర్డ్ చేస్తుంది; `hio_fs::send_file`ను నేరుగా TLS స్ట్రీమ్‌పై రాయవచ్చు. ఈ crate ఐడిల్ బ్యాచ్ లిస్నింగ్ ఫీచర్‌తో నేరుగా కప్ల్ కాదు; ఐడిల్ సమయంలో కాలర్ `into_parts` / `from_parts` ద్వారా అంతర్లీన `TcpStream` మరియు `TlsState`ను తిరిగి తీసుకుని, వాటిని `hio_tcp::idle::IdleTcpSet`కు అప్పగించవచ్చు.
- ALPN నెగోషియేషన్: `alpn_protocol` హ్యాండ్‌షేక్‌లో ఎంచుకున్న అనువర్తన ప్రోటోకాల్‌ను తిరిగి ఇస్తుంది; సాధారణ ప్రోటోకాల్‌లు మరియు 14 బైటులను దాటని కస్టమ్ ప్రోటోకాల్‌లు 16-బైట్ సంక్షిప్త ఇన్‌లైన్ స్టోరేజ్‌లో నిల్వ చేయబడతాయి; అంతకంటే పొడవైన ప్రోటోకాల్‌లు స్వయంచాలకంగా స్లిమ్‌బాక్స్ స్టోరేజ్‌కు తిరిగి వెళ్తాయి. కెర్నెల్ అన్‌లోడింగ్ తర్వాత కూడా `TlsStream`, `TlsSplit` మరియు `TlsState` పూర్తిగా సంరక్షించబడతాయి.
- తప్పు నిజత్వం: `TlsError::Io` నేరుగా `hio_trait::IoError`ను మోస్తుంది; అంతర్లీన తప్పు రకాలు మరియు మూల కోడ్‌లు `io::Error`కు మ్యాప్ చేసేటప్పుడు కోల్పోవు, మరియు ఈ మార్పిడి ఎలాంటి అలోకేషన్‌నూ చేయదు.
- ఫుల్-డుప్లెక్స్ విభజన: `into_split_with` కాలర్ అందించిన క్లోజర్ ఆధారంగా కనెక్షన్‌ను `TlsReadHalf` మరియు `TlsWriteHalf`గా విభజిస్తుంది; రెండూ `TlsSplit<R, W>`కు డీరెఫరెన్స్ అయి, ఒకే TLS స్టేట్‌ను పంచుకుంటాయి. ప్రతి దిశకు ఒక్కో సింగిల్-థ్రెడ్ గేట్ ఉండటంతో, చదివింపు మరియు రాత ఒకే సమయంలో ముందుకు సాగవచ్చు. `TlsSplit` `is_ktls_offloaded`, `user_tls_size` మరియు `alpn_protocol`ను అందిస్తుంది.

## కెర్నల్ ఆఫ్‌లోడ్ తర్వాత ప్రామాణికత

రికార్డ్ రక్షణ కెర్నల్‌కు అందించిన తర్వాత, యూజర్-స్టేట్‌లో ఇక ఏదైనా TLS రికార్డ్‌లను వియోగించబడదు, దీని ఫలితంగా మూడు విధాల వ్యత్యాసాలు ఏర్పడతాయి:

- Linux kTLS పాత్ 2-బైట్ TLS `close_notify` అలార్ట్‌ను గుర్తించి వినియోగిస్తుంది; ఎదుటివైపు సాధారణంగా క్లోజ్ చేయడం వల్ల ఏర్పడే `EIO`ను శుభ్రంగా EOF అయిన `Ok(0)`గా మారుస్తుంది, మిగతా నిజమైన `EIO`లను మాత్రం సంరక్షిస్తుంది. మిగిలిన హ్యాండ్ల చేయని కంట్రోల్ రికార్డులు (ఉదాహరణకు TLS 1.3 `NewSessionTicket`) ఇప్పటికీ `EIO` ద్వారా బయటకు వస్తాయి. అన్‌లోడ్ చేసిన సర్వర్‌లో ఎదుటివైపు సాధారణ `recv`/`read` ద్వారా చదివితే, `send_tls13_tickets = 0`గా సెట్ చేయాలి.
- కెర్నల్ స్వయంచాలకంగా `close_notify` పంపలేదు, ఆఫ్‌లోడ్ అయిన తర్వాత `shutdown` TCP అర్ధ-నిలుపు మాత్రమే చేస్తుంది.
- KeyUpdate మరియు సెషన్ టికెట్ క్యాష్‌లు యూజర్-స్పేస్ స్టేట్ మెషిన్‌తో పాటు విడుదల చేయబడతాయి. కెర్నెల్ రికార్డులను డీక్రిప్ట్ చేస్తుంది కాబట్టి `KeyUpdate`, `NewSessionTicket` యూజర్-స్పేస్‌కు తిరిగి రావు; అంతేకాకుండా kTLSకు కొత్త కీలు ఇన్‌స్టాల్ చేసే ఇంటర్‌ఫేస్ కూడా లేదు. అందువల్ల అన్‌లోడ్ చేసిన కనెక్షన్ `KeyUpdate`లను అనుసరించదు, సైఫర్ స్వీట్‌ల గోప్యతా పరిమితులను కూడా ట్రాక్ చేయదు. దీర్ఘకాలిక కనెక్షన్‌లు ఆ పరిమితికి చేరుకునే ముందు స్వయంగా పునర్నిర్మించాలి లేదా యూజర్-స్పేస్ TLSలోనే ఉంచాలి.

## ఫైల్ అమరిక

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` మరియు `KtlsState`. పనిల ప్రకారం `connector.rs` (క్లయింట్ మరియు సర్వర్ ఎంట్రీ పాయింట్లు), `state.rs` (స్టేట్ మెషిన్ మరియు రికార్డ్ విండో), `record/` (రికార్డ్ ఎన్‌క్రిప్షన్-డీక్రిప్షన్: `mod.rs` డిస్పాచ్, `decrypt.rs` డీక్రిప్షన్, `encrypt.rs` ఎన్‌క్రిప్షన్), `drive.rs` (ట్రాన్స్‌మిషన్ డ్రైవ్), `rw.rs` (చదివింపు-రాత ట్రాన్స్‌మిషన్), `handshake.rs` (హ్యాండ్‌షేక్, రిఫ్రెష్ మరియు క్లోజ్), `split.rs` (`TlsSplit` మరియు చదివింపు-రాత అర్ధాలు), `sni.rs` (ఇన్‌క్రీమెంటల్ ClientHello SNI స్నిఫింగ్ మరియు స్లైస్ పార్సర్), `ktls.rs` (కెర్నెల్ అన్‌లోడింగ్), `idle.rs` (`TlsState` మరియు అసెంబ్లీ-డిస్‌అసెంబ్లీ ఎంట్రీ పాయింట్లు)గా విభజించబడింది.
- `src/ktls.rs`: ట్రాఫిక్ కీలను `KtlsKey`కు మార్చే ప్యూర్ Rust కోడ్; అన్‌లోడింగ్ డిటెక్షన్ మరియు సాకెట్ ఇన్‌స్టాలేషన్ `AsKtlsFd` ట్రాన్స్‌మిషన్ కాంట్రాక్ట్‌కు చెందినవి. ఈ crate ప్లాట్‌ఫారమ్ ప్యాకేజీలకు పేర్లు పెట్టదు.
- `src/error.rs`: `TlsError` మరియు `io::Error`కు మ్యాపింగ్; `Io` వేరియంట్ `hio_trait::IoError`ను అలాగే సంరక్షిస్తుంది.
- `examples/tls_echo.rs`: హ్యాండ్‌షేక్, ఎకో మరియు క్లోజ్‌ల పూర్తి ప్రదర్శన; `examples/sni_resolver.rs`: SNI రిజల్యూషన్ కాల్‌బ్యాక్ ద్వారా కాన్ఫిగరేషన్ అందించే హ్యాండ్‌షేక్‌ను ప్రదర్శిస్తుంది.

## వినియోగం మరియు ఇంటర్‌ఫేస్‌లు

క్లయింట్ `TlsConnector::connect`ను, సర్వర్ `TlsAcceptor::accept`ను ఉపయోగిస్తుంది. రెండూ `TlsIo`ను అమలు చేసే ఏదైనా స్ట్రీమ్‌ను స్వీకరిస్తాయి, రెండింటినీ క్లోన్ చేయవచ్చు; నిర్మాణ సమయంలో అందించిన `Rc<BufPool>` ప్రతి స్ట్రీమ్‌కు విండోను అందిస్తుంది, ఇది కోర్ బఫర్‌లతో ఒకే 1 Hz రీసైక్లింగ్ సిస్టమ్‌ను పంచుకుంటుంది.

`TlsIo` సాధారణ బిల్డ్‌లో `AsyncReadRentVec + AsyncWriteRentVec`కు సమానం; Linuxలో `ktls` సక్రియం చేసినప్పుడు `AsKtlsFd` కూడా అవసరం. `TlsStream::get_ref` అంతర్లీన ట్రాన్స్‌మిషన్‌ను బోరో చేస్తుంది.

SNI మారినప్పుడు సర్టిఫికెట్‌ను మార్చేందుకు `TlsAcceptor::accept_with_resolver`ను ఉపయోగించండి. ఇది మొదటి ClientHelloను పూల్ చేసిన బ్లాక్‌లో చదువుతుంది, క్లయింట్ అందించిన హోస్ట్‌నేమ్‌తో రిజల్యూషన్ కాల్‌బ్యాక్‌కు ఎదురుచూస్తుంది, ఆపై అదే బ్లాక్‌ను హ్యాండ్‌షేక్‌కు అప్పగిస్తుంది; అందువల్ల ఎన్‌క్రిప్ట్ చేసిన డేటాను పునఃచదవాలి అనే అవసరం ఉండదు. కాల్‌బ్యాక్ `None`ను తిరిగి ఇస్తే, `TlsError::NoCertificate`తో కనెక్షన్‌ను ముగిస్తుంది.

కింది ఉదాహరణ `examples/sni_resolver.rs`కు అనుగుణంగా ఉంటుంది:

```rust
//! ఒక నకిలీ TLS కనెక్షన్‌లోని SNI నుంచి సర్వర్ కాన్ఫిగరేషన్‌ను పార్స్ చేస్తుంది.
//!
//! సర్టిఫికెట్‌ను ప్రాసెస్‌లోనే రూపొందిస్తారు; రిజల్యూషన్ కాల్‌బ్యాక్‌కు క్లయింట్ అందించిన హోస్ట్‌నేమ్‌ను చూడవచ్చు. సర్వర్ ఒక పేలోడ్‌ను చదివిన తర్వాత
//! కనెక్షన్‌ను మూసివేస్తుంది. మొత్తం ప్రక్రియ నిర్ణీత మెమరీ బ్యాకెండ్‌పై నడుస్తుంది.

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

/// స్వయం-సంతకం సర్టిఫికెట్‌లోని సర్వర్ పేరు.
const SERVER_NAME: &str = "tenant.example.com";

/// క్లయింట్ పంపిన బైట్‌లు.
const PAYLOAD: &[u8] = b"ping";

/// ఒకే స్వయం-సంతకం సర్టిఫికెట్‌ను రూపొందించే క్లయింట్ మరియు సర్వర్ కాన్ఫిగరేషన్‌లు.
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

`parse_client_hello_sni` అనేది QUIC యొక్క `CRYPTO` స్ట్రీమ్‌లో పునఃఉపయోగించుకోవడానికి అదే స్లైస్ పార్సర్‌ను బయటకు అందిస్తుంది: ClientHello హ్యాండ్‌షేక్ బాడీని (ఒక బైట్ టైప్ మరియు మూడు బైట్‌ల పొడవు తప్ప) ఇన్‌పుట్‌గా ఇచ్చి, మొదటి DNS పేరును చదువుతుంది.

క్యాషింగ్ విధానాన్ని కాల్ చేసే వైపు నిర్వహించాలి. [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ఈ హుక్‌పై ఆధారపడి సింగిల్-కోర్ సర్టిఫికెట్ క్యాష్‌ను అందిస్తుంది.

కెర్నల్ ఆఫ్‌లోడ్‌ను ప్రారంభించాలనుకుంటే, ముందుగా రహస్యాల వెలికితీతను ఆన్ చేసి, తర్వాత Linux నిర్మాణంలో `ktls` ఫీటర్ ను ప్రారంభించండి:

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

## కెర్నెల్ అన్‌లోడ్ స్థితి

`TlsStream::ktls_state()` ఈ కనెక్షన్ ప్రస్తుతం ఏ దశకు చేరుకుందో చూపిస్తుంది; `is_ktls_offloaded()` అనేది `ktls_state() == KtlsState::Offloaded`కు సమానం:

- `Unsupported`: ప్రస్తుతం ఇంకా యూజర్-స్పేస్ TLSనే ఉపయోగిస్తోంది—బిల్డ్‌లో `ktls` లేదు, ట్రాన్స్‌మిషన్‌కు నగ్న డెస్క్రిప్టర్ లభించడం లేదు, కెర్నెల్‌లో `tls` మాడ్యూల్ లేదు, లేదా యూజర్-స్పేస్ స్టేట్ మెషిన్‌లో ఇంకా ఖాళీ చేయని రికార్డులు ఉన్నాయి;
- `CipherUnsupported`: సమన్వయం చేసిన సైఫర్ సూట్‌కు కెర్నెల్ రికార్డ్ ఫార్మాట్ లేదు. కెర్నెల్ ఇతర సూట్‌లను అన్‌లోడ్ చేయగలిగినప్పటికీ, ఇది యూజర్-స్పేస్‌లోనే ఉంటుంది;
- `Offloaded`: కెర్నెల్ రికార్డ్ ప్రొటెక్షన్‌ను చేపట్టింది, యూజర్-స్పేస్ స్టేట్ మెషిన్‌ను విడుదల చేసింది;
- `Failed`: కీ అప్‌గ్రేడ్ యూజర్-స్పేస్ స్టేట్ మెషిన్‌ను తీసుకున్నప్పటికీ ఇన్‌స్టాలేషన్ విఫలమైంది; ఇకపై కనెక్షన్ `ConnectionAborted` తప్పును తిరిగి ఇస్తుంది.

`hio_trait::Cap::ktls` అనేది "కంపైల్ సమయం మరియు డిటెక్షన్ సమయంలో అందుబాటులో ఉందా" అనే స్థితిని సూచిస్తుంది; `KtlsState` అనేది "ఈ స్ట్రీమ్ ప్రస్తుతం నిజంగా ఏ దశకు చేరుకుంది" అనే స్థితిని సూచిస్తుంది. ఈ రెండింటిని కలపకండి. `USER_TLS_SIZE` అనేది ఒక యూజర్-స్పేస్ కనెక్షన్ స్టేట్ మెషిన్‌కు సంబంధించిన గరిష్ఠ బైట్ పరిమితి; `user_tls_size` ఆ స్ట్రీమ్ ప్రస్తుతం ఉపయోగిస్తున్న పరిమాణాన్ని తిరిగి ఇస్తుంది, అన్‌లోడ్ అయిన తర్వాత అది 0 అవుతుంది.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` మరియు `ktls_key_of_raw` అనేవి rustls వెర్షన్, సైఫర్ సూట్ మరియు ట్రాఫిక్ కీలను kTLS ప్రాతినిధ్యానికి మార్చే విధానాలను బయటకు అందిస్తాయి; వీటిని నిర్మాణ సమయంలో డ్రైవర్ ఇన్‌స్టాలేషన్ పారామీటర్లను రూపొందించేటప్పుడు మాత్రమే ఉపయోగిస్తారు.

rustls నిర్వచనంలో `alpn_protocols` ను సెట్ చేసిన తర్వాత, హాండ్‌షేక్ ముగిసిన వెంటనే సమాయోజన ప్రామాణికతను పరిశీలించవచ్చు:

```rust
let proto = tls.alpn_protocol();
```

## చదవడం మరియు రాయడం విభజన

హాండ్‌షేక్ పూర్తైన తర్వాత `TlsStream` ను రెండు భాగాలుగా విభజించవచ్చు, చదవడం మరియు రాయడం ప్రతిదీ ముందుకు సాగాల్సిందిగా చేయడానికి:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` `FnOnce(S) -> (R, W)` మాత్రమే తీసుకుంటుంది, కాబట్టి TLS పట్టి నిర్దిష్ట సాకెట్ రకాన్ని అవలంబించదు, ప్రవాహాన్ని విభజించగల ఏదైనా క్లోజర్ అనుకూలమే.

రెండు భాగాలు TLS స్టేట్ మరియు రెండు దిశల సింగుల్-కోర్ గేట్‌లను పంచుకుంటాయి: గుప్తమైన అక్షరాలు చదవడం చదవడ గేట్‌ను మాత్రమే ఆక్రమిస్తుంది, రికార్డ్‌లు పంపడం రాయడ గేట్‌ను మాత్రమే ఆక్రమిస్తుంది, ఒక పక్షం నెట్‌వర్క్ కోసం కాదుగా ఉన్నప్పుడు మరో పక్షం ఇంకా పంపగలదు. ప్రతి భాగం కూడా `is_ktls_offloaded`, `user_tls_size` మరియు `alpn_protocol` ను అందిస్తుంది. విభజన తర్వాత ALPN ఒక బిట్ బఫర్ ద్వారా సమాధానం ఇవ్వబడుతుంది, `h2`, `http/1.1` కంటే భిన్నమైన ప్రొటోకాల్‌లు విభజన ముందు `TlsStream` ద్వారా మాత్రమే ప్రకటించబడతాయి.

క్రింద ఇచ్చిన పూర్తిగా అమలుచేయదగిన ప్రదర్శన `examples/tls_echo.rs` కు సంబంధించింది:

```rust
//! TLS లిస్నర్ మరియు TLS క్లయింట్ ద్వారా ఒక పేలోడ్‌ను ఎకో చేస్తుంది.
//!
//! ప్రోగ్రామ్ నిర్ణీత మెమరీ బ్యాకెండ్‌పై నడుస్తుంది: సర్టిఫికెట్‌ను ప్రాసెస్‌లోనే రూపొందిస్తారు, రెండు వైపుల హ్యాండ్‌షేక్‌లను సింగిల్-కోర్ ఎగ్జిక్యూటర్
//! పోల్ చేస్తూ ముందుకు తీసుకెళ్తుంది. అందువల్ల ముద్రించిన పేలోడ్ పొడవు ఏ ప్లాట్‌ఫారమ్‌లోనైనా ఒకేలా ఉంటుంది.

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

/// స్వయం-సంతకం సర్టిఫికెట్‌లోని సర్వర్ పేరు.
const SERVER_NAME: &str = "localhost";

/// క్లయింట్ పంపి, తిరిగి పొందాలని ఆశించే బైట్‌ల సంఖ్య.
const PAYLOAD_LEN: usize = 64 * 1024;

/// ఒకే స్వయం-సంతకం సర్టిఫికెట్‌ను రూపొందించే క్లయింట్ మరియు సర్వర్ కాన్ఫిగరేషన్‌లు.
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
    // సర్వర్ ఒక కనెక్షన్‌ను స్వీకరించి, ఒక పేలోడ్‌ను చదివి అదే విధంగా తిరిగి పంపుతుంది.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // క్లయింట్ ముందుగా మూసివేస్తుంది; అంతకు ముందు ఎకో చేసిన డేటాను ఇంకా చదవవచ్చు.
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

    // క్లయింట్ మూసివేత సూచన సర్వర్ చదివే ప్రక్రియను ముగిస్తుంది; సర్వర్ ట్రాన్స్‌మిషన్ మూసివేతకు ముందు
    // తన మూసివేత సూచనను పంపుతుంది.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## పనితీరు మూల్యాంకన వివరాలు

${ ./bench/detail.md }
