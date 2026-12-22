# hio_tls

Sraith TLS hio. Rialaíonn sé go díreach meaisín-staid gan bhufair [rustls](https://docs.rs/rustls), ag rith ar aon sruth `AsyncReadRentVec + AsyncWriteRentVec`, gan tuilleadh buafair chur-ghabhála 16 KB a choinneáil i gcónaí do gach nasc.

Luithtar criptiúchan isteach i mbloc ó phol caighnéad agus seoltar ina suí chuig rustls le haghaidh próiseála; scríobhtar an t-ianas díreach isteach i gcomhordan an glaoigh; aistrítear an bloc ar ais don phol láithreach nuair a bhíonn sé ag críoch. Níl aon bhloc caighnéid ag ceangail rianaíochta foighidigh, agus tá meaisín staid i spás an úsáideora thart ar 1.2 KB.

Ní ghnóthaítear an ghné go réamhshocraithe. Ar Linux, nuair a chuirtear `ktls` ar feabhas, aistítear na heochracha cinn-tarchuir agus cinn-glacachta don chroí mar a chríochnaítear an lámhchuing: aistrítear cosaint na dtaifead isteach sa sliotán, laghdaítear cuimhne TLS an tsuíomh úsáideora go 0, agus is féidir le seolaithe gan chóipeáil ar nós `send_file` feidhmiú go díreach ar an nasc criptithe. Tuairiscíonn `ktls_compiled()` ag an am comhadhúcháin an bhfuil an cumas seo ag an tógáil reatha, gan an croí a fheistiú.

## Meastar feidhmíochta

${ ./bench.md }

## Príomhghnéithe

- Meaisín staid gan chomhordan: ní choinníonn an ceangal ach staid agus táblaí eochrach rustls, gan chomhordan taifid dhúbailte a fheabhsú.
- Gníomhaíocht nialasamhach nuair atá an ceangal foighidigh: is iad an fuinneog chriptíochta (`rx_buf`) agus an t-ianas idirthimpeall (`PlainBuf`) dhá bhloc neamhspleách a dhéantar iarratas orthu ar an bhféachas, agus aistrítear gceann acu ar ais chuig `BufPool` láithreach nuair a bhíonn sé folamh nó foighidigh, agus athghabhann `live_block_cnt` 0; feabhsaíonn an fuinneog chriptíochta ó 4 KB de réir iarrатаis.
- Caint agus scríobh sruthúla ar leibhéal taifeachta: léann aon léamh amháin taifeach amháin; roinntear scríobh buafair mhóra go huathoibríoch ina roinnt taifseacha agus seoltar iad go gairmiúil, suas le 64 KB, laistigh d'aghaidís amháin; scríobhtar an chriptitheacht gairmiúil amach mar bhloc aonair den phúl trí `write_all` amháin; stóráiltear an fíric phláin ó bhufair bheag go dtí an chéad léamh eile; nuair a bhíonn fuinneog stórála líonta freisin, fanann na taifigh dhí-chriptithe laistigh de rustls go dtí an chéad léamh eile, ní thiontaíonn siad go feachtar ar aistrithe.
- Leath-dhúnmaireacht ghlan: ar an bpointe in-spás-úsáideora, sheolann `shutdown` `close_notify` ar dtús ansin dúnnann sé treo an scríobh bunaithe; tar éis don chomhpháirtí dúnmhaireacht a dhéanamh, ariseann an léamh 0, má tá gearradh, tuairtear `UnexpectedEof`.
- Díchódú croí: faoi ghné `ktls`, tuairiscíonn `AsKtlsFd` an tarchur `ktls_supported()` agus an tuairiscíora nocht; nuair a bhíonn an lámhchuing críochnaithe agus gan sonraí fágtha, aistítear na heochracha chuig `install_ktls` an tiománaí, a shuiteálann kTLS. Mura dtacaíonn an tarchur ná an croí leis, fanann sé gan chúibheas sa tsuíomh úsáideora. Ní bhraitheann an crate seo go díreach ar `hio_linux_sys`.
- Pasáid tréchosaitheach agus cúpláil nialasach: aistríonn `TlsStream` `AsDriverSock`, agus is féidir `hio_fs::send_file` a scríobh go díreach ar an tsruth TLS; ní chomhcheanglaíonn an crate seo go díreach gné an chluasaithe bhallaithe inamhainn, agus is féidir leis an gcurtaoir na réadaí bunaidh `TcpStream` agus `TlsState` a fháil ar ais trí `into_parts` / `from_parts` agus iad a thabhairt don `hio_tcp::idle::IdleTcpSet` chun a bheith á gcur á n-ordú.
- Comhairle ALPN: aistríonn `alpn_protocol` an prótacal feidhmiúil a roghnaíodh sa lámhchuing; stóráiltear prótacail ginearálta agus prótacail saincheapthe atá níos lú ná 14 mbhitéar go dlúth i stóráil inlíne 16 mbhitéir; má tá prótacal níos faide, aistítear go huathoibríoch chuig stóráil bhosca tanaí, agus coinnítear `TlsStream`, `TlsSplit` agus `TlsState` go hiomlán fiú tar éis an díchodú croí.
- Fírinneacht earráide: iompraíonn `TlsError::Io` `hio_trait::IoError` go díreach; ní chailleann cineálacha earráide bunaidh ná a gcóid bhunaidh nuair a mhapáiltear iad go `io::Error`, agus ní dhéanann an t-aistriúchán aon mhaisniú.
- Scoilteadh lán-dhúbailte: roinneann `into_split_with` an nasc ina `TlsReadHalf` agus `TlsWriteHalf` de réir an ghnosach a sholáthraíonn an curtaoir; déantar gach ceann acu a thabhairt faoi `TlsSplit<R, W>`, roinneann siad an chine TLS chéanna, le geata aon-chroí do gach treo, agus is féidir le léamh agus uras a bheith ag dul ar aghaidh ag an am céanna. Soláthraíonn `TlsSplit` `is_ktls_offloaded`, `user_tls_size` agus `alpn_protocol`.

## Ciall tar éis dhealaithe don chroisme

Nuair a sheoltar cosaint taifid don chroisme, ní dhéanann spás an úsáideora aon taifid TLS a pharsaigh a thuilleadh, ón méid a bhfuil trí dhifríocht ann:

- Aithníonn agus úsáideann an bealach Linux kTLS rabhadh `close_notify` 2 bhitéar TLS, agus comhcheanglaíonn sé `EIO` a ghineann dúnta gnáth an chéile eile go glan ina EOF `Ok(0)` agus coinníonn é `EIO` fíor eile; nochtar taifid rialaithe eile nach bhfuil láimhsithe (ar nós `NewSessionTicket` in TLS 1.3) fós trí `EIO`. Má úsáideann an taobh eile `recv`/`read` ginearálta chun léamh a dhéanamh tar éis díchodú, ba chóir don fhreastalaí `send_tls13_tickets = 0` a shocrú.
- Ní féidir leis an gcroisme `close_notify` a sheoladh go gníomhach, ní dhéanann `shutdown` in-dealtaithe ach leath-dhúnú TCP.
- Scaoilaítear KeyUpdate agus taise ticéid seisiúin in éineacht leis an mheaisín staid sa tsuíomh úsáideora. Déanann an croí na taifid a dhí-chrioptiú; ní fhilleann `KeyUpdate` ná `NewSessionTicket` ar an tsuíomh úsáideora, agus níl aon chúis ar aon eochair nua a shuiteáil in kTLS, mar sin ní leanann an nasc tar éis díchodú `KeyUpdate`, agus ní leanann sé teorainneacha rúndachta an tseicnéit chriptiúcháin; caithfidh nasc fadtéarmach é a athchruthú féin sula sroichteann sé an teorainn, nó é a choimeád i TLS suíomh úsáideora.

## Leagan amach comhad

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` agus `KtlsState`. Roinntear de réir gníomhaireachta ina `connector.rs` (iontair do chliaint agus don fhreastalaí), `state.rs` (meaisín staid agus fuinneog taifid), `record/` (crioptiú agus dí-chrioptiú taifid: `mod.rs` a riail, `decrypt.rs` chun dí-chrioptiú, `encrypt.rs` chun crioptiú), `drive.rs` (tiománaí tarchur), `rw.rs` (tarchur léamh-urais), `handshake.rs` (lámhchuing, nuashonrú agus dúnta), `split.rs` (`TlsSplit` agus leathanna léamh-urais), `sni.rs` (scamall SNI ClientHello méadaitheach agus parséir scoilte), `ktls.rs` (díchodú croí), `idle.rs` (`TlsState` agus iontair chun a bheith á dtearrad agus a bheith á gcomhtháthú).
- `src/ktls.rs`: aistriúchán Rust glan ón eochair trafaic go `KtlsKey`; baineann tástáil díchodú agus suiteáil sliotáin le conradh tarchur `AsKtlsFd`, agus ní ainmniúnn an crate seo aon phacáiste ardáin.
- `src/error.rs`: `TlsError` agus an mhapa go `io::Error`; coinníonn an athróg `Io` `hio_trait::IoError` mar atá sí.
- `examples/tls_echo.rs`: taispeánach iomlán ar lámhchuing, aiseolas agus dúnta; taispeánann `examples/sni_resolver.rs` lámhchuing a fhaigheann socrúchán ón gárran chuirim SNI.

## Úsáid agus eanga

Úsáideann an cliant `TlsConnector::connect`, agus úsáideann an freastalaí `TlsAcceptor::accept`. Glacann an dá cheann le haon sruth a chomhlíonann `TlsIo`, agus is féidir iad a dhúbailt; soláthraíonn an `Rc<BufPool>` a rogtar ag tógáil fuinneog do gach sruth, ag roinnt an chéanna córais aisiompail 1 Hz leis an mbhufar lárnach.

I dtógáil ginearálta, is ionann `TlsIo` agus `AsyncReadRentVec + AsyncWriteRentVec`; ar Linux agus `ktls` ar feabhas, álagar `AsKtlsFd` freisin. Iaschaíonn `TlsStream::get_ref` an tarchur bunaidh.

Nuar a athraíonn an teastas de réir SNI, úsáidtear `TlsAcceptor::accept_with_resolver`. Léann sé an chéad ClientHello isteach i mbloc bhunachra, fanann sé le haghaidh an t-athchumraíocht parsála ag baint úsáide as an t-ainm óstáin a thug an cliant, agus ansin seolann sé an bloc céanna chuig an nglacadh láimhe, mar sin ní léitear an crioptéacs arís. Nuair a thugann an t-athchumraíocht parsála `None` ar ais, críochnaítear an nasc le `TlsError::NoCertificate`.

Freagraíonn an sampla seo do `examples/sni_resolver.rs`:

```rust
//! Ag parsáil socrúcháin an fhreastalaí ó SNI nasc TLS bréige.
//!
//! Cruthaítear an teastas laistigh den phróiseas; féadann an t-athchumraíocht parsála an t-ainm óstáin a thug an cliant a fheiceáil, agus tar éis don fhreastalaí péiread amháin a léamh
//! scriosann sé an nasc. Ritear an próiseas iomlán ar chúlra cuimhne cinntitheach.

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

/// An t-ainm freastalaí atá ag an gcertaist féin-sinseáilte.
const SERVER_NAME: &str = "tenant.example.com";

/// Na beidbithe a sheolann an cliant.
const PAYLOAD: &[u8] = b"ping";

/// Ag tógáil socrúcháin chliaint agus fhreastalaí le céanna chertaist féin-sinseáilte.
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

Nochtann `parse_client_hello_sni` an pearsantóir sleamhnáin chéanna, ionas gur féidir le sruth `CRYPTO` QUIC é a athúsáid: tugtar isteach corp glacadh láimhe ClientHello (gan beidbithe cineáil ná trí bheidbit fad), agus léitear an chéad ainm DNS.

Is é an t-úsáideoir atá freagrach as an straitéis taisce; soláthraíonn [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) taisce chertaist aon-chroí os cionn an ghreim seo.

Chun dhealú don chroisme a chumasú, oscail tarrnaingt eochrach ar dtús, ansin cumasaigh an ghné `ktls` i tógáil Linux:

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

## Staid dhíluchtaithe an chroíleagain

Tugann `TlsStream::ktls_state()` le fios cé chéad chéim a shroich an nasc seo; tá `is_ktls_offloaded()` coibhneasta le `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: Fós TLS i staid an úsáideora — níl `ktls` san tógáil, ní féidir leis an trasnú neamhchóirithe a fháil, níl modúl `tls` ag an gcroíleagan, nó tá taifeadtaí neamhfholmhnithe fós sa mheaisín staid staid an úsáideora;
- `CipherUnsupported`: Níl formáid taifeadtaí croíleagain ag an sraith chriptithe a comhaontaíodh; fiú más féidir leis an gcroíleagan sraitheanna eile a dhíluchtú, fanann sé i staid an úsáideora;
- `Offloaded`: Tá an croíleagan tar éis smacht a ghlacadh ar chosaint na dtaifeadtaí, agus tá meaisín staid staid an úsáideora scaoilte;
- `Failed`: Bhain an t-idirbhualadh eochracha meaisín staid staid an úsáideora de, ach theip ar an tsuiteáil; ó shin ar aghaidh, tuairiscítear an nasc mar `ConnectionAborted`.

Léiríonn `hio_trait::Cap::ktls` "ar fáil ag am an chomhchlúdaithe agus ag am na tástála", agus léiríonn `KtlsState` "cé chéad chéim a shroich an sruth seo i ndáiríre"; ná cuir an dá cheann in éineacht. Is é `USER_TLS_SIZE` uasteorainn bhaidbithe meaisín staid nasc staid an úsáideora, agus tugann `user_tls_size` an méid atá á úsáid ag an sruth faoi láthair ar ais; is é 0 é tar éis an díluchtaithe.

Nochtann `ktls_version`, `ktls_cipher`, `ktls_key_of_secret` agus `ktls_key_of_raw` tiontú leagan rustls, sraith chriptithe agus eochracha tráchta go léiriú kTLS; ní úsáidtear iad ach agus paraiméadair suiteála taobh tiománaí á gcruthú.

Tar éis `alpn_protocols` a shocrú i gcumraíocht rustls, is féidir toradh an chomhaontaithe a iarrtar nuair a bhíonn an lámhacháil críochnaithe:

```rust
let proto = tls.alpn_protocol();
```

## Scoilt léamh/scríobh

Tar éis an lámhachála, is féidir `TlsStream` a scoilteadh ina dhá leath, chun léamh agus scríobh a ligean dul ar aghaidh go neamhspleách:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Ní ghlacann `into_split_with` ach dul-asc amháin `FnOnce(S) -> (R, W)`, mar sin ní bhraitheann an sraith TLS ar chineál soicéid ar leith, is féidir aon dul-asc a roinneann an t-iompar.

Roinníonn an dá leath staid TLS agus gátha núicléin amháin in dhá threo: ní ghlacann léamh criptíochta ach an gát léimhe, ní ghlacann seoladh taifid ach an gát scríobha, agus is féidir an taobh eile seoladh fiú má tá taobh amháin ag feithiúint ar an ngréasán. Soláthraíonn gach leath `is_ktls_offloaded`, `user_tls_size` agus `alpn_protocol`. Freagraíonn ALPN tar éis scoilte ó chásca aon nialais, agus ní thugtar tuairisc ar phróitocail eile seachas `h2`, `http/1.1` ach amháin le `TlsStream` sula scoiltear.

An sampla iomlán rithiúil a leanas a fhreagraíonn do `examples/tls_echo.rs`:

```rust
//! Ag athfhillt péiread trí chluaisneoir TLS agus cliant TLS.
//!
//! Ritear an clár ar chúlra cuimhne cinntitheach: cruthaítear an teastas laistigh den phróiseas, agus tiomáintear glacadh láimhe na bhfanc cothrom ag feidhmiú aon-chroí
//! trí phoillíniú, mar sin bíonn fad an phéireid a thaispeántar mar an gcéanna ar gach ardán.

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

/// An t-ainm freastalaí atá ag an gcertaist féin-sinseáilte.
const SERVER_NAME: &str = "localhost";

/// An líon beidbithe a sheolann an cliant agus a bhfuil sé ag súil go bhfillfear orthu.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Ag tógáil socrúcháin chliaint agus fhreastalaí le céanna chertaist féin-sinseáilte.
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
    // Glacann an freastalaí nasc amháin, léann sé péiread amháin agus filleann sé air mar a bhí.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Scriosann an cliant an nasc ar dtús; sula ndéantar é sin, is féidir fós an sonraí a thugadh ar ais a léamh.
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

    // Críochnaíonn fógra scriosta an chliaint léamh an fhreastalaí; sula scriosann an freastalaí an trasnú,
    // seolann sé a fhógra scriosta féin.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Mionsonraí meastóireachta feidhmíochta

${ ./bench/detail.md }
