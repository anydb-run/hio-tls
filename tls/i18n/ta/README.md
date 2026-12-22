# hio_tls

hio-யின் TLS அடுக்கு. இது [rustls](https://docs.rs/rustls)-ன் பஃபர் இல்லாத நிலை இயந்திரத்தை நேரடியாக இயக்கி, ஏதேனும் `AsyncReadRentVec + AsyncWriteRentVec` ஓட்டத்தின் மேல் செயல்படுகிறது; ஒவ்வொரு இணைப்புக்கும் நிரந்தரமாக 16 KB அனுப்பல்-பெறல் பஃபர்கள் ஒதுக்கப்படுவதில்லை.

குறியாக்கப்பட்ட தரவு ஒரு குவியிழை தொகுப்பில் படிக்கப்பட்டு அப்படியே rustls-க்கு வழங்கப்படுகிறது; பிளெயின்டெகஸ்டு நேரடியாக அழைப்பவரின் குவியிழையில் எழுதப்படுகிறது; தொகுப்பு முடிந்ததுமே உடனே குவியிழை தொகுப்பிற்கு மீட்டப்படுகிறது. இடுப்பில் உள்ள ஒப்புத்தர இணைப்புகள் எந்த குவியிழை தொகுப்பையும் எடுக்காது; பயனர்-நிலை இயந்திரம் சுமார் 1.2 KB.

இயல்பாக இந்த அம்சம் இயக்கப்படாது. Linux-இல் `ktls` இயக்கப்பட்ட பின்னர், கைகுலுக்கல் முடிந்தவுடன் அனுப்பல்-பெறல் சாவிகள் கருவூலத்திடம் ஒப்படைக்கப்படுகின்றன: பதிவுப் பாதுகாப்பு சாக்கெட்டிற்குள் நகர்த்தப்பட்டு, பயனர்-நிலை TLS நினைவகம் 0-க்கு குறைகிறது; `send_file` போன்ற பூஜ்ய-பிரதி நகர்த்தல் அனுப்பிகள் மறைகுறியாக்கப்பட்ட இணைப்பில் நேரடியாகச் செயல்படலாம். `ktls_compiled()` கருவூலத்தை ஆராயாமல், தற்போதைய கட்டமைப்பில் இந்தத் திறன் உள்ளதா என்பதை கட்டுமான நேரத்தில் தெரிவிக்கிறது.

## செயல்திறன் மதிப்பீடு

${ ./bench.md }

## முக்கிய அம்சங்கள்

- குவியில்லா நிலை இயந்திரம்: இணைப்புகள் rustls நிலையும் விசை அட்டவணைகளும் மட்டுமே வைத்திருக்கும், விரிவாக்கக்கூடிய பதிவு இரு-குவியிழை இல்லை.
- இடுப்பில் சுழ்நிலை: குறியாக்க துடுப்பு (`rx_buf`) மற்றும் பிளெயின்டெகஸ்டு முன்நிலை (`PlainBuf`) ஆகியவை இரண்டு தனி தேவைக்கிணங்க உருவாக்கப்படும் தொகுப்புகள்; ஒவ்வொன்றும் காலியாகவும் இடுப்பிலும் இருந்தவுடன் உடனே `BufPool`-க்கு மீட்டப்பட்டு, `live_block_cnt` 0-க்கு திரும்பும்; குறியாக்க துடுப்பு 4 KB-லிருந்து தேவைக்கிணங்க வளரும்.
- பதிவு நிலையில் ஸ்ட்ரீம் வாசிப்பு/எழுத்து: ஒருமுறை வாசிப்பில் ஒரு பதிவை மட்டுமே செயலாக்குகிறது; பெரிய பஃபர் எழுத்துகள் தானாகவே பல பதிவுகளாகப் பிரிக்கப்பட்டு, ஒரே அழைப்புக்குள் அதிகபட்சம் 64 KB வரை குழுமாக அனுப்பப்படுகின்றன. குழுமாக்கப்பட்ட குறியாக்கப்பட்ட தரவு ஒரே பூல் துண்டாக `write_all` மூலம் ஒருமுறை எழுதப்படுகிறது; சிறிய பஃபரில் மீதமுள்ள குறியீடற்ற தரவு அடுத்த வாசிப்புக்காகத் தற்காலிகமாகச் சேமிக்கப்படுகிறது. தற்காலிகச் சேமிப்பு விண்டோவும் நிரம்பினால், rustls-இல் ஏற்கெனவே விலக்கப்பட்ட பதிவுகளும் அடுத்த வாசிப்புக்காகவே காத்திருக்கும்; பதிவேற்றத்துக்காக மாற்றாகக் காத்திருக்காது.
- தூய அரை-மூடல்: பயனர்-நிலை பாதையின் `shutdown` முதலில் `close_notify` அனுப்பி பிறகு கீழ்நிலை எழுதும் திசையை மூடுகிறது; மறுமுனை மூடப்பட்ட பிறகு படித்தல் 0 திருப்பி அளிக்கிறது, வெட்டுத்தொடர்ச்சியில் `UnexpectedEof` தெரிவிக்கிறது.
- கருவூல விலக்கல்: `ktls` அம்சத்தின் கீழ், பரிமாற்றத்தை வழங்கும் `AsKtlsFd` ஆனது `ktls_supported()` மற்றும் அடிப்படை விவரக்குறியைத் தெரிவிக்கிறது; கைகுலுக்கல் முடிந்து மீதமுள்ள தரவு இல்லாதபோது, சாவிகள் இயக்கியின் `install_ktls`-க்கு ஒப்படைக்கப்பட்டு, kTLS அமைக்கப்படுகிறது. பரிமாற்றமோ கருவூலமோ ஆதரிக்காவிட்டால், பயனர்-நிலையிலேயே தடையின்றித் தொடர்கிறது. இந்த crate நேரடியாக `hio_linux_sys`-ஐச் சார்ந்திராது.
- தடையற்ற கடத்தல் மற்றும் பூஜ்ய இணைப்பு: `TlsStream` ஆனது `AsDriverSock`-ஐ முன்வைக்கிறது; `hio_fs::send_file` நேரடியாக TLS ஓட்டத்தில் எழுதலாம். இந்த crate வெறுமையில் குழுமக் கண்காணிப்பு அம்சத்துடன் நேரடியாக இணைக்கப்படவில்லை; அழைப்பாளர் வெறுமையின்போது `into_parts` / `from_parts` மூலம் அடிப்படை `TcpStream` மற்றும் `TlsState`-ஐ மீட்டு, `hio_tcp::idle::IdleTcpSet` மூலம் நிர்வகிக்கலாம்.
- ALPN பேச்சுவார்த்தை: `alpn_protocol` கைகுலுக்கலில் தேர்ந்தெடுக்கப்பட்ட பயன்பாட்டுப் பிரோட்டோகாலத்தைத் திருப்பித் தருகிறது; 16 எழுத்து நீளமுள்ள சுருங்கிய சேமிப்பில் பொதுவான பிரோட்டோகாலங்களும் 14 எழுத்துகளுக்குள் உள்ள தனிப்பயன் பிரோட்டோகாலங்களும் ஒருங்கிணைக்கப்படுகின்றன; நீளமான பிரோட்டோகாலங்கள் தானாக மெலிந்த பெட்டி சேமிப்பிற்கு மாற்றப்படுகின்றன. கருவூல விலக்கலுக்குப் பின்னரும் `TlsStream`, `TlsSplit` மற்றும் `TlsState` முழுமையாகப் பாதுகாக்கப்படுகின்றன.
- பிழை உண்மைத்தன்மை: `TlsError::Io` நேரடியாக `hio_trait::IoError`-ஐத் தாங்குகிறது; அடிப்படைப் பிழை வகைகளும் மூலக் குறியீடுகளும் `io::Error`-க்கு மாற்றப்படும்போது இழக்கப்படுவதில்லை; இந்த மாற்றம் புதிய நினைவகம் ஒதுக்குவதில்லை.
- முழு-இருதிசைப் பிரிப்பு: `into_split_with` அழைப்பாளர் வழங்கும் பொதி மூலம் இணைப்பை `TlsReadHalf` மற்றும் `TlsWriteHalf` ஆகப் பிரிக்கிறது; இரண்டுமே `TlsSplit<R, W>`-ஐக் குறிப்பிடுகின்றன, ஒரே TLS நிலையைப் பகிர்ந்துகொள்கின்றன, ஒவ்வொரு திசைக்கும் ஒரு சிங்கிள்-கோர் கதவு உள்ளதால் வாசிப்பும் எழுத்தும் ஒரே நேரத்தில் முன்னேறலாம். `TlsSplit` ஆனது `is_ktls_offloaded`, `user_tls_size` மற்றும் `alpn_protocol` ஆகியவற்றை வழங்குகிறது.

## அடிப்படை வெளியேற்றத்திற்கு பிறகான அர்த்தவியல்

பதிவு பாதுகாப்பு அடிப்படைக்கு வழங்கப்பட்ட பிறகு, பயனர்-நிலையில் எந்த TLS பதிவும் திரும்ப விளக்கப்படவில்லை; இதனால் மூன்று வித்தியாசங்கள் எழுகின்றன:

- Linux kTLS பாதை 2 எழுத்து TLS `close_notify` எச்சரிக்கையை அடையாளம் கண்டு செயலாக்குகிறது; எதிர்த்தரப்பின் இயல்பான மூடலால் உருவாகும் `EIO`-வை சுத்தமாக EOF `Ok(0)`-ஆக மாற்றி, மற்ற உண்மையான `EIO`-க்களைப் பாதுகாக்கிறது. கையாளப்படாத மற்ற கட்டுப்பாட்டுப் பதிவுகள் (TLS 1.3-ன் `NewSessionTicket` போன்றவை) இன்னும் `EIO` மூலம் வெளிப்படுத்தப்படுகின்றன. விலக்கப்பட்ட பின்னர், எதிர்த்தரப்பு வழக்கமான `recv`/`read` மூலம் வாசித்தால், சேவையாளர் தரப்பு `send_tls13_tickets = 0` என அமைக்க வேண்டும்.
- அடிப்படை தன்னுடைய `close_notify` ஐ அனுப்ப முடியாது; வெளியேற்றத்திற்கு பிறகு `shutdown` TCP அரை-மூடல் மட்டுமே செய்யும்.
- KeyUpdate மற்றும் அமர்வு டிக்கெட் கேஷ் ஆகியவை பயனர்-நிலை நிலை இயந்திரத்துடன் சேர்த்து விடுவிக்கப்படுகின்றன. கருவூலம் பதிவுகளை விலக்குறியாக்குவதால் `KeyUpdate` மற்றும் `NewSessionTicket` ஆகியவை பயனர்-நிலைக்குத் திரும்புவதில்லை; kTLS-இல் புதிய சாவிகளை நிறுவும் இடைமுகமும் இல்லை. எனவே விலக்கப்பட்ட இணைப்பு `KeyUpdate`-ஐப் பின்தொடர்வதில்லை, மற்றும் குறியாக்கக் குழுப்பின் ரகசியத்தன்மை வரம்பையும் கண்காணிப்பதில்லை. நீண்டகால இணைப்புகள் அந்த வரம்பை எட்டுவதற்கு முன்பே மறுகட்டமைக்கப்பட வேண்டும் அல்லது பயனர்-நிலை TLS-இலேயே தொடர வேண்டும்.

## கோப்பு அமைப்பு

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` மற்றும் `KtlsState`. பொறுப்புகளின் அடிப்படையில் `connector.rs` (வாடிக்கையாளர் மற்றும் சேவையாளர் நுழைவாயில்கள்), `state.rs` (நிலை இயந்திரம் மற்றும் பதிவு ஜன்னல்), `record/` (பதிவு மறைகுறியாக்கம்-விலக்குறியாக்கம்: `mod.rs` வழிநடத்தல், `decrypt.rs` விலக்குறியாக்கம், `encrypt.rs` மறைகுறியாக்கம்), `drive.rs` (பரிமாற்ற இயக்கி), `rw.rs` (வாசிப்பு-எழுத்து பரிமாற்றம்), `handshake.rs` (கைகுலுக்கல், புதுப்பிப்பு மற்றும் மூடல்), `split.rs` (`TlsSplit` மற்றும் வாசிப்பு-எழுத்து அரைகள்), `sni.rs` (கூடுதல் ClientHello SNI கண்காணிப்பு மற்றும் துண்டுப் பகுப்பாய்வு), `ktls.rs` (கருவூல விலக்கல்), `idle.rs` (`TlsState` மற்றும் கட்டுப்பாட்டு-விலக்கல் நுழைவாயில்கள்) ஆகியவற்றாகப் பிரிக்கப்பட்டுள்ளது.
- `src/ktls.rs`: டிராஃபிக் சாவியை `KtlsKey`-ஆக மாற்றும் முழு Rust செயல்பாடு; விலக்கல் கண்டறிதலும் சாக்கெட் நிறுவலும் `AsKtlsFd` பரிமாற்ற ஒப்பந்தத்திற்கு உட்பட்டவை; இந்த crate தளப் பொட்டலத்திற்குப் பெயரிடுவதில்லை.
- `src/error.rs`: `TlsError` மற்றும் `io::Error`-க்கான மாற்றம்; `Io` மாறுபாடு `hio_trait::IoError`-ஐ அப்படியே பாதுகாக்கிறது.
- `examples/tls_echo.rs`: கைகுலுக்கல், எதிரொலிப்பு மற்றும் மூடலின் முழு விளக்ககாட்சி; `examples/sni_resolver.rs`: SNI பகுப்பாய்வு திருப்பி அழைப்பு மூலம் கொண்டுவரப்படும் அமைப்புகளுடன் கைகுலுக்கலை விளக்குகிறது.

## பயன்பாடு மற்றும் இடைமுகங்கள்

வாடிக்கையாளர் `TlsConnector::connect`-ஐப் பயன்படுத்துகிறது; சேவையாளர் `TlsAcceptor::accept`-ஐப் பயன்படுத்துகிறது. இரண்டுமே `TlsIo`-ஐச் செயல்படுத்தும் ஏதேனும் ஓட்டத்தை ஏற்றுக்கொள்கின்றன, மேலும் இரண்டையும் பிரதிகளாக்கலாம்; உருவாக்கும்போது வழங்கப்படும் `Rc<BufPool>` ஒவ்வொரு ஓட்டத்திற்கும் ஜன்னலை வழங்கி, மையப் பஃபருடன் ஒரே 1 Hz மீட்பு அமைப்பைப் பகிர்ந்துகொள்கிறது.

`TlsIo` சாதாரண கட்டுமானத்தில் `AsyncReadRentVec + AsyncWriteRentVec`-க்குச் சமமானது; Linux-இல் `ktls` இயக்கப்பட்டிருந்தால் `AsKtlsFd`-ஐயும் தேவைப்படுத்துகிறது. `TlsStream::get_ref` அடிப்படைப் பரிமாற்றத்தைக் கடனாக எடுக்கிறது.

சான்றிதழ் SNI-க்கு ஏற்ப மாறும்போது `TlsAcceptor::accept_with_resolver`-ஐப் பயன்படுத்தவும். இது முதல் ClientHello-வைப் பூல்-செய்யப்பட்ட துண்டில் படிக்கிறது; கிளையென்ட் வழங்கிய தளப்பெயரைக் கொண்டு புலனீட்டல் பின்னிழுப்புக்காகக் காத்திருந்து, அதே துண்டைக் கைகுலுக்கலுக்கு வழங்குகிறது; எனவே குறியாக்கப்பட்ட உரை மீண்டும் படிக்கப்படாது. பின்னிழுப்பு `None`-ஐத் திருப்பியளித்தால், `TlsError::NoCertificate` மூலம் இணைப்பு முடிக்கப்படும்.

பின்வரும் எடுத்துக்காட்டு `examples/sni_resolver.rs`-க்கு இணையானது:

```rust
//! ஒரு மாதிரி TLS இணைப்பிலிருந்து SNI மூலம் சர்வர் அமைப்பைப் புலனிடுதல்.
//!
//! சான்றிதழ் செயல்முறைக்குள் உருவாக்கப்படுகிறது; புலனீட்டல் பின்னிழுப்புக்கு கிளையென்ட் வழங்கிய தளப்பெயரைக் காண முடியும், சர்வர் ஒரு சுமைத் தரவைப் படித்த பிறகு
//! இணைப்பை மூடுகிறது. முழுச் செயல்முறையும் நிர்ணயக்கூடிய நினைவகப் பின்னணியில் இயங்குகிறது.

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

/// தன்னிலைப் பிரமாணப்பட்ட சான்றிதழ் தாங்கும் சர்வர் பெயர்.
const SERVER_NAME: &str = "tenant.example.com";

/// கிளையென்ட் அனுப்பும் பைட்டுகள்.
const PAYLOAD: &[u8] = b"ping";

/// ஒரே தன்னிலைப் பிரமாணப்பட்ட சான்றிதழுக்கான கிளையென்ட் மற்றும் சர்வர் அமைப்புகளை உருவாக்குதல்.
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

`parse_client_hello_sni` என்பது QUIC-இன் `CRYPTO` ஓட்டம் மறுபயன்படுத்தும் வகையில் ஒரே துண்டுப் புலனீட்டியை வெளிப்படுத்துகிறது: ClientHello-வின் கைகுலுக்கல் உடல் (ஒரு பைட்டு வகை மற்றும் மூன்று பைட்டு நீளம் ஆகியவற்றைத் தவிர) வழங்கப்பட்டால், முதல் DNS பெயரைப் படிக்கிறது.

கேஷ் தந்திரத்தை அழைப்பவரே பொறுப்பேற்க வேண்டும்; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) இந்த இணைப்புப் புள்ளியின் அடிப்படையில் ஒற்றை-கோர் சான்றிதழ் கேஷை வழங்குகிறது.

அடிப்படை வெளியேற்றத்தை திறக்க, முதலில் விசை பிரிவை திறந்து, பிறகு Linux கட்டுப்பாட்டில் `ktls` சக்தியை திறக்கவும்:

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

## கருவித்தள வெளியேற்ற நிலை

`TlsStream::ktls_state()` இந்த இணைப்பு எந்த நிலைக்கு வந்துள்ளது என்பதைக் காட்டுகிறது; `is_ktls_offloaded()` என்பது `ktls_state() == KtlsState::Offloaded` என்பதற்குச் சமமானது:

- `Unsupported`: தற்போதும் பயனர் நிலை TLS-ஆகவே உள்ளது—கட்டமைப்பில் `ktls` இல்லை, பரிமாற்றத்தால் அம்பலப்படுத்தியைப் பெற முடியவில்லை, கருவித்தளத்தில் `tls` பிரிவு இல்லை, அல்லது பயனர் நிலை நிலைப்படிப்பு இன்னும் காலியாக்கப்படாத பதிவுகளைத் தாங்கியிருக்கிறது;
- `CipherUnsupported`: பேசி ஒப்புக்கொள்ளப்பட்ட குறியாக்கத் தொகுப்புக்கு கருவித்தளப் பதிவு வடிவம் இல்லை; கருவித்தளம் மற்ற தொகுப்புகளை வெளியேற்ற முடிந்தாலும் இது பயனர் நிலையிலேயே தொடரும்;
- `Offloaded`: கருவித்தளம் பதிவுப் பாதுகாப்பை ஏற்றுக்கொண்டது; பயனர் நிலை நிலைப்படிப்பு விடுவிக்கப்பட்டுவிட்டது;
- `Failed`: சாவிப் பரிமாற்றம் பயனர் நிலை நிலைப்படிப்பை ஏற்கெனவே எடுத்துக்கொண்ட பிறகும் நிறுவல் தோல்வியடைந்தது; இதனால் இணைப்பு முதல் `ConnectionAborted` பிழையைக் காட்டும்.

`hio_trait::Cap::ktls` என்பது "தொகுப்பு நேரமும் கண்டறிதல் நேரமும் கிடைக்கக்கூடியது" என்பதைக் குறிக்கிறது; `KtlsState` என்பது "இந்த ஓட்டம் உண்மையில் எந்த நிலைக்கு வந்துள்ளது" என்பதைக் குறிக்கிறது. இவ்விரண்டையும் கலக்கக் கூடாது. `USER_TLS_SIZE` என்பது ஒரு பயனர் நிலை இணைப்பு நிலைப்படிப்பின் அதிகபட்ச பைட்டு அளவு; `user_tls_size` அந்த ஓட்டம் தற்போது பயன்படுத்தும் அளவைத் திருப்பியளிக்கிறது; வெளியேற்றப்பட்ட பிறகு அது 0 ஆகும்.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` மற்றும் `ktls_key_of_raw` ஆகியவை rustls பதிப்பு, குறியாக்கத் தொகுப்பு மற்றும் போக்குவரத்துச் சாவி களை kTLS குறிப்பீடுகளாக மாற்றுவதை வெளிப்படுத்துகின்றன; இவை கட்டுப்பாட்டுப் பக்க நிறுவல் அளவுருக்களை உருவாக்கும்போது மட்டுமே பயன்படுத்தப்படுகின்றன.

rustls உள்ளமைவில் `alpn_protocols` ஐ அமைத்த பிறகு, கைபிடி முடிந்ததும் கலந்தொடர்பு முடிவை விசாவிடலாம்:

```rust
let proto = tls.alpn_protocol();
```

## படி/எழுது பிளவு

கைபிடி முடிந்த பிறகு `TlsStream` ஐ இரண்டாகப் பிரித்து படித்தலும் எழுதுதலும் தனித்தனியாக முன்னேறச் செய்யலாம்:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ஒரே ஒரு `FnOnce(S) -> (R, W)` மட்டுமே ஏற்கிறது; எனவே TLS அடுக்கு எந்த குறிப்பிட்ட சாகட் வகையின் மீதும் சாராது, பரிமாற்றத்தைப் பிரிக்கக்கூடிய எந்த மூடுபொறியும் வேலை செய்யும்.

இரண்டும் TLS நிலையும் இரண்டு திசைகளின் ஒற்றை-கர்ள் மூடுகளையும் பகிர்ந்து கொள்கின்றன: குறியாக்க தரவை படிப்பது படி மூட்டையை மட்டுமே எடுக்கும், பதிவு அனுப்புவது எழுது மூட்டையை மட்டுமே எடுக்கும்; ஒரு முனை வலைக்காக காத்திருக்கும்போது மற்ற முனை இன்னும் அனுப்ப முடியும். ஒவ்வொரு பாகத்தும் `is_ktls_offloaded`, `user_tls_size` மற்றும் `alpn_protocol` ஐ வழங்குகிறது. பிளவுக்கு பிறகான ALPN ஒரே எழுத்து முன்நிலையால் பதிலளிக்கப்படுகிறது; `h2`, `http/1.1`-க்கு தவிர மற்ற சட்டங்கள் பிளவுக்கு முன் `TlsStream` மட்டுமே தெரிவிக்கும்.

கீழே உள்ள முழுமையான இயக்கக்கூடிய எடுத்துகாட்டு `examples/tls_echo.rs`-க்கு பொருந்தும்:

```rust
//! TLS கேட்பான் மற்றும் TLS கிளையென்ட் மூலம் ஒரு சுமைத் தரவை எதிரொலித்தல்.
//!
//! நிர்ணயக்கூடிய நினைவகப் பின்னணியில் நிரல் இயங்குகிறது: சான்றிதழ் செயல்முறைக்குள் உருவாக்கப்படுகிறது; இருபுறங்களின் கைகுலுக்கல்களும் ஒற்றை-கோர் செயல்படுத்தியால்
//! சுழற்சியாக முன்னேற்றப்படுகின்றன; எனவே அச்சிடப்படும் சுமைத் தரவின் நீளம் எந்தத் தளத்திலும் ஒரே மாதிரியாக இருக்கும்.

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

/// தன்னிலைப் பிரமாணப்பட்ட சான்றிதழ் தாங்கும் சர்வர் பெயர்.
const SERVER_NAME: &str = "localhost";

/// கிளையென்ட் அனுப்பி, மீண்டும் பெற எதிர்பார்க்கும் பைட்டுகளின் எண்ணிக்கை.
const PAYLOAD_LEN: usize = 64 * 1024;

/// ஒரே தன்னிலைப் பிரமாணப்பட்ட சான்றிதழுக்கான கிளையென்ட் மற்றும் சர்வர் அமைப்புகளை உருவாக்குதல்.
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
    // சர்வர் ஒரு இணைப்பை ஏற்றுக்கொண்டு, ஒரு சுமைத் தரவைப் படித்து அதையே அப்படியே திருப்பி அனுப்புகிறது.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // கிளையென்ட் முதலில் மூடப்படுகிறது; அதற்கு முன்பு எதிரொலிக்கப்பட்ட தரவை இன்னும் படியெடுக்க முடியும்.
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

    // கிளையென்ட்டின் மூடுதல் அறிவிப்பு சர்வரின் படிப்பை முடிக்கிறது; பரிமாற்ற மூடுதலுக்கு முன்பு சர்வர்
    // தனது மூடுதல் அறிவிப்பை வெளியிடுகிறது.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## செயல்திறன் மதிப்பீட்டு விவரங்கள்

${ ./bench/detail.md }
