# hio_tls

La TLS-tavolo de hio. Ĝi rekte pelatas la senbuferan statmaŝinon de [rustls](https://docs.rs/rustls), funkciante sur ajna `AsyncReadRentVec + AsyncWriteRentVec`-fluo, kaj ne plu tenas konstantajn 16 KB send- kaj ricevbuferojn por ĉiu konekto.

Post la legado de cifrita teksto en blokon de la bufrera poŝo, ĝi estas proksime transdonita al rustls por pritrataĵo; la klara teksto estas ree skribita en la bufreron de la alvokanto; kiam bloko estas eluzita, ĝi tuj estas restigita en la poŝon. Inaktiva konekto kun konservo ne okupas iujn bufrerojn; la uzanta ŝtatmaŝino estas proksimume 1.2 KB.

La trajto estas per defaŭlto malŝaltita. Post aktivigo de `ktls` en Linux, tuj post la fino de la manŝakado la send-/ricevŝlosiloj estas transdonitaj al la kerno: registroprotektado eniras la soketon, TLS-memoro en uzantospaco malpliiĝas al 0, kaj senkopie sendiloj kiel `send_file` povas rekte agi sur la ĉifrita konekto. `ktls_compiled()` raportas en kompilfazo, ĉu la nuna konstruo posedas ĉi tiun kapablon, sen esplori la kernon.

## Rendimentaj testoj

${ ./bench.md }

## Ecaj trajtoj

- Nebufrata ŝtatmaŝino: la konekto tenas nur la ŝtatkonon kaj ŝlosilotablon de rustls, sen iujkreskaj duobaj bufreroj por registroj.
- Inaktiva nulokupado: la cifrita fenestro (`rx_buf`) kaj la provizora klara teksto (`PlainBuf`) estas du sendependaj laŭbezonaj blokoj; kiam iu el ili estas malplenigita aŭ inaktiva, ĝi tuj estas restigita en `BufPool`, kaj `live_block_cnt` revenas al 0; la cifrita fenestro kreskas laŭbezone de 4 KB.
- Registra-nivela flua legado kaj skribado: ĉiu legado traktas unu registradon; skribado kun granda bufero aŭtomate dividas ĝin en plurajn registrojn kaj, ene de unu alvoko, grupigas ilin por sendado ĝis maksimume 64 KB. La grupigita ĉifrita teksto estas skribita kiel unu buferbloko per unu `write_all`; restanta neĉifrita teksto el malgranda bufero estas provizore konservita por la sekva legado. Kiam ankaŭ la provizora fenestro plenigas, jam malkriptitaj registroj en rustls same restas por la sekva legado, anstataŭ atendi la transsendon.
- Neta duonfermito: la `shutdown` de la uzanta vojo unue sendas `close_notify`, poste fermas la grundan skribdirekton; post la fermito de la kontraŭa flanko, legado revenas 0, trunko raportas `UnexpectedEof`。
- Kerna ŝarĝtransdono: sub la trajto `ktls`, la transporta `AsKtlsFd` raportas `ktls_supported()` kaj la krudan deskriptoron; kiam la manŝakado finiĝis kaj restas neniu datumo, la ŝlosiloj estas transdonitaj al la `install_ktls` de la pelilo, kiu instalas kTLS. Se la transporto aŭ kerno ne subtenas ĝin, glate restas en uzantospaco. Ĉi tiu crate ne rekte dependas de `hio_linux_sys`.
- Travido kaj nula kunligo: `TlsStream` antaŭenigas `AsDriverSock`, kaj `hio_fs::send_file` povas rekte skribi sur la TLS-fluo; ĉi tiu crate ne rekte kunligiĝas al la trajto de senaktiva grupigita aŭskultado. La vokanto povas dum senaktiveco per `into_parts` / `from_parts` repreni la suban `TcpStream` kaj `TlsState` kaj transdoni ilin al `hio_tcp::idle::IdleTcpSet` por prizorgado.
- ALPN-negociado: `alpn_protocol` returnas la aplikprotokolon elektitan dum la manŝakado; la 16-baita kompakta stokado enlinie konservas oftajn protokolojn kaj proprajn protokolojn ne pli longajn ol 14 bajtoj; trolongaj protokoloj aŭtomate revenas al maldika kesto. Post kerna ŝarĝtransdono, `TlsStream`, `TlsSplit` kaj `TlsState` restas plene konservitaj.
- Erarfideleco: `TlsError::Io` rekte portas `hio_trait::IoError`; la specoj kaj originalaj kodoj de subaj eraroj ne perdiĝas dum mapado al `io::Error`, kaj la konvertado ne alokas.
- Plendupleksa divido: `into_split_with` dividas la konekton en `TlsReadHalf` kaj `TlsWriteHalf` laŭ la de la vokanto provizita fermita funkcio; ambaŭ derefenciĝas al `TlsSplit<R, W>`, dividante la saman TLS-staton, kun po unu unukerna pordo por ĉiu direkto, kaj legado kaj skribo povas samtempe antaŭeniri. `TlsSplit` disponigas `is_ktls_offloaded`, `user_tls_size` kaj `alpn_protocol`.

## Semantiko post kerna forpelado

Post la transdono de la rekorda protekto al la kernelo, uzanta spaco plu ne analizas iujn TLS-rekordojn, kaj rezultas tri malsamoj:

- La Linux kTLS-vojo rekonas kaj konsumas la 2-baitan TLS-alarmon `close_notify`; ĝi glate konvertas la `EIO` kaŭzitan de normala fermo de la alia flanko al EOF `Ok(0)`, kaj konservas la ceterajn verajn `EIO`. Ceteraj nepritraktitaj kontrolaj registroj (kiel TLS 1.3 `NewSessionTicket`) daŭre estas eldonitaj per `EIO`; se post ŝarĝtransdono la alia flanko legas per ordinara `recv`/`read`, oni devus meti `send_tls13_tickets = 0`.
- La kernelo ne povas aktive sendi `close_notify`; post forpelado, `shutdown` nur faras TCP-duonfermiton.
- KeyUpdate kaj la ses-bilieto-bufero estas liberigitaj kune kun la statmaŝino en uzantospaco. La kerno deĉifras registrojn; `KeyUpdate` kaj `NewSessionTicket` ne revenas al uzantospaco, kaj kTLS ankaŭ ne havas interfacon por instali novajn ŝlosilojn. Do la konekto post ŝarĝtransdono ne sekvas `KeyUpdate` nek spuras la sekurecan limon de la kriptaraĵo; longdaŭraj konektoj devas mem rekonstruiĝi antaŭ atingi la limon, aŭ resti en TLS en uzantospaco.

## Dosieraranĝo

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` kaj `KtlsState`. Dividitaj laŭ respondeco: `connector.rs` (enirpunktoj por kliento kaj servilo), `state.rs` (statmaŝino kaj registra fenestro), `record/` (registro-ĉifrado kaj -deĉifrado: `mod.rs` por distribuado, `decrypt.rs` por deĉifrado, `encrypt.rs` por ĉifrado), `drive.rs` (transporta pelilo), `rw.rs` (leg-skribo kaj transporto), `handshake.rs` (manŝakado, refreŝigo kaj fermo), `split.rs` (`TlsSplit` kaj leg-/skribduonpartoj), `sni.rs` (kreskiga ClientHello SNI-spujado kaj tranĉa analizilo), `ktls.rs` (kerna ŝarĝtransdono), `idle.rs` (`TlsState` kaj mont-/demontaj enirpunktoj).
- `src/ktls.rs`: pura Rusta konvertado de trafika ŝlosilo al `KtlsKey`; la detektado de ŝarĝtransdono kaj la instalado de soketo apartenas al la transporta kontrakto de `AsKtlsFd`, kaj ĉi tiu crate ne nomas platformajn pakojn.
- `src/error.rs`: `TlsError` kaj la mapado al `io::Error`; la `Io`-varianto konservas `hio_trait::IoError` senŝanĝe.
- `examples/tls_echo.rs`: kompleta demonstraĵo de manŝakado, respegulado kaj fermo; `examples/sni_resolver.rs` montras manŝakadon, kies agordo estas provizita de la SNI-analiza returla funkcio.

## Uzo kaj interfacoj

Klientoj uzas `TlsConnector::connect`, kaj serviloj uzas `TlsAcceptor::accept`. Ambaŭ akceptas ajnan fluon kiu efektivigas `TlsIo`, kaj ambaŭ estas kloneblaj; la `Rc<BufPool>` transdonita dum konstruado provizas fenestron por ĉiu fluo, dividante la saman 1 Hz-an reakiron kun la kerna bufero.

`TlsIo` en ordinaraj konstruoj estas ekvivalenta al `AsyncReadRentVec + AsyncWriteRentVec`; en Linux kun `ktls` aktivigita, ĝi ankaŭ postulas `AsKtlsFd`. `TlsStream::get_ref` pruntedonas la suban transporton.

Kiam la atestilo ŝanĝiĝas laŭ SNI, uzu `TlsAcceptor::accept_with_resolver`. Ĝi legas la unuan ClientHello en blokon el la blokpoejo, per la gastnomo donita de la kliento atendas la rezolvan revenvokon, kaj poste transdonas la saman blokon al la manŝakado, tiel ne re-legante ĉifritaĵon. Se la revenvoko donas `None`, la konekto finiĝas per `TlsError::NoCertificate`.

Jen ekzemplo konvena al `examples/sni_resolver.rs`:

```rust
//! Rezolvas la serveran agordon el la SNI de simulita TLS-konekto.
//!
//! La atestilo estas generita interne de la procezo; la rezolva revenvoko vidas la gastnomon donitan de la kliento, kaj post legi unu ŝarĝon la servero
//! fermas la konekton. La tuta procezo funkcias sur determinisma memoria backendo.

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

/// La servera nomo portita de la memsignita atestilo.
const SERVER_NAME: &str = "tenant.example.com";

/// La bajtoj senditaj de la kliento.
const PAYLOAD: &[u8] = b"ping";

/// Konfiguroj de kliento kaj servero por la sama memsignita atestilo.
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

`parse_client_hello_sni` publikigas la saman tranĉan analizilon, por repeluzebleco de la `CRYPTO`-fluo de QUIC: oni transdonas la manŝakadan korpon de ClientHello (sen la unubita tipo kaj la trubitaj longo), kaj ĝi legas la unuan DNS-nomon.

La kaĉ-strategio estas respondeco de la alvokanto; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) super ĉi tiu hoko provizas unukeran atestilan kaĉon.

Por ebligi kernan forpeladon, unue aktivigu ŝlosilan ekstrakon, poste en la Linuxa kompilo aktivigu la funkcion `ktls`:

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

## Stato de kerna malŝarĝo

`TlsStream::ktls_state()` montras ĝis kiu paŝo atingis ĉi tiu konekto; `is_ktls_offloaded()` egalas al `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: nuntempe ankoraŭ uzantospaca TLS — en la konstruo mankas `ktls`, la transporto ne povas akiri krudan priskribilon, la kerno ne havas la modulon `tls`, aŭ la uzantospaca ŝtatumilo ankoraŭ tenas neelĵetitajn registrojn;
- `CipherUnsupported`: la interkonsentita cifreca kompleto ne havas kernan registaran formaton; eĉ se la kerno povas malŝarĝi aliajn kompletojn, la konekto restas en uzantospaco;
- `Offloaded`: la kerno prenis la registaran protekton, kaj la uzantospaca ŝtatumilo jam estis liberigita;
- `Failed`: la ŝlosiltransdono jam prenis la uzantospacan ŝtatumilon sed la instalado malsukcesis; de tiam la konekto raportas eraron kiel `ConnectionAborted`.

`hio_trait::Cap::ktls` priskribas disponeblecon dum kompilado kaj detektado, dum `KtlsState` priskribas ĝis kiu paŝo ĉi tiu fluo efektive atingis; ne konfuzu ilin. `USER_TLS_SIZE` estas la maksimuma grandeco en bajtoj de uzantospaca konekta ŝtatumilo; `user_tls_size` returnas la nuncan okupadon de la fluo, kiu post malŝarĝo estas 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` kaj `ktls_key_of_raw` publikigas la konvertojn de la rustls-versio, la cifreca kompleto kaj la trafiksŝlosiloj al kTLS-reprezentoj; ili estas uzataj nur dum konstruado de la instalaj parametroj ĉe la motorflanko.

Post la instalo de `alpn_protocols` en la rustla konfiguro, post la fino de la saluta procezo oni povas demandi la negocitan rezulton:

```rust
let proto = tls.alpn_protocol();
```

## Divido de legado kaj skribo

Post la kompleto de la saluta procezo, `TlsStream` povas esti dividita en du duonojn, por ke legado kaj skribo antaŭeniru indie:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` akceptas nur unu `FnOnce(S) -> (R, W)`, do la TLS-havo ne dependas de specifa ŝuka tipo; iu ajn fermita funkcio kiu povas dividi la transporton taŭgas.

La du duonoj komumas TLS-ŝtatkonon kaj spinalokajn ŝlosilojn por ambaŭ direktoj: legado de cifrita teksto okupas nur la leg-ŝlosilon, sendado de registro okupas nur la skrib-ŝlosilon; kiam unu flanko atendas la reton, la alia plu povas sendi. Ĉiu duono provizas `is_ktls_offloaded`, `user_tls_size` kaj `alpn_protocol`. Post divido, ALPN estas responsita de unu-bita kaŝmemoro; protokoloj krom `h2` kaj `http/1.1` estas raportitaj nur antaŭ divido de `TlsStream`.

La sekva kompleta efunciebla ekzemplo korespondas al `examples/tls_echo.rs`:

```rust
//! Per TLS-aŭskultilo kaj TLS-kliento, re-ekholas unu ŝarĝon.
//!
//! La programo funkcias sur determinisma memoria backendo: la atestilo estas generita interne de la procezo, kaj la manŝakado de ambaŭ flankoj estas antaŭenigata per sondado de unukera plenumilo,
//! tiel ke la presita ŝarĝolongo estas sama sur ĉiuj platformoj.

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

/// La servera nomo portita de la memsignita atestilo.
const SERVER_NAME: &str = "localhost";

/// La nombro de bajtoj senditaj de la kliento kaj atenditaj kiel ekho.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfiguroj de la kliento kaj la servilo por krei la saman memsignitan atestilon.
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
    // La servilo akceptas konekton, legas ŝarĝon kaj resendas ĝin senŝanĝe.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // La kliento fermas unue; antaŭ tio la ekhodatumoj restas legeblaj.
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

    // La fermonotico de la kliento finigas la legadon de la servilo; la servilo, antaŭ la fermo de la transsendo,
    // sendas sian propran fermonoticion.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detaloj de la prestotesto

${ ./bench/detail.md }
