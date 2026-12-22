# hio_tls

Sluith TLS aig hio. Tha i a' tiormachadh machdinn staid gun bhufradh [rustls](https://docs.rs/rustls) gu dìreach, a' ruith air sruth sam bith de `AsyncReadRentVec + AsyncWriteRentVec`, chan eil i a' cumail bufran a' cur/a' faighinn 16 KB gach ceangal nas motha.

Bidh cìphir-theacsa air a leughadh a-steach do bhloc ann am pul bhufraichean agus ga thoirt seachad dha rustls san aon àite; bidh an teacsa soilleir a gheibhear à dì-chrioptachadh air a sgrìobhadh dìreach gu bufair a’ neach-gairm. Cho luath ’s a thèid am bloc a chleachdadh suas, thèid a thoirt air ais dhan phuil. Chan eil ceanglaichean cumail-beò diomhain a’ gabhail bloc bufair sam bith, agus tha an inneal-stàite ann am fànas a’ chleachdaiche mu 1.2 KB.

Chan eil an feart air a chur an comas mar as trice. Air Linux, nuair a bhios `ktls` air a chur an comas, cho luath 's a bhios an làmh-sgrìobhadh crìochnaichte thèid na eun-taca airson cur is faighinn a thoirt don niùclas: thèid dìon nan taisbeanaidhean a ghluasad a-steach don socket, thèid cuimhne TLS spàs-cleachdaiche a lughdachadh gu 0, 's faod na coisricheadairean gun chùpan mar `send_file` obrachadh gu dìreach air a' cheangal crioptaichte. Tha `ktls_compiled()` a' rabhadh aig ìre cothromachaidh a bheil an togail làithreach a' gabhail ri an comas, gun a bhith a' deuchainn an niùclais.

## Tomhasan coileanaidh

${ ./bench.md }

## Prìomh fheartan

- Inneal-stàite gun bhufradh: chan eil aig a’ cheangal ach stàit rustls agus sgeideal iuchraichean, gun dà-bhufradh chlàran a dh’fhaodas fàs.
- Gun gabhail àite nuair a tha e diomhain: tha uinneag a’ chìphir-theacsa (`rx_buf`) agus an teacsa soilleir air a chumail rè seal (`PlainBuf`) nam bloic neo-eisimeileach a thèid iarraidh mar a dh’fheumar; thèid gach fear a thoirt air ais dhan `BufPool` cho luath ’s a thèid a fhalamhachadh no nuair a bhios e diomhain, agus bidh `live_block_cnt` air ais aig 0; tòiseachaidh uinneag a’ chìphir-theacsa aig 4 KB agus fàsaidh i mar a dh’fheumar.
- Lèughadh/sgrìobhadh sruthaidh air ìre nan tacan: Bidh aon leughadh a' làimhseachadh aon taic, tha sgrìobhadh buisg mhòir air a roinneadh gu fèin-ghluasadach ann an iomadh taic agus air a ghrùpachadh gus a chur astair gu farsaing 64 KB ann an aon ghairm, tha a' chriopt-ghnàthas grùpa air a sgrìobhadh a-mach mar aon bhloca phuil tro aon `write_all`, tha an teacsa soilleir leasach bho bhuisgean beaga air a chumail chun an ath-leughaidh; nuair a tha an uinneag chumail làn cuideachd, bidh na taicean a chaidh an dì-chrioptachadh taobh a-staigh rustls air an cumail chun an ath-leughaidh cuideachd, chan eil e a' tionndadh gu feitheamh air gluais.
- Leth-dhunadh glan: air slighe fhànas a’ chleachdaiche, cuiridh `shutdown` `close_notify` an toiseach agus an uairsin dùinidh e taobh sgrìobhaidh a’ bhun-sruth; nuair a dhùineas am peir, tillidh an leughadh 0, agus ma thèid a ghearradh goirid, thèid `UnexpectedEof` a thoirt seachad.
- Sgaoileadh niùclais: fo bheachd `ktls`, tha `AsKtlsFd` an gluasaid a' rabhadh `ktls_supported()` is an ionadair talmhaidh; nuair a bhios an làmh-sgrìobhadh crìochnaichte is gun dàta a dh'fhanas, thèid na eun-taca a thoirt don `install_ktls` an taiceadair, 's e an taiceadair a chuireas a-steach kTLS. Ma chan eil am gluasad no an niùclas a' gabhail ris, thèid a chumail ann am spàs-cleachdaiche gun bhriseadh. Chan eil an crate seo a' gabhail `hio_linux_sys` gu dìreach.
- Trair is co-cheangal neoni: tha `TlsStream` a' seirbheiseachadh `AsDriverSock`, faodaidh `hio_fs::send_file` sgrìobhadh gu dìreach air an t-sruth TLS; chan eil an crate seo a' ceangal gu dìreach ris an fheart guaisg ballach sgèimh, 's faod am fuachadairean, nuair a bhios iad sgèimh, an `TcpStream` is `TlsState` fo-thu a thogail tro `into_parts` / `from_parts` 's iad a' cur thairis gu `hio_tcp::idle::IdleTcpSet` airson a chumail.
- Dàna-rèiteach ALPN: tha `alpn_protocol` a' till an t-eadar-aghaidh taghte aig an làmh-sgrìobhadh; tha àiteachd chruinn 16-phaidhir air aon loidhne a' cumail eadar-aghaidhean cumanta is eadar-aghaidhean sònraichte nach bi nas motha na 14 phaidhir, thèid eadar-aghaidhean ro fhada a thilgeil gu àiteachd bogsa tana gu dàimh, tha `TlsStream`, `TlsSplit` is `TlsState` a' fuireach slàn 's iomlan an dèidh sgaoileadh niùclais.
- Dearbhadh mearachd: tha `TlsError::Io` a' ghabhail `hio_trait::IoError` gu dìreach, chan eil seòrsaichean mearachd fo-thu is còdan tùsail air an call nuair a thèid an càradh gu `io::Error`, chan eil an tionndadh a' sguaideachd.
- Sgaradh slàn-dhùbailteach: tha `into_split_with` a' gearradh a' cheangail gu `TlsReadHalf` is `TlsWriteHalf` a rèir an dùinean a bheir an fuachadairean; tha an dà chuid a' dì-ainmeachadh gu `TlsSplit<R, W>`, a' roinn an aon staid TLS, glas aon-chridhe gach taobh, faodaidh leughadh is sgrìobhadh a dol air adhart aig an aon àm. Tha `TlsSplit` a' toirt `is_ktls_offloaded`, `user_tls_size` is `alpn_protocol`.

## Brìgh às dèidh a chur thairis air a’ chròilean

Nuair a thèid dìon chlàran a thoirt dhan chròilean, chan eil fànas a’ chleachdaiche a’ parsadh clàr TLS sam bith tuilleadh, agus tha trì eadar-dhealachaidhean a’ tighinn à sin:

- Aithnichidh agus caitheas slighe Linux kTLS rabhadh `close_notify` TLS de 2 bhait, a' tionndadh an `EIO` a thig bho dhùnadh àbhaisteach a' phuirt eile gu EOF `Ok(0)` gu glan agus a' gleidheadh na fìor `EIO` eile; tha na clàran-smachd eile nach deach an làimhseachadh (leithid `NewSessionTicket` TLS 1.3) fhathast gan nochdadh tro `EIO`; ma leughas am port eile an t-seirbheiseir às dèidh an luchdachaidh a-mach tro `recv`/`read` àbhaisteach, bu chòir `send_tls13_tickets = 0` a shuidheachadh.
- Chan urrainn dhan chròilean `close_notify` a chur a-mach leis fhèin, agus mar sin chan eil `shutdown` às dèidh a chur thairis ach a’ dèanamh leth-dhunadh TCP.
- Thèid KeyUpdate agus tasgadh-thiogaidean nan seisean a leigeil ma sgaoil còmhla ris an inneal-staid aig ìre a' chleachdaiche. Dì-chrioptachaichidh an eanchainn na clàran, cha till KeyUpdate no NewSessionTicket gu ìre a' chleachdaiche, agus chan eil eadar-aghaidh ann an kTLS airson iuchraichean ùra a stàladh; mar sin, chan eil an ceangal às dèidh an luchdachaidh a-mach a' leantainn KeyUpdate, agus chan eil e a' lorg crìoch-dìomhaireachd nan sionnas crioptachaidh nas motha; feumaidh ceanglaichean fad-ùine iad fhèin ath-thogail mus ruig iad a' chrìoch, no fuireach ann an TLS aig ìre a' chleachdaiche.

## Cruth an fhaidhle

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` agus `KtlsState`. Tha iad air an sgoltadh a rèir an dreuchd gu `connector.rs` (prìomh phuingean inntrigidh an neach-dèiligidh agus an t-seirbheiseir), `state.rs` (inneal-staid agus uinneag chlàran), `record/` (crioptachadh is dì-chrioptachadh chlàran: `mod.rs` a' sgaoileadh, `decrypt.rs` a' dì-chrioptachadh, `encrypt.rs` a' crioptachadh), `drive.rs` (stiùireadh gluasaid), `rw.rs` (gluasad leughaidh is sgrìobhaidh), `handshake.rs` (làmh-shàbhailteachd, ùrachadh agus dùnadh), `split.rs` (`TlsSplit` agus an leth-leughaidh is an leth-sgrìobhaidh), `sni.rs` (snàgadh SNI ClientHello ceum-cheum agus anailisiche earrannan), `ktls.rs` (luchdachadh a-mach don eanchainn), `idle.rs` (`TlsState` agus prìomh phuingean inntrigidh a' chuir às).
- `src/ktls.rs`: tionndadh fìor-Rust bho iuchair an trafaig gu `KtlsKey`; buinidh lorg an luchdachaidh a-mach agus stàladh an t-socaid do chùmhnant gluasaid `AsKtlsFd`, agus chan eil an crate seo ag ainmeachadh pacaid àrd-ùrlair sam bith.
- `src/error.rs`: `TlsError` agus am mapadh gu `io::Error`; tha an t-eadar-dhealachadh `Io` a' glèidheadh `hio_trait::IoError` mar a tha e.
- `examples/tls_echo.rs`: taisbeanadh coileanta de làmh-shàbhalaidh, ath-fhilleadh agus dùnadh; tha `examples/sni_resolver.rs` a' taisbeanadh làmh-shàbhalaidh far a bheil cur air ais fuasglaidh SNI a' solarachadh a' chur an còmhnaidh.

## Cleachdadh agus eadar-aghaidhean

Bidh an neach-ceannach a' cleachdadh `TlsConnector::connect`, agus bidh an fhrithealaiche a' cleachdadh `TlsAcceptor::accept`. Gabhaidh an dà chuid ri sruth sam bith a chuireas `TlsIo` an gnìomh, agus faodar an dà chuid a chlònadh; tha an `Rc<BufPool>` a thèid a thoirt seachad aig àm togail a' solarachadh uinneag do gach sruth, agus bidh e a' co-roinn an aon sheata de ath-chuairteachadh 1 Hz leis a' bhufair chridhe.

Tha `TlsIo` co-ionann ri `AsyncReadRentVec + AsyncWriteRentVec` ann an togail àbhaisteach; air Linux le `ktls` air a chur an comas, feumar `AsKtlsFd` cuideachd. Tha `TlsStream::get_ref` ag iasadachadh a' chòmhdhail bunaiteach.

Nuair a dh'atharraicheas dearbhaidean a rèir SNI, cleachd `TlsAcceptor::accept_with_resolver`. Leugh e an toiseach ClientHello a-steach do bhloc poolaichte, feumaidh e air a' ghairm-chòrdais leis an ainm-còmhnaidh a bha an cleachdaiche air a thoil, an uair sin thairg e an aon bhloc don làimhseachadh, mar sin cha leugh e an tèacs ciopairte a-rithist. Nuair a thilleas `None` bhon ghairm-chòrdais, cuiridh e an ceangal dheth le `TlsError::NoCertificate`.

Tha an eisimpleir a leanas a' freagairt ri `examples/sni_resolver.rs`:

```rust
//! A' pàrsadh cruth-àireachd an t-seirbheisair bho SNI ceangal TLS maoineachaidh.
//!
//! Chaidh na dearbhaidean a chruthachadh taobh a-staigh a' phròiseis, faodaidh a' ghairm-chòrdais ainm-còmhnaidh an cleachdaiche fhaicinn, tha an seirbheisair a' leughadh barr-dhàta
//! a' dèanamh an ceangail dheth. Tha an t-ùine gu lèir a' ruith air cùl-taobh cuimhne a tha dearbhichte.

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

/// Ainm an t-seirbheisair a tha air a ghliùdadh le dearbhadh fhèin-sgrìobhte.
const SERVER_NAME: &str = "tenant.example.com";

/// Bàit a chur an cleachdaiche.
const PAYLOAD: &[u8] = b"ping";

/// A' togail cruth-àireachd an cleachdaich is an t-seirbheisair airson an aon dhearbhadh fhèin-sgrìobhte.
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

`parse_client_hello_sni` a' cur an aon phàrsair sreath air bhog, airson sreath `CRYPTO` QUIC a chleachdadh a-rithist: cuir a-steach corp an làimhseachaidh ClientHello (gun aon bhàit-seòrsa is trì bàit-fad), leugh an toiseach ainm DNS.

Tha pòlasa geàrdain a' còrdadh air an neach-cuairteachaidh, bheir [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) geàrdan dearbhaidean aon-chnùich os cionn a' ghaidh seo.

Airson cur thairis air a’ chròilean a chur an comas, cuir an toiseach tarraing a-mach iuchraichean an comas, agus an uairsin cuir feart `ktls` an comas ann an togail Linux:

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

## Cùis oifloadad a' cherniel

`TlsStream::ktls_state()` a' toirt seachad càit a bheil an ceangal seo air a dhol, `is_ktls_offloaded()` co-ionann ri `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: tha e fhathast TLS ann am modh cleachdaiche an-dràsta — chan eil `ktls` anns an togail, chan urrainn don sgaoileadh brùth-dhealbh lom fhaighinn, chan eil modull `tls` aig a' cherniel, no tha stàit-mhainn a' chleachdaiche a' cur còighean air teachdaireachdan nach eil air an fhalamhachadh;
- `CipherUnsupported`: chan eil cruth teacsa cerniel aig a' phasgan ciopair a chaidh a choimeasgachadh, eadhon ged a tha e comasach air a' cherniel pasganan eile a dh'oifload, bidh e fhathast ann am modh cleachdaiche;
- `Offloaded`: tha a' cherniel a' ghabhail smachd air dìon teacsa, chaidh stàit-mhainn a' chleachdaiche a sgaoileadh;
- `Failed`: chaidh seachdain a' chrioch a ghabhail air stàit-mhainn a' chleachdaiche ach dh'fhaillig an stàladh, bidh an ceangal a' cur mearachd a rèir `ConnectionAborted` bho seo a thaobh.

`hio_trait::Cap::ktls` a' mìneachadh "ri fhaotainn aig àm co-thaobh is aig àm sgrùdaidh", `KtlsState` a' mìneachadh "càit a bheil an t-sreath seo a' dol gu fìrinn", na cleachd iad 'nan aon. `USER_TLS_SIZE` is e cuìme bàit stàit-mhainn ceangal ann am modh cleachdaiche, `user_tls_size` a' toirt seachad an cur-a-steach is ann a th' ann an-dràsta, 0 às deidh oifload.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` is `ktls_key_of_raw` a' cur air bhog iomlaid bho bharr rustls, pasgan ciopair is crioch siubhail gu riochd kTLS; chan eil iad air an cleachdadh ach aig àm a bhith a' togail paramaidhean stàlaidh taobh an draibhear.

Às dèidh `alpn_protocols` a shuidheachadh ann an rèiteachadh rustls, faodar toradh a’ chòrdaidh a cheasnachadh cho luath ’s a thèid an crathadh-làimhe a chrìochnachadh:

```rust
let proto = tls.alpn_protocol();
```

## Sgaradh leughaidh is sgrìobhaidh

Nuair a bhios an crathadh-làimhe seachad, faodar `TlsStream` a sgaradh na dà leth, gus leughadh is sgrìobhadh adhartachadh fa leth:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Chan eil `into_split_with` a’ gabhail ach aon `FnOnce(S) -> (R, W)`, agus mar sin chan eil an sreath TLS an crochadh air seòrsa socaid sònraichte; obraichidh dùineadh sam bith a bhios comasach air an còmhdhail a sgaradh.

Bidh an dà leth a’ co-roinn stàit TLS agus geataichean aon-chròileig airson an dà chomhair: chan eil leughadh a’ chìphir-theacsa a’ gabhail ach geata an leughaidh, chan eil cur chlàran a’ gabhail ach geata an sgrìobhaidh, agus nuair a bhios aon taobh a’ feitheamh ris an lìonra, faodaidh an taobh eile a bhith a’ cur fhathast. Tha `is_ktls_offloaded`, `user_tls_size` agus `alpn_protocol` aig gach leth. Às dèidh an sgaraidh, gheibhear freagairt ALPN à tasgadan aon bhaidht, agus cha toir `TlsStream` aithris air pròtacailean seach `h2` agus `http/1.1` ach ro an sgaradh.

Tha an eisimpleir iomlan so-ruith a leanas a’ freagairt ri `examples/tls_echo.rs`:

```rust
//! A' seòladh barr-dhàta air ais le sealladair TLS is cleachdaiche TLS.
//!
//! Tha an prògram a' ruith air cùl-taobh cuimhne a tha dearbhichte: chaidh na dearbhaidean a chruthachadh taobh a-staigh a' phròiseis, tha làimhseachadh gach taobh air a dhèanamh le aon-chleachdaiche
//! a' dèanamh sgrùdaidh, mar sin tha fad a' bharr a chaidh a chlòadh co-ionann air platfòrm sam bith.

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

/// Ainm an t-seirbheisair a tha air a ghliùdadh le dearbhadh fhèin-sgrìobhte.
const SERVER_NAME: &str = "localhost";

/// Àireamh nan bàit a chur an cleachdaiche is a dh'fheumas a dhol air ais.
const PAYLOAD_LEN: usize = 64 * 1024;

/// A' togail cruth-àireachd an cleachdaich is an t-seirbheisair airson an aon dhearbhadh fhèin-sgrìobhte.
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
    // Gabh an seirbheisair ceangal, leugh barr-dhàta is cuir e air ais mar a bha e.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Cuir an cleachdaiche dheth an toiseach; ron sin, faodaidh dàta a chaidh a shoilleireachadh a leughadh fhathast.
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

    // Tha fios mu dhùnadh an cleachdaiche a' cur an uachd air leughadh an t-seirbheisair, bidh an seirbheisair
    // a' cur fios dhùnaidh aige fhèin.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Mion-sgrùdadh air cothromachd

${ ./bench/detail.md }
