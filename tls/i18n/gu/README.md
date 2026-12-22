# hio_tls

hio નું TLS સ્તર. તે [rustls](https://docs.rs/rustls) ની બફરરહિત સ્ટેટ મશીનને સીધી ચલાવે છે અને કોઈપણ `AsyncReadRentVec + AsyncWriteRentVec` સ્ટ્રીમ પર કાર્ય કરે છે, હવે દરેક કનેક્શન માટે 16 KBના સતત ટ્રાન્સમિટ-રિસીવ બફર જાળવવા પડતા નથી.

સિફરટેક્સ્ટ એક બફર પૂલ બ્લોકમાં વાંચી લેવાયા પછી જ્યાં છે ત્યાં જ rustls પર પ્રક્રિયા કરવા અપાય છે, ડિસીફર થયેલ પ્લેન્ટેક્સ્ટ કૉલરની બફરમાં સીધો લખાય છે; બ્લોક એકવાર ખતમ થાય તો તે તરત પૂલમાં પરત કરાય છે. નિષ્ક્રિય કીપ-આલવ કનેક્શન કોઈ બફર બ્લોક રોકતું નથી, યુઝર-સ્પેસ સ્ટેટ મશીન લગભગ 1.2 KB છે.

ડિફૉલ્ટ રીતે આ ફીચર સક્રિય નથી. Linux પર `ktls` સક્રિય કર્યા પછી, હેન્ડશેક પૂર્ણ થતાં જ ટ્રાન્સમિટ અને રિસીવ કીઓ કર્નેલને સોંપવામાં આવે છે: રેકોર્ડ પ્રોટેક્શન સોકેટમાં સ્થાનાંતરિત થાય છે, યુઝર-સ્પેસ TLS મેમરી ઘટીને 0 થાય છે, અને `send_file` જેવા ઝીરો-કોપી સેન્ડર્સ સીધા એન્ક્રિપ્ટેડ કનેક્શન પર કાર્ય કરી શકે છે. `ktls_compiled()` કમ્પાઇલ-ટાઇમ પર જણાવે છે કે વર્તમાન બિલ્ડમાં આ ક્ષમતા છે કે નહીં, તે કર્નેલ ડિટેક્ટ કરતું નથી.

## પ્રદર્શન મૂલ્યાંકન

${ ./bench.md }

## મૂળભૂત લાક્ષણિકતાઓ

- બફર-રહિત સ્ટેટ મશીન: કનેક્શન માત્ર rustls ની સ્થિતિ અને કી ટેબલ રાખે છે, વધારી શકાય તેવા રેકોર્ડ ડૂપલ-બફર નથી.
- નિષ્ક્રિય સમયે શૂન્ય વાપરશીલતા: સિફરટેક્સ્ટ વિન્ડો (`rx_buf`) અને ટ્રાન્સિટ પ્લેન્ટેક્સ્ટ (`PlainBuf`) બે અલગ-અલગ ઓન-ડિમાંડ અલોકેટેડ બ્લોક છે, દરેક ખાલી થાય અથવા નિષ્ક્રિય થાય તો તરત `BufPool` માં પરત કરાય છે, `live_block_cnt` ફરી 0 પર આવે છે; સિફરટેક્સ્ટ વિન્ડો 4 KB થી ઓન-ડિમાંડ વધે છે.
- રેકોર્ડ-સ્તરીય સ્ટ્રીમિંગ રીડ-રાઇટ: દરેક વાંચણમાં એક રેકોર્ડને પ્રોસેસ કરવામાં આવે છે; મોટા બફરમાંથી લખાણ સ્વચાલિત રીતે અનેક રેકોર્ડમાં વિભાજિત થાય છે અને એક જ કૉલમાં વધુમાં વધુ 64 KB સુધી બેચમાં મોકલવામાં આવે છે. બેચ કરાયેલું સિફરટેક્સ્ટ એક પૂલ બ્લોક તરીકે એક જ `write_all` દ્વારા લખાય છે, જ્યારે નાના બફરમાં બાકી રહેલું પ્લેનટેક્સ્ટ આગામી વાંચણ સુધી સંગ્રહિત રહે છે; સંગ્રહણ વિન્ડો પણ ભરાઈ જાય ત્યારે rustlsમાં પહેલેથી ડિક્રિપ્ટ થયેલા રેકોર્ડ પણ આગામી વાંચણ સુધી રાખવામાં આવે છે અને ટ્રાન્સમિશનની રાહ જોવામાં આવતી નથી.
- સાફ હાફ-કલોઝ: યુઝર-સ્પેસ પાસાની `shutdown` પહેલાં `close_notify` મોકલે છે પછી ઓપરેટિંગ રાઇટ ડિરેક્શન બંધ કરે છે; વરસીદાર બંધ કરે તો રીડ 0 return કરે છે, ટ્રંકેશન થાય તો `UnexpectedEof` મળે છે.
- કર્નેલ અનલોડિંગ: `ktls` ફીચર હેઠળ ટ્રાન્સમિશનનો `AsKtlsFd` `ktls_supported()` અને નેટિવ ડિસ્ક્રિપ્ટરની જાણકારી આપે છે; હેન્ડશેક પૂર્ણ થઈ અને કોઈ બાકી ડેટા ન રહે ત્યારે કીઓ ડ્રાઇવરના `install_ktls` માં સોંપવામાં આવે છે, જે kTLS ઇન્સ્ટોલ કરે છે. જો ટ્રાન્સમિશન કે કર્નેલ સપોર્ટ ન કરતું હોય તો સમસ્થાને યુઝર-સ્પેસમાં જ રહે છે. આ crate સીધું `hio_linux_sys` પર નિર્ભર નથી.
- પારદર્શક ટ્રાન્સમિશન અને શૂન્ય કપલિંગ: `TlsStream` `AsDriverSock` ફોરવર્ડ કરે છે, `hio_fs::send_file` સીધું TLS સ્ટ્રીમ પર લખી શકે છે; આ crate આઇડલ બેચ લિસનિંગ ફીચર સાથે સીધું કપલ્ડ નથી, કૉલર આઇડલ સમયે `into_parts` / `from_parts` દ્વારા અંડરલાયિંગ `TcpStream` અને `TlsState` પાછા મેળવીને `hio_tcp::idle::IdleTcpSet` ને સોંપી શકે છે.
- ALPN નેગોશિએશન: `alpn_protocol` હેન્ડશેકમાં પસંદ કરાયેલો એપ્લિકેશન પ્રોટોકોલ પાછો આપે છે; 16 બાઇટના કૉમ્પેક્ટ સ્ટોરેજમાં સામાન્ય અને વધુમાં વધુ 14 બાઇટના કસ્ટમ પ્રોટોકોલ ઇનલાઇન રહે છે, અતિલંબાઈ પ્રોટોકોલ સ્વચાલિત રીતે સ્લિમ-બોક્સ સ્ટોરેજ પર પાછો ફરે છે, `TlsStream`, `TlsSplit` અને `TlsState` કર્નેલ અનલોડિંગ પછી પણ સંપૂર્ણ જાળવવામાં આવે છે.
- ત્રુટિ-વિશ્વાસુતા: `TlsError::Io` સીધું `hio_trait::IoError` ધારણ કરે છે; અંડરલાયિંગ ટ્રેર પ્રકાર અને મૂળ કોડ `io::Error` માં મેપ કરતી વખતે ખોવાતા નથી, રૂપાંતરણમાં કોઈ એલોકેશન થતી નથી.
- ફુલ-ડુપ્લેક્સ સ્પ્લિટ: `into_split_with` કૉલર દ્વારા આપેલા ક્લોઝર પ્રમાણે કનેક્શનને `TlsReadHalf` અને `TlsWriteHalf` માં વિભાજિત કરે છે; બંને `TlsSplit<R, W>` પર ડિરેફરન્સ થાય છે, એક જ TLS સ્ટેટ શેર કરે છે, દરેક દિશા માટે એક સિંગલ-કોર લૉક, રીડ અને રાઇટ એકસાથે આગળ વધી શકે છે. `TlsSplit` `is_ktls_offloaded`, `user_tls_size` અને `alpn_protocol` પૂરા પાડે છે.

## કીર્ણેલ ઓફલોડ પછીના સેમન્ટિક્સ

રેકોર્ડ પ્રોટેક્શન કીર્ણેલને સોંપ્યા પછી, યુઝર-સ્પેસ કોઈ પણ TLS રેકોર્ડનો વિશ્લેષણ કરતું નથી, તેથી ત્રણ તફાવત ઉદ્ભવે છે:

- Linux kTLS પાથ 2 બાઇટના TLS `close_notify` અલર્ટને ઓળખીને સંભાળે છે, સામેના પક્ષના સામાન્ય ક્લોઝથી ઉત્પન્ન થતો `EIO` સ્વચ્છ રીતે EOF `Ok(0)` માં રૂપાંતરિત કરે છે અને બાકીના વાસ્તવિક `EIO` જાળવી રાખે છે; અન્ય અસંભાળાયેલા કંટ્રોલ રેકોર્ડ (જેમ કે TLS 1.3 `NewSessionTicket`) હજુ પણ `EIO` દ્વારા ઉપલબ્ધ થાય છે, અનલોડ થયેલા સર્વરે જો સામેનો પક્ષ સામાન્ય `recv`/`read` વાપરીને વાંચે તો `send_tls13_tickets = 0` સેટ કરવું જોઈએ.
- કીર્ણેલ સક્રિય રીતે `close_notify` મોકલી શકતું નથી, ઓફલોડ પછીની `shutdown` માત્ર TCP હાફ-કલોઝ કરે છે.
- KeyUpdate અને સેશન ટિકિટ કૅશ યુઝર-સ્પેસ સ્ટેટ મશીન સાથે જ મુક્ત થાય છે. કર્નેલ રેકોર્ડ ડિક્રિપ્ટ કરે છે, `KeyUpdate`, `NewSessionTicket` યુઝર-સ્પેસમાં પાછા ન આવે, અને kTLS માં નવી કી ઇન્સ્ટોલ કરવાનું કોઈ ઇન્ટરફેસ પણ નથી, તેથી અનલોડ થયેલો કનેક્શન `KeyUpdate` ની અનુસરતો નથી, ક્રિપ્ટોગ્રાફિક સૂટની ગોપનીયતા-સીમાનું પણ ટ્રેકિંગ નથી કરતો; લાંબા કનેક્શને સીમા સુધી પહોંચતાં પહેલાં પોતે જ રીબિલ્ડ કરવા પડશે, અથવા યુઝર-સ્પેસ TLS માં જાળવી રાખવા પડશે.

## ફાઇલ લેઆઉટ

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` અને `KtlsState`. કાર્ય પ્રમાણે `connector.rs` (ક્લાઇન્ટ અને સર્વર એન્ટ્રી), `state.rs` (સ્ટેટ મશીન અને રેકોર્ડ વિન્ડો), `record/` (રેકોર્ડ એન્ક્રિપ્શન-ડિક્રિપ્શન: `mod.rs` ડિસ્પેચ, `decrypt.rs` ડિક્રિપ્શન, `encrypt.rs` એન્ક્રિપ્શન), `drive.rs` (ટ્રાન્સમિશન ડ્રાઇવ), `rw.rs` (રીડ-રાઇટ ટ્રાન્સમિશન), `handshake.rs` (હેન્ડશેક, રિફ્રેશ અને ક્લોઝ), `split.rs` (`TlsSplit` અને રીડ-રાઇટ હાફ), `sni.rs` (ઇન્ક્રિમેન્ટલ ClientHello SNI સ્નિફિંગ અને સ્લાઇસ પાર્સર), `ktls.rs` (કર્નેલ અનલોડિંગ), `idle.rs` (`TlsState` અને ડીકમ્પોઝ-રિકમ્પોઝ એન્ટ્રી) માં વિભાજિત.
- `src/ktls.rs`: ટ્રાફિક કીઓને `KtlsKey` માં રૂપાંતરિત કરવાનું શુદ્ધ Rust કોડ; અનલોડ ડિટેક્શન અને સોકેટ ઇન્સ્ટોલેશન `AsKtlsFd` ટ્રાન્સમિશન કોન્ટ્રાક્ટનો ભાગ છે, આ crate પ્લેટફોર્મ પેકેજનું નામ નથી આપતું.
- `src/error.rs`: `TlsError` અને `io::Error` માં મેપિંગ; `Io` વેરિએન્ટ `hio_trait::IoError`ને જેમનું તેમ જાળવી રાખે છે.
- `examples/tls_echo.rs`: હેન્ડશેક, ઇકો અને ક્લોઝનું સંપૂર્ણ પ્રદર્શન; `examples/sni_resolver.rs`: SNI રિઝોલ્વર કૉલબૅક દ્વારા કન્ફિગરેશન પૂરી પાડીને હેન્ડશેક કરવાનું પ્રદર્શન.

## ઉપયોગ અને ઇન્ટરફેસ

ક્લાઇન્ટ `TlsConnector::connect` વાપરે છે, સર્વર `TlsAcceptor::accept` વાપરે છે. બંને કોઈપણ `TlsIo` અમલ કરતી સ્ટ્રીમ સ્વીકારે છે અને ક્લોન કરી શકાય છે; નિર્માણ વખતે આપેલો `Rc<BufPool>` દરેક સ્ટ્રીમ માટે વિન્ડો પૂરી પાડે છે અને કોર બફર સાથે એક જ 1 Hz રિસાયકલિંગ શેર કરે છે.

સામાન્ય બિલ્ડમાં `TlsIo` એ `AsyncReadRentVec + AsyncWriteRentVec` ના સમકક્ષ છે; Linux પર અને `ktls` સક્રિય હોય ત્યારે `AsKtlsFd` પણ જરૂરી છે. `TlsStream::get_ref` અંડરલાયિંગ ટ્રાન્સમિશનને બોરો કરે છે.

જ્યારે પ્રમાણપત્ર SNI સાથે બદલાતું હોય ત્યારે `TlsAcceptor::accept_with_resolver` નો ઉપયોગ કરો. તે પહેલા ClientHello ને પૂલ કરેલા બ્લોકમાં વાંચે છે, ક્લાઇન્ટ દ્વારા આપેલા હોસ્ટનામના આધારે રિઝોલ્યુશન કૉલબૅકની રાહ જુએ છે, અને પછી એ જ બ્લોક હેન્ડશેકને સોંપે છે; તેથી એન્ક્રિપ્ટેડ ડેટા ફરીથી વાંચવાની જરૂર પડતી નથી. કૉલબૅક `None` પાછું આપે ત્યારે કનેક્શન `TlsError::NoCertificate` સાથે સમાપ્ત થાય છે.

નીચેનું ઉદાહરણ `examples/sni_resolver.rs` સાથે સંબંધિત છે:

```rust
//! એક સિમ્યુલેટેડ TLS કનેક્શનના SNI પરથી સર્વર કૉન્ફિગરેશન રિઝોલ્વ કરો.
//!
//! પ્રમાણપત્ર પ્રોસેસની અંદર જનરેટ થાય છે, રિઝોલ્યુશન કૉલબૅક ક્લાઇન્ટ દ્વારા આપેલું હોસ્ટનામ જોઈ શકે છે, અને સર્વર એક પેલોડ વાંચ્યા પછી
//! કનેક્શન બંધ કરે છે. આખી પ્રક્રિયા નિર્ધારિત મેમરી બૅકએન્ડ પર ચાલે છે.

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

/// સ્વ-હસ્તાક્ષરિત પ્રમાણપત્રમાં સામેલ સર્વરનું નામ.
const SERVER_NAME: &str = "tenant.example.com";

/// ક્લાઇન્ટ દ્વારા મોકલાયેલા બાઇટ્સ.
const PAYLOAD: &[u8] = b"ping";

/// એક જ સ્વ-હસ્તાક્ષરિત પ્રમાણપત્ર માટે ક્લાઇન્ટ અને સર્વરની કૉન્ફિગરેશન બનાવો.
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

`parse_client_hello_sni` એ જ સ્લાઇસ પાર્સર ઉપલબ્ધ કરાવે છે, જેનો QUIC ના `CRYPTO` સ્ટ્રીમમાં પુનઃઉપયોગ થાય છે: ClientHello ના હેન્ડશેક બોડી—જેમાં એક-બાઇટ પ્રકાર અને ત્રણ-બાઇટ લંબાઈ સામેલ નથી—પાસ કરીને પહેલું DNS નામ વાંચો.

કૅશિંગ વ્યૂહરચના કૉલરની જવાબદારી છે; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) આ હુક પર આધારિત એક-કોર પ્રમાણપત્ર કૅશ પૂરું પાડે છે.

કીર્ણેલ ઓફલોડ ટ્રીગર કરવા માટે, પહેલાં કી એક્સ્ટ્રેક્શન ઓન કરો, પછી Linux બિલ્ડમાં `ktls` ફીચર ટ્રીગર કરો:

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

## કર્નેલ અનલોડિંગની સ્થિતિ

`TlsStream::ktls_state()` દર્શાવે છે કે આ કનેક્શન કઈ તબક્કા સુધી પહોંચ્યું છે; `is_ktls_offloaded()` એ `ktls_state() == KtlsState::Offloaded` જેટલું જ છે:

- `Unsupported`: હાલમાં હજુ યુઝર-સ્પેસ TLS છે—બિલ્ડમાં `ktls` નથી, ટ્રાન્સપોર્ટને નેટિવ ડિસ્ક્રિપ્ટર મળી શકતું નથી, કર્નેલમાં `tls` મોડ્યુલ નથી, અથવા યુઝર-સ્પેસ સ્ટેટ મશીન હજુ ખાલી ન થયેલા રેકોર્ડ ધારણ કરી રહ્યું છે;
- `CipherUnsupported`: સંમત થયેલું સાયફર સૂટ કર્નેલ રેકોર્ડ ફોર્મેટ ધરાવતું નથી; કર્નેલ અન્ય સાયફર સૂટ્સને અનલોડ કરી શકે તો પણ આ કનેક્શન યુઝર-સ્પેસમાં જ રહે છે;
- `Offloaded`: કર્નેલે રેકોર્ડ સુરક્ષા સંભાળી લીધી છે અને યુઝર-સ્પેસ સ્ટેટ મશીન મુક્ત થઈ ગયું છે;
- `Failed`: કી હસ્તાંતરણે યુઝર-સ્પેસ સ્ટેટ મશીન લઈ લીધું હતું, પરંતુ ઇન્સ્ટોલેશન નિષ્ફળ ગયું; આથી કનેક્શન હવે `ConnectionAborted` ત્રુટિ આપે છે.

`hio_trait::Cap::ktls` "કમ્પાઇલ સમયે અને ડિટેક્શન સમયે ઉપલબ્ધતા" દર્શાવે છે, જ્યારે `KtlsState` "આ સ્ટ્રીમ વાસ્તવમાં કઈ તબક્કા સુધી પહોંચી છે" તે દર્શાવે છે; આ બંનેને ભેળસેળ ન કરો. `USER_TLS_SIZE` એક યુઝર-સ્પેસ કનેક્શન સ્ટેટ મશીન માટેની બાઇટ સીમા છે; `user_tls_size` આ સ્ટ્રીમ હાલમાં કેટલી જગ્યા વાપરે છે તે પાછું આપે છે, અને અનલોડિંગ પછી તે 0 થાય છે.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` અને `ktls_key_of_raw` rustls વર્ઝન, સાયફર સૂટ અને ટ્રાફિક કીને kTLS રજૂઆતમાં રૂપાંતરિત કરે છે; તેમનો ઉપયોગ માત્ર ડ્રાઇવર-સાઇડ ઇન્સ્ટોલેશન પેરામીટર બનાવતી વખતે થાય છે.

rustls કન્ફિગમાં `alpn_protocols` સેટ કર્યા પછી, હેન્ડશેક પૂરું થાય તોજ નેગોશિયેશન પરિણામ પૂછી શકાય:

```rust
let proto = tls.alpn_protocol();
```

## રીડ/રાઇટ સ્પ્લિટ

હેન્ડશેક પૂરું થયા પછી `TlsStream` ને બે અડધામાં વહેચી શકાય છે, જેથી રીડ અને રાઇટ અલગ-અલગ આગળ વધી શકે:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` માત્ર એક `FnOnce(S) -> (R, W)` સ્વીકારે છે, તેથી TLS સ્તર કોઈ ચોક્કસ સોકેટ ટાઇપ પર નિર્ભર નથી, કોઈ પણ કલોઝર જે ટ્રાન્સપોર્ટ વહેચી શકે તે ઉપયોગી છે.

બંને અડધા TLS સ્થિતિ અને બંને ડિરેક્શનના પિર-કોર લોક શેર કરે છે: સિફરટેક્સ્ટ રીડ માત્ર રીડ લોક રોકે છે, રેકોર્ડ મોકલવા માત્ર રાઇટ લોક રોકે છે, એક છેડો નેટવર્ક પર રાહ જુએ ત્યારે પણ બીજો છેડો મોકલી શકે છે. દરેક અડધું `is_ktls_offloaded`, `user_tls_size` અને `alpn_protocol` પ્રદાન કરે છે. સ્પ્લિટ પછીનું ALPN એક-બાઇટ કેશથી જવાબ આપવામાં આવે છે, `h2`, `http/1.1` સિવાયના પ્રોટોકોલ માત્ર સ્પ્લિટ પહેલાં `TlsStream` દ્વારા રિપોર્ટ થાય છે.

નીચેનું સંપૂર્ણ ચલાવી શકાય તેવું ઉદાહરણ `examples/tls_echo.rs` સાથે સંબંધિત છે:

```rust
//! TLS લિસનર અને TLS ક્લાઇન્ટ દ્વારા એક પેલોડ ઇકો કરો.
//!
//! પ્રોગ્રામ નિર્ધારિત મેમરી બૅકએન્ડ પર ચાલે છે: પ્રમાણપત્ર પ્રોસેસની અંદર જનરેટ થાય છે અને બંને છેડાના હેન્ડશેક એક જ કોર એક્ઝિક્યુટર દ્વારા
//! પોલિંગ કરીને આગળ વધે છે; તેથી કોઈપણ પ્લેટફોર્મ પર પ્રિન્ટ થતી પેલોડની લંબાઈ સમાન રહે છે.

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

/// સ્વ-હસ્તાક્ષરિત પ્રમાણપત્રમાં સામેલ સર્વરનું નામ.
const SERVER_NAME: &str = "localhost";

/// ક્લાઇન્ટ દ્વારા મોકલાયેલા અને પાછા મળવાની અપેક્ષા ધરાવતા બાઇટ્સની સંખ્યા.
const PAYLOAD_LEN: usize = 64 * 1024;

/// એક જ સ્વ-હસ્તાક્ષરિત પ્રમાણપત્ર માટે ક્લાઇન્ટ અને સર્વરની કૉન્ફિગરેશન બનાવો.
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
    // સર્વર એક કનેક્શન સ્વીકારે છે, એક પેલોડ વાંચે છે અને તેને જેવું તેવું પાછું મોકલે છે.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ક્લાઇન્ટ પહેલાં બંધ થાય છે; તે પહેલાં ઇકો કરેલો ડેટા હજુ પણ વાંચી શકાય છે.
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

    // ક્લાઇન્ટનો ક્લોઝ નોટિફિકેશન સર્વરના વાંચવાના કાર્યને સમાપ્ત કરે છે, અને સર્વર ટ્રાન્સમિશન બંધ થાય તે પહેલાં
    // પોતાનો ક્લોઝ નોટિફિકેશન મોકલે છે.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## પ્રદર્શન મૂલ્યાંકનની વિગતો

${ ./bench/detail.md }
