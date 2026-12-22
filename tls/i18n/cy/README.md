# hio_tls

Haen TLS hio. Mae'n gyrru'n uniongyrchol peiriant cyflwr heb bfas [rustls](https://docs.rs/rustls), yn gweithredu ar unrhyw lif `AsyncReadRentVec + AsyncWriteRentVec`, ac nid yw bellach yn cadw bfas derbyn ac anfon 16 KB bob cysylltiad.

Ar ôl i'r cyfrwydd gael ei darllen i bloc yn y pool cynhwysydd, caiff ei drosglwyddo i rustls yn lleol; ysgrifennir y clirwydd wedi'i ddatgwrithynnu'n uniongyrch i gynhwysydd y galwr; unwaith y caiff bloc ei ddefnyddio'n llawn, caiff ei dychwelyd i'r pool yn syth. Nid yw cysylltiadau cadw byw gwaedog yn cymryd unrhyw bloc cynhwysydd; mae maint y machine cyflwr gofod defnysswr tua 1.2 KB.

Nid yw'r nodwedd yn cael ei chychlychu'n rhagosodedig. Ar Linux, ar ôl galluogi `ktls`, caiff allweddau derbyn ac anfon eu rhoi i'r cais wrth i'r nwyddelwaith gwblhau: mae diogelwch cofnod yn symud i mewn i'r sŵc, mae gorffwedd TLS modd defnyddiwr yn gostwng i 0, ac mae anfonwyr zero-copy fel `send_file` yn gallu gweithredu'n uniongyrchol ar y cysylltiad wedi'i amgrydod. Mae `ktls_compiled()` yn adrodd amser cyfanswyr a oes gan y adeilad presennol y gallu hwn, heb archwilio'r cais.

## Archwilio Perfformiad

${ ./bench.md }

## Nodweddion craidd

- Machine cyflwr heb bffer: dim ond cyflwr a thabl allwyddion rustls y mae'r cysylltiad yn cadw, heb gynhwysydd dwbl record cynnyddol.
- Gwaedog sero: mae ffynhonnell cyfrwydd (`rx_buf`) a chynhwysydd clirwydd dros dro (`PlainBuf`) yn ddau floc annibynnol a elir eu hawlio ar ddiofyn; pan fydd un yn wag neu'n gwaedog, caiff ei dychwelyd i `BufPool` yn syth, `live_block_cnt` yn dychwelyd i 0; mae ffynhonnell cyfrwydd yn dechrau o 4 KB ac yn tyfu ar ddiofyn.
- Darllen/ysgrifennu llifo ar lefel cofnod: mae darllen unigol yn prosesu cofnod unigol, mae ysgrifeniadau mewn buffor mawr yn cael eu hanad yn awtomatig i nifer o gofnodau ac eu batchu mewn galwad unigol i anfon hyd at 64 KB, mae'r testun cryfedig wedi'i fatchu yn cael ei ysgrifennu all fel un bloc poel trwy un galwad `write_all`, mae gwedd y testun clir mewn buffor bach yn cael ei chadw dros dro hyd at y darllen nesaf; pan fydd y ffenestr stagio hefyd yn llawn, mae cofnodau a ddatgwrithiwyd o fewn rustls hefyd yn cael eu dal hyd at y darllen nesaf, yn hytrach na throi i aros am drawsforiad.
- Hanner-cau glân: mae `shutdown` y llwybr gofod defnysswr yn anfon `close_notify` yn gyntaf ac yn cau'r cyfeiriad anfon craidd; ar olgorffennu i'r gwrthwyneb cau, dychweliwch 0 ar darllen, a pherthyn `UnexpectedEof` os torri.
- Dargylchu'r cais: dan y nodwedd `ktls`, mae `AsKtlsFd` y trosglwyddiad yn adrodd `ktls_supported()` a'r disgrifiwr gwreiddiol; pan fo'r nwyddelwaith wedi cwblhau ac wedi bod dim data gweddilliol, rhoddir allweddau i `install_ktls` y gyrrwr, sy'n gosod kTLS. Os na gefnoga y trosglwyddiad na'r cais, mae'n aros yn ddiweddol yn y modd defnyddiwr. Nid yw'r crae hwn yn dibynnu'n uniongyrchol ar `hio_linux_sys`.
- Trawsddan ac unigoldeb sero: mae `TlsStream` yn cyrru `AsDriverSock`, gall `hio_fs::send_file` sgrifennu'n uniongyrchol ar y llif TLS; nid yw'r crae hwn yn cymysgu'n uniongyrchol â'r nodwedd gwyli batch yn anweithred, gall yr alwr gymryd `TcpStream` a `TlsState` gwreiddiol trwy `into_parts` / `from_parts` pan fo yn anweithred a'u rhoi i `hio_tcp::idle::IdleTcpSet` i eu rheoli.
- Negodi ALPN: mae `alpn_protocol` yn dychwelyd y protocol cymwriaeth a ddewiswyd yn y nwyddelwaith; storfa 16 beit compact yn cynnwys protocols cyffredin a protocols personol na fyddant yn fwy na 14 beit, protocols gormodol yn ailgroddi'n awtomatig i storfa bocs tynnol; mae `TlsStream`, `TlsSplit` a `TlsState` yn aros yn lawn ar ôl dargylchu'r cais.
- Fidélité gwall: mae `TlsError::Io` yn cario `hio_trait::IoError` yn uniongyrchol; nid yw math y gwall gwreiddiol na'r cod gwreiddiol yn cael eu colli wrth eu mapio i `io::Error`, ac nid yw'r trawsnewidiad yn gweithredu.
- Rhannu llawn-dwbl: mae `into_split_with` yn rhannu'r cysylltiad i `TlsReadHalf` a `TlsWriteHalf` yn ôl yr orolun a ddarperir gan yr alwr; mae'r ddau yn datcanfon i `TlsSplit<R, W>`, yn rhannu un cyflwr TLS, gadael un sianel un-ner bob cyfeiriad, gall darllus a sgrifennu symud ymlaen ar yr un pryd. Mae `TlsSplit` yn darparu `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`.

## Semanteg ar olgorffennu oflaidio craidd

Ar olgorffennu rhoi amddiffyn record i'r craidd, nid yw gofod defnysswr yn dadansoddi unrhyw record TLS, ac mae hyn yn creu tri gwahaniaeth:

- Mae llwybr kTLS Linux yn adnabod ac yn defnyddio alert `close_notify` TLS 2 beit, yn cychwynnol yn glen i `EIO` a gynhyrchwyd gan orfod caiff pen arall i `Ok(0)` EOF tra bod yn cadw `EIO` go iawn eraill; cofnodau rheolydd heb eu prosesu eraill (fel `NewSessionTicket` TLS 1.3) yn dal i gael eu ddatgelu trwy `EIO`. Os bydd gweinydd wedi'i dargyllu'n cael ei darllen gan ben arall drwy `recv`/`read` arferol, dylid gosod `send_tls13_tickets = 0`.
- Ni all y craidd anfon `close_notify` yn annibynnol; mae `shutdown` ar olgorffennu oflaidio'n gwneud hanner-cau TCP yn unig.
- Mae KeyUpdate a chyleg tgedell sesyn yn cael eu rhyddhau gyda pheriant cyflwr modd defnyddiwr. Mae'r cais yn datgrydio cofnodau; ni fydd `KeyUpdate` na `NewSessionTicket` yn dychwelyd i modd defnyddiwr, ac nid oes rhyngwyneb kTLS ar gyfer gosod allweddi newydd. Felly, ni fydd cysylltiad wedi'i dargyllu yn dilyn `KeyUpdate`, na'n olrhain terfyn diogelwch y dull cryfodd; rhaid i gysylltiadau hirtermau eu haddasu'n ddiofyn cyn cyrraedd y terfyn, neu gadw yn TLS modd defnyddiwr.

## Cynllun Ffeiliau

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` a `KtlsState`. Wedi'u rhannu yn ôl swyddogaeth i `connector.rs` (porth mewn cleient a gweinydd), `state.rs` (periant cyflwr a thudalennau cofnod), `record/` (amgryd a datgryd cofnodau: `mod.rs` dosbarthu, `decrypt.rs` datgryd, `encrypt.rs` amgryd), `drive.rs` (gyrrwr trosglwyddiad), `rw.rs` (trosglwyddiad darllen a sgrifennu), `handshake.rs` (nwyddelwaith, adnewyddu a chau), `split.rs` (`TlsSplit` a hanner darllen a sgrifennu), `sni.rs` (sniffing SNI ClientHello cynyddol a deodeirnydd tranch), `ktls.rs` (dargylchu cais), `idle.rs` (`TlsState` a phorth mewn allgroes a phellgroes).
- `src/ktls.rs`: trawsnewidiad pur Rust o allweddi llif i `KtlsKey`; archwilio dargylchu a gosod sŵc yn perthyn i gyfansoddiad trosglwyddiad `AsKtlsFd`, nid yw'r crae hwn yn enwi pecynnau platfform.
- `src/error.rs`: `TlsError` a'i mapio i `io::Error`; mae'r newidyn `Io` yn cadw `hio_trait::IoError` fel y mae.
- `examples/tls_echo.rs`: dangosfa lawn o nwyddelwaith, adlewyrchu a chau; mae `examples/sni_resolver.rs` yn dangos nwyddelwaith sy'n darparu cyfansoddiad drwy galw yn ôl datgloi SNI.

## Defnyddio ac Rhyngwynebau

Mae cleientiaidd yn defnyddio `TlsConnector::connect`, ac mae gweinyddion yn defnyddio `TlsAcceptor::accept`. Mae'r ddau yn derbyn unrhyw lif sy'n gweithredu `TlsIo`, ac fe'u gellir cloneiddio; mae'r `Rc<BufPool>` a drostyddir wrth adeiladu yn darparu porthllwyn i bob lif, yn rhannu'r un gylchredullun gadael 1 Hz â'r ffes gangen.

Mae `TlsIo` yn gyfystyr â `AsyncReadRentVec + AsyncWriteRentVec` mewn adeiladu arferol; ar Linux gyda `ktls` wedi'i galluogi, mae'n gofyn am `AsKtlsFd` hefyd. Mae `TlsStream::get_ref` yn bori y trosglwyddiad gwreiddiol.

Pan fydd tystiolaethau yn amrywio yn ôl SNI, defnyddiwch `TlsAcceptor::accept_with_resolver`. Mae'n darllen y ClientHello cyntaf i floc cynilo, yn aros am y callgofnodiad dadansoddi gan ddefnyddio enw gwesteiwr y cleient, ac yna'n pasio'r un bloc i'r cydweithio llaw, felly ni ad-darllenir y data amgryptiedig. Pan fydd y callgofnodiad yn dychwelyd `None`, caiff y cysylltiad ei orfod i ben gyda `TlsError::NoCertificate`.

Mae'r enghraifft ganlynol yn cyfateb i `examples/sni_resolver.rs`:

```rust
//! Dadansoddi cyfluniad gweinydd o SNI cysylltiad TLS modelaidd.
//!
//! Cynhyrchir tystiolaethau o fewn y broses; gall y callgofnodiad dadansoddi weld enw gwesteiwr y cleient, ac ar ôl i'r gweinydd ddarllen llwyth,
//! cau'r cysylltiad. Rhedegir y broses gyfan ar gefnfor cof penderfynol.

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

/// Enw gweinydd sydd ar y tystiolaeth hunan-lofnodedig.
const SERVER_NAME: &str = "tenant.example.com";

/// Byciau a anfonir gan y cleient.
const PAYLOAD: &[u8] = b"ping";

/// Cyfluniadau cleient a gweinydd ar gyfer yr un tystiolaeth hunan-lofnodedig.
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

Mae `parse_client_hello_sni` yn datgelu'r un dadansoddwr slice, ar gael i lif `CRYPTO` QUIC ei aildddefnyddio: pasio corff cydweithio llaw ClientHello (heb y math un-ait na hyd tair-ait), darllen yr enw DNS cyntaf.

Mae strategaeth cyflenwi tystiolaethau yn gyfrifoldeb y galwch; mae [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) yn darparu cyflenwad tystiolaethau craidd sengl ar y crocyn hwn.

I gychwynnu oflaidio craidd, agor tynnu allwyddion yn gyntaf, yna chychwynnu eiddon `ktls` mewn adeiladu Linux:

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

## Statws dadlwytho craidd

Mae `TlsStream::ktls_state()` yn dangos pa gam y mae'r cysylltiad hwn wedi'i gyrraedd; mae `is_ktls_offloaded()` yn gyfwerth â `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: yn dal yn TLS ar lefel defnyddiwr—nid oes `ktls` yn y fersiwn, na gellir cael disgrifwyr noeth trwy'r trosglwyddiad, nid oes modiwle `tls` ar y craidd, neu mae peiriant cyflwr defnyddiwr yn dal recordiau heb eu gwaredu;
- `CipherUnsupported`: nid oes fformat record craidd ar gyfer y set cyfrineiddio a gytunwyd; hyd yn oed os gall y craidd ddadlwytho setiau eraill, mae'n aros ar lefel defnyddiwr;
- `Offloaded`: mae'r craidd wedi ymgymryd â diogelu recordiau; mae peiriant cyflwr defnyddiwr wedi'i ryddhau;
- `Failed`: mae'r groesbennu allweddol wedi cymryd peiriant cyflwr defnyddiwr ond mae'r gosodiad wedi methu; o hynny ymlaen, mae'r cysylltiad yn adrodd gwall `ConnectionAborted`.

Mae `hio_trait::Cap::ktls` yn disgrifio "ar gael yn ystod cyfieithu a phrofiant", tra bod `KtlsState` yn disgrifio "pa gam y mae'r lif hwn wedi'i gyrraedd mewn gwirionedd"; peidiwch â'u cymysgu. Mae `USER_TLS_SIZE` yn ffin uchaf byciau peiriant cyflwr cysylltiad defnyddiwr, a mae `user_tls_size` yn dychwelyd maint presennol y lif; ar ôl dadlwytho, mae'n 0.

Mae `ktls_version`, `ktls_cipher`, `ktls_key_of_secret` a `ktls_key_of_raw` yn datgelu trosi fersiwn rustls, set cyfrineiddio ac allwedd traffig i gynrychioliad kTLS; dim ond wrth adeiladu paramedrau gosod ochr y gyriant y defnyddir nhw.

Ar olgorffennu gosod `alpn_protocols` mewn cyflwyniad rustls, gellir ymchwilio canlyniadau negodyrru ar olgorffennu'r cyflwyniad:

```rust
let proto = tls.alpn_protocol();
```

## Sgorio darllen/anfon

Ar olgorffennu'r cyflwyniad, gellir rhannu `TlsStream` yn ddwy hanner, gan ganiatáu i ddarllen a hysgrifennu symud ymlaen yn annibynnol:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Mae `into_split_with` yn derbyn un `FnOnce(S) -> (R, W)` yn unig, felly nid yw haen TLS yn dibynnu ar fath seig benodol; gall unrhyw cais sy'n gallu rhannu'r trosglwyddiad weithredu.

Mae'r ddwy hanner yn rhannu cyflwr TLS a gât un-choer ar gyfer pob cyfeiriad: nid yw darllen cyfrwydd yn cymryd y gât darllen yn unig, nid yw anfon record yn cymryd y gât anfon yn unig, ac os yw un pen yn aros am y rhwydwaith, gall yr arall anfon. Mae pob hanner yn cynnig `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`. Mae ALPN wedi'i rannu'n cael ei ateb gan grynhyddiad un-byte; ni chaiff protocols eraill naill i `h2` a `http/1.1` eu hysbysu ond gan `TlsStream` cyn rhannu.

Mae'r enghraifft ddadansoddiad llawn canlynol yn cyfateb i `examples/tls_echo.rs`:

```rust
//! Ailadrodd llwyth drwy wrandawnydd TLS a chleient TLS.
//!
//! Rhedegir y rhaglen ar gefnfor cof penderfynol: cynhyrchir tystiolaethau o fewn y broses, a chydweithio llaw y ddwy ochr yn cael eu gwrando gan weithredydd un craidd
//! drwy bwllo ymlaen, felly mae hyd y llwyth a argraffir yn gyson ar bob platfform.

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

/// Enw gweinydd sydd ar y tystiolaeth hunan-lofnodedig.
const SERVER_NAME: &str = "localhost";

/// Nifer y byciau a anfonir gan y cleient ac a ddisgwylir cael eu hailadrodd.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Cyfluniadau cleient a gweinydd ar gyfer yr un tystiolaeth hunan-lofnodedig.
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
    // Mae'r gweinydd yn derbyn cysylltiad, yn darllen llwyth ac yn ei hailadrodd yn union fel y maen.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Mae'r cleient yn cau yn gyntaf; cyn hynny, mae data ailadrodd yn dal i fod yn ddarllenadwy.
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

    // Mae hysbysiad cau'r cleient yn gorffen darllen y gweinydd; cyn cau'r trosglwyddiad,
    // mae'r gweinydd yn anfon ei hysbysiad cau ei hun.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Manylion gwerthusiad perfformiad

${ ./bench/detail.md }
