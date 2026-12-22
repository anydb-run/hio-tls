# hio_tls

Tabaka la TLS la hio. Linasukuta moja kwa moja mashine ya hali isiyo na buffer ya [rustls](https://docs.rs/rustls), linaendeshwa juu ya mtiririko wowote wa `AsyncReadRentVec + AsyncWriteRentVec`, na haishikii tena buffer ya kutuma na kupokea ya 16 KB kwa kila muunganisho.

Data ya lishe inasomwa ndani ya kiti cha kumbukumbu cha kituo kisha inahabishwa mara moja kwa rustls ili ifanye kazi; data tulivu iliyofunguliwa inandikwa moja kwa moja kwenye kiti cha kumbukumbu cha mteja; kiti cha kumbukumbu kilichotumika kinarejeshwa mara moja kwenye kituo. Muunganisho uliosimama haujiwezi kutumia kiti cha kumbukumbu chochote; mashine ya hali ya mstari wa mtewa ni takribani KB 1.2.

Kipengele hiki hakivutiwa kiotomatiki. Kwenye Linux, baada ya kuwasha `ktls`, mara tu msalama unapokamilika funguo za kutuma na kupokea huhamishiwa kwenye kiini: ulinzi wa rekodi huhamishiwa kwenye soketi, kumbukumbu ya TLS ya hali ya mtumiaji hushuka hadi 0, na zana za kutuma bila kutoa nakili kama `send_file` zinaweza kutumika moja kwa moja kwenye muunganisho uliofichwa. `ktls_compiled()` hutoa taarifa wakati wa kutengeneza ikiwa uundaji huu una uwezo huo, bila kugundua kiini.

## Tathmini ya utendaji

${ ./bench.md }

## Sifa za Msingi

- Mashine ya hali isio na kiti cha kumbukumbu: muunganisho hubaki na hali na meja ya mfululuo ya rustls pekee, hakuna kiti cha kumbukumbu cha rekodi mbili ambacho kinaweza kuongezeka.
- Kutumia sifuri wakati wa simamo: dirisho la data ya lishe (`rx_buf`) na data tulivu ya muda (`PlainBuf`) ni vitu viwili tofauti vinavyohitaji kiti cha kumbukumbu kwa mahitaji; kila moja inarejeshwa mara moja kwenye `BufPool` ikiwa imelemesha au imesimama; `live_block_cnt` inarudi kwenye 0; dirisho la data ya lishe huongezeka kwa mahitaji kuanzia KB 4.
- Usomaji na uandikaji wa mtiririko kwa kiwango cha rekodi: kila usomaji huchakata rekodi moja; uandikaji wenye kioo kikubwa hugawanya data kiotomatiki kuwa rekodi kadhaa na kuzituma kwa pamoja ndani ya mwaliko mmoja, hadi 64 KB; data iliyofichwa iliyokusanywa huandikwa kama bloku moja ya hifadhi kwa `write_all` mara moja, huku maudhui yasiyofichwa yaliyobaki kutoka kioo kidogo yakihifadhiwa kwa usomaji unaofuata; kioo cha kuhifadhia kinapojaa pia, rekodi zilizotolewa siri ndani ya rustls pia hubaki hadi usomaji unaofuata, badala ya kusubiri uwasilishaji.
- Nifini safi nusu-imeweka: `shutdown` ya njia ya mstari wa mtewa hutumia `close_notify` kwanza kabla ya kufunga mwelekeo wa kuandika wa chini; baada ya mshirika kufunga, kusoma linarudisha 0, na kupunguzwa linarejesha `UnexpectedEof`.
- Kuhamisha kazi kwenye kiini: chaguo la `ktls` linatoa `ktls_supported()` na desikriptari ya chini kupitia `AsKtlsFd` ya uhamishaji; msalama unapokamilika na hakuna data iliyosalia, funguo huhamishiwa kwa `install_ktls` ya dhaifu, ambayo husakinisha kTLS. Ikiwa uhamishaji au kiini hakiwasi, mfumo hubaki kwenye hali ya mtumiaji bila kukatika. Crate hii haitegemei moja kwa moja `hio_linux_sys`.
- Kupenya na kutokuwa na uunganishaji: `TlsStream` huendeleza `AsDriverSock`, na `hio_fs::send_file` inaweza kuandika moja kwa moja kwenye mtiririko wa TLS; crate hii haiunganishwi moja kwa moja na kipengele cha kusikiliza vikundi wakati wa utulivu, hivyo mpiga anaweza kurejesha `TcpStream` na `TlsState` ya chini kupitia `into_parts` / `from_parts` wakati wa utulivu na kuzipa `hio_tcp::idle::IdleTcpSet` kusimamia.
- Ukubaliano wa ALPN: `alpn_protocol` hurejesha protokoli ya programu iliyochaguliwa msalamaanisho; hifadhi nyembamba ya baiti 16 huingiza moja kwa moja protokoli za kawaida na za kawaida zisizozidi baiti 14, huku protokoli ndefu zikirudi kiotomatiki kwenye hifadhi nyembamba; `TlsStream`, `TlsSplit` na `TlsState` hubaki kamili hata baada ya kazi kuhamishiwa kwenye kiini.
- Uaminifu wa hitilafu: `TlsError::Io` hubeba moja kwa moja `hio_trait::IoError`; aina za hitilafu za chini na msimbo wao wa awali hazipotei zinapohamishwa kwenye `io::Error`, na ubadilishaji huo haugawani kumbukumbu.
- Ugawaji wa pande zote mbili: `into_split_with` hugawanya muunganisho kuwa `TlsReadHalf` na `TlsWriteHalf` kwa kutumia funksi inayotolewa na mpiga; zote mbili zinarejelea `TlsSplit<R, W>`, zikishiriki hali moja ya TLS, kila upande ukiwa na mlango mmoja wa kiini, hivyo usomaji na uandishi vinaweza kusonga mbele kwa wakati mmoja. `TlsSplit` hutoa `is_ktls_offloaded`, `user_tls_size` na `alpn_protocol`.

## Mfumo baada ya Kutoa Shughuli kwa Kiini

Baada ya ulinzi wa rekodi kushikwa kwa kiini, mstari wa mtewa haifanyi upakaji wa rekodi za TLS tena, na kwa hiyo tofauti tatu zinazotokea:

- Njia ya Linux kTLS hutambua na kutumia onyo la TLS `close_notify` la baiti 2; `EIO` inayotokana na kufungwa kwa kawaida upande mwingine hupangiliwa safi kuwa EOF `Ok(0)`, huku `EIO` nyingine halisi zikihifadhiwa; rekodi nyingine za udhibiti zisizoshughulikiwa (kama `NewSessionTicket` ya TLS 1.3) bado hufichuliwa kupitia `EIO`; seva iliyohamisha kazi kwenye kiini, ikiwa upande mwingine anatumia `recv`/`read` ya kawaida, anapaswa kuweka `send_tls13_tickets = 0`.
- Kiini haiwezi kutuma `close_notify` kwa kushauri, kwa hivyo `shutdown` baada ya kutoa shughuli hufanya nusu-kufunga ya TCP tu.
- KeyUpdate na kumbukumbu za tiketi za kikao huachiliwa pamoja na mashine ya hali ya hali ya mtumiaji. Kiini hufichua rekodi, lakini `KeyUpdate` na `NewSessionTicket` hazirudi kwenye hali ya mtumiaji; kTLS pia haina kiolesura cha kusakinisha funguo mpya, hivyo muunganisho uliohamishwa haufuati `KeyUpdate` wala kufuatilia kikomo cha siri cha seti ya vifaa; muunganisho wa muda mrefu unahitaji kujengwa upya kabla ya kufikia kikomo hicho, au kubaki kwenye TLS ya hali ya mtumiaji.

## Mpangilio wa faili

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` na `KtlsState`. Zimegawanywa kwa jukumu kuwa `connector.rs` (milango ya mteja na seva), `state.rs` (mashine ya hali na dirisha la rekodi), `record/` (kuficha na kufichua rekodi: `mod.rs` hutoa kazi, `decrypt.rs` hufichua, `encrypt.rs` huficha), `drive.rs` (dhaifu ya uhamishaji), `rw.rs` (uhamishaji wa usomaji na uandishi), `handshake.rs` (msalama, kufifisha na kufunga), `split.rs` (`TlsSplit` na nusu za usomaji na uandishi), `sni.rs` (kugundua SNI ya ClientHello kwa kuongeza na uchanganuzi wa vipande), `ktls.rs` (kuhamisha kazi kwenye kiini), `idle.rs` (milango ya `TlsState` na kuunganisha na kutenganisha).
- `src/ktls.rs`: ubadilishaji safi wa Rust kutoka funguo za mtiririko hadi `KtlsKey`; ugunduzi wa uhamishaji na uwekaji kwenye soketi ni sehemu ya mkataba wa uhamishaji wa `AsKtlsFd`, na crate hii haipati jina kwa kifurushi cha jukwaa.
- `src/error.rs`: `TlsError` na ubadilishaji wake hadi `io::Error`; aina ya `Io` huhifadhi `hio_trait::IoError` kama ilivyo.
- `examples/tls_echo.rs`: onyesho kamili la msalama, kurudisha na kufunga; `examples/sni_resolver.rs` huonyesha msalama unaopewa usanidi kupitia kumbukumbu ya kurejelea ya kuthamini SNI.

## Matumizi na kiolesura

Mteja hutumia `TlsConnector::connect`, na seva hutumia `TlsAcceptor::accept`. Zote zikubali mtiririko wowote unaotekeleza `TlsIo`, na zote zinaweza kunakiliwa; `Rc<BufPool>` inayotolewa wakati wa uundaji hutoa dirisha kwa kila mtiririko, ikishiriki na buffer ya msingi mfumo mmoja wa ukarabati wa 1 Hz.

`TlsIo` katika uundaji wa kawaida ni sawa na `AsyncReadRentVec + AsyncWriteRentVec`; kwenye Linux ikiwa `ktls` imewashwa, pia inahitaji `AsKtlsFd`. `TlsStream::get_ref` hokopa uhamishaji wa chini.

Wakati cheti hubadilika kulingana na SNI, tumia `TlsAcceptor::accept_with_resolver`. Huisoma ClientHello ya kwanza katika bloku iliyohifadhiwa, ikisubiri mrejesho wa utafutaji kwa kutumia jina la host lililotolewa na mteja, kisha ipe bloku hiyo hiyo kwa mkutano wa TLS; hivyo haikutane data iliyofichwa tena. Mrejesho unaporudisha `None`, muunganisho huu hushindwa kwa `TlsError::NoCertificate`.

Mfano ufuatao unalingana na `examples/sni_resolver.rs`:

```rust
//! Kutafuta usanifu wa seva kutoka kwa SNI ya muunganisho wa TLS uliigizwa.
//!
//! Cheti hutengenezwa ndani ya mchakato, na mrejesho wa utafutaji unaweza kuona jina la host lililotolewa na mteja; baada ya seva kusoma mzigo mmoja
//! huhitimu muunganisho. Mchakato wote hutekelezwa kwenye mfumo wa kumbukumbu wenye uamuzi thabiti.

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

/// Jina la seva linalobebwa na cheti chajitosheleza.
const SERVER_NAME: &str = "tenant.example.com";

/// Byte zinazotumwa na mteja.
const PAYLOAD: &[u8] = b"ping";

/// Kutengeneza usanifu wa mteja na seva kwa cheti kilekile chajitosheleza.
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

`parse_client_hello_sni` hutoa chaguzi ileile ya uchanganuzi ya slice, ili itumike tena na mtiririko wa `CRYPTO` wa QUIC: inapopewa mwili wa mkutano wa ClientHello (bila byte moja ya aina wala byte tatu za urefu), huijua jina la kwanza la DNS.

Sera ya kuhifadhi kwenye kumbukumbu inawajibishwa na mteja wa kupiga; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) hutoa kumbukumbu ya cheti ya kiini kimoja juu ya kiungo hiki.

Ili kuwasha kutoa shughuli kwa kiini, fungua kwanza kutolewa kwa msaliti, kisha wazi sifa ya `ktls` kwenye usakaji wa Linux:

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

## Hali ya kuondoa mzigo kwenye kiini

`TlsStream::ktls_state()` hutoa taarifa kuhusu hatua ambayo muunganisho huu umefikia; `is_ktls_offloaded()` ni sawa na `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: Bado ni TLS ya hali ya mtumiaji—uundaji hauna `ktls`, usafirishaji hauwezi kupata desikta isiyo na kifuniko, kiini hakiweko na moduli ya `tls`, au mashine ya hali ya mtumiaji bado inashikilia rekodi ambazo bado hazijatolewa;
- `CipherUnsupported`: Seti ya usimbaji iliyokubaliana haina muundo wa rekodi wa kiini; hata kama kiini kinaweza kuondoa mzigo wa seti nyingine, muunganisho hubaki katika hali ya mtumiaji;
- `Offloaded`: Kiini kimechukua ulinzi wa rekodi, na mashine ya hali ya mtumiaji imeachiliwa;
- `Failed`: Uhamishaji wa ufunguo tayari umeondoa mashine ya hali ya mtumiaji lakani usanifu umeshindwa; kuanzia hapo muunganisho hutoa hitilafu ya `ConnectionAborted`.

`hio_trait::Cap::ktls` hurejelea "ubepari unaopatikana wakati wa uundaji na uchunguzi", ilhali `KtlsState` hurejelea "hatua ambayo mtiririko huu umefikia kwa kweli"; zisichanganywe. `USER_TLS_SIZE` ni kikomo cha byte cha mashine ya hali ya muunganisho wa mtumiaji; `user_tls_size` hurudisha ukubwa unaotumiwa na mtiririko huu kwa sasa, na huwa 0 baada ya kuondoa mzigo.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` na `ktls_key_of_raw` hufichua mabadiliko ya toleo la rustls, seti ya usimbaji na ufunguo wa mtiririko kuelekea uwakilishi wa kTLS; hutumiwa tu wakati wa kutengeneza vigezo vya usanifu kwa upande wa dhibiti.

Baada ya kuweka `alpn_protocols` kwenye usanifu wa rustls, baada ya mshtirika kunishia unaweza kuuliza matokeo ya mswada:

```rust
let proto = tls.alpn_protocol();
```

## Kugawanya Kusoma na Kuandika

Baada ya mshtirika kukamilika, unaweza kugawanya `TlsStream` kwa nusu mbili, na kufanya kusoma na kuandika kusonga kwa upande wake:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` hukubali `FnOnce(S) -> (R, W)` tu, kwa hivyo sehemu ya TLS haihitaji aina ya soketi maalum; ufunuo wowote unaoweza kugawanya usafirishaji unakubaliwa.

Nusu mbili zinawagana hali ya TLS na lala moja ya kiini kwa pande mbili: kusoma data ya lishe hutumia lala la kusoma tu, kutuma rekodi hutumia lala la kuandika tu; ukitazama mtandao upande mmoja, upande mwingine bado unaweza kutuma. Kila nusu inatoa `is_ktls_offloaded`, `user_tls_size` na `alpn_protocol`. ALPN baada ya kugawanya jibuwa na hifadhi ya baite moja; protokoli nje ya `h2` na `http/1.1` inajibiwa na `TlsStream` tu kabla ya kugawanya.

Mfano kamili unaofanya kazi zifuatao unalingana na `examples/tls_echo.rs`:

```rust
//! Kurudisha mzigo kama ulivyo kwa kutumia msikilizaji wa TLS na mteja wa TLS.
//!
//! Programu hutekelezwa kwenye mfumo wa kumbukumbu wenye uamuzi thabiti: cheti hutengenezwa ndani ya mchakato, na mikutano ya pande zote mbili haharakishwa na mtendaji wa kiini kimoja
//! kwa kuzunguka; kwa hiyo urefu wa mzigo unaochapishwa huwa sawa kwenye jukwaa lolote.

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

/// Jina la seva linalobebwa na cheti chajitosheleza.
const SERVER_NAME: &str = "localhost";

/// Idadi ya byte zinazotumwa na mteja na zinazotarajiwa kurudishwa.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Kutengeneza usanifu wa mteja na seva kwa cheti kilekile chajitosheleza.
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
    // Seva hukubali muunganisho mmoja, ikisoma mzigo mmoja na kuurudisha kama ulivyo.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Mteja huhitimu kwanza; kabla ya hapo data iliyorudishwa bado inaweza kusomwa.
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

    // Taarifa ya kumalizika ya mteja huhitimu usomaji wa seva; kabla ya usafirishaji kuhitimu, seva
    // hutuma taarifa yake ya kumalizika.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Maelezo ya tathmini ya utendaji

${ ./bench/detail.md }
