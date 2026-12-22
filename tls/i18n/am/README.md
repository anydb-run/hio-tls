# hio_tls

የhio TLS ንብርብር ነው። በቀጥታ የ[rustls](https://docs.rs/rustls)ን ያለ ቡፈር ሁኔታ ማሽን ያስኬዳል፣ በማንኛውም `AsyncReadRentVec + AsyncWriteRentVec` ፍሰት ላይ ይሠራል፣ ለእያንዳንዱ ግንኙነት ገጣሚ 16 KB የመላኪያና የመቀበያ ቡፈር አይይዝም።

የተጠገበ ማጠጋጋታ በአንድ የአሠማሪያ-ፖክ ቁስ ውስጥ ሲገባ በቦታው ለrustls ይሰጣል፣ የተገለጸው ውጤት በቀጥታ ጠቃሚው የገቢ አሠማሪያ ውስጥ ይጻፋል፤ ቁሱ ከጠቀመ በፍጠን ለፖኩ ይመለሳል። ወረዳ የመረጃ ግጭት ምንም የአሠማሪያ ቁስ አይይዝም፣ የተጠቃሚ አቅጣ የሁሌ-ሁኔታ መጋገሪያ ግድግዳ 1.2 KB ነው።

በነባሪ ይህ ባህሪ አይቀላቀልም። በLinux ላይ `ktls` ከተቀላቀለ በኋላ፣ እገጋው ሲጠናቀቅ የማስተላለፍና የማቀበያ ቁልፎች ወደ ከርነል ይላካሉ፦ የመዝገብ ጥበቃ ወደ ሶኬቱ ይዛው፣ በተጠቃሚ ሁኔታ የTLS ሜሞሪ ወደ 0 ይቀንሳል፣ እንደ `send_file` ያሉ ዜሮ-ኮፒ ላኪዎች በቀጥታ በተደበቀው ግንኙነት ላይ ሊሠሩ ይችላሉ። `ktls_compiled()` በኮምፓይል ጊዜ የአሁኑ ግንባታ ይህንን ችሎታ እንዳለው ይገልጻል፤ ከርነልን አይመርምርም።

## የአፈጻጸም ግምገማ

${ ./bench.md }

## ዋና ዋና ባህሪያት

- ያለ-አሠማሪ የሁሌ-ሁኔታ መጋገሪያ፦ ግጭቱ የrustlsን ሁኔታ እና የቁልፍ ሰንጠረዥ ብቻ ይቆጣል፣ ሊበዙ የሚችሉ የመዝገብ ድርብስ አሠማሪያ የለም።
- ወረዳ ዜሮ መክፈፈጥ፦ የማጠጋጋታ መስክ (`rx_buf`) እና የጊዜ-ጊዜ የተገለጸ (`PlainBuf`) ሁለት ንጽጽር የሚያጠብቁ በፍላጎት የሚመጡ ቁሶች ናቸው፣ እያንዳንዱ ከጠረፈ ወይም ከወረዳ ሲሆን ወዲያውኑ ወደ `BufPool` ይመለሳል፣ `live_block_cnt` ወደ 0 ይመለሳል፤ የማጠጋጋታ መስክ ከ4 KB ጀምሮ በፍላጎት ይሳጥ።
- በመዝገብ ደረጃ የሚከናወን ስትሪም አንባቢ/ጽሑፍ፦ በእያንዳንዱ አንባቢያ አንድ መዝገብ ብቻ ይታነብና ይታይላል፤ በትልቅ ቡፈር የሚደረግ ጽሑፍ በራሱ ወደ ብዙ መዝገቦች ተከፋልሎ፣ በአንድ ጥሪ ውስጥ እስከ 64 KB ድረስ በቡድን ይላካል፤ የተዋሃደው የተደበቀ ጽሑፍ እንደ አንድ የፑል ብሎክ በአንድ `write_all` ይጻፋል፣ በትንሽ ቡፈር የቀረው ግልጽ ጽሑፍ ግን እስከ ቀጣዩ አንባቢያ ድረስ ይቀመጣል፤ የማከማቻ መስኮቱም ሲሞላ፣ rustls ውስጥ ከተከፈቱት መዝገቦች የቀሩትም ለቀጣዩ አንባቢያ ይቀራሉ፤ ስለዚህም ለማስተላለፍ አይጠብቁም።
- ንጹፍ ግማሽ-ዝግ፦ የተጠቃሚ አቅጣ መንገድ `shutdown` በቅድሚያ `close_notify` ይላል ወዲያ ሳጹን የጻሪ አቅጣ ይጭዛል፤ ሌላው ጫፍ ሲጭዝ መጣ 0 ይመልሳል፣ ካጠቆ ግን `UnexpectedEof` ይወጣል።
- ወደ ከርነል ማሸጋገር፦ በ`ktls` ባህሪ ሥር የማስተላለፊያው `AsKtlsFd`፣ `ktls_supported()`ን እና ነጻውን ዲስክሪፕተር ይገልጻል፤ እገጋው ከተጠናቀቀና የቀረ ምንም ዳታ ከሌለ፣ ቁልፎቹን ወደ ድራይቩ `install_ktls` ይላካሉ፣ ድራይቩም kTLSን ይጫናል። ማስተላለፊያው ወይም ከርነል ካልደገፈ፣ ያለ ምንም ችግር በተጠቃሚ ሁኔታ ይቆያል። ይህ crate በቀጥታ `hio_linux_sys`ን አይመረኮዝም።
- ቀጥተኛ ማስተላለፍና ዜሮ ጥገኝነት፦ `TlsStream` የ`AsDriverSock`ን ማስተላለፍ ይዞ ያስተላልፋል፣ `hio_fs::send_file`ም በቀጥታ በTLS ፍሰት ላይ ሊጽፍ ይችላል። ይህ crate የባዶነት ጊዜ የቡድን ማጥበቂያ ባህሪን በቀጥታ አይገናኝም፤ ጠራሚው በባዶነት ጊዜ `into_parts` / `from_parts`ን በመጠቀም የመሠረቱን `TcpStream` እና `TlsState` መልሰ `hio_tcp::idle::IdleTcpSet` ለማስተዳደር ሊያስገባ ይችላል።
- የALPN ስምምነት፦ `alpn_protocol` በእገጋ ጊዜ የተመረጠውን የአፕሊኬሽን ፕሮቶኮል ይመልሳል፤ በ16 ባይቶች ጠባቃ ማከማቻ ውስጥ የተለመዱ ፕሮቶኮሎችና ከ14 ባይቶች የማይበልጡ የቻልኩ ፕሮቶኮሎች በቀጥታ ይቀመጣሉ፣ ከዚህ በላይ የሚሄዱ ፕሮቶኮሎች ግን በራሳቸው ወደ ቀለል የማከማቻ ይመለሳሉ፤ `TlsStream`፣ `TlsSplit` እና `TlsState` ከርነል ከተሸጋገረ በኋላም ሙሉ በሙሉ ይቆያሉ።
- የስህተት ትክክለኛነት፦ `TlsError::Io` የ`hio_trait::IoError`ን በቀጥታ ይይዛል፤ የመሠረቱ የስህተት ዓይነቶችና የመጀመሪያ ኮዶች ወደ `io::Error` ሲለወጡ አይጠፉም፣ ለውጡም ምንም ማከማቻ አይመድብም።
- ሙሉ-ዱፕሌክስ ማከፋፈል፦ `into_split_with` በጠራሚው የሚሰጥ ፕላን በመጠቀም ግንኙነቱን ወደ `TlsReadHalf` እና `TlsWriteHalf` ይከፍላል፤ ሁለቱም ወደ `TlsSplit<R, W>` ይገጣጠማሉ፣ ተመሳሳይ የTLS ሁኔታን ይጋራሉ፣ ለእያንዳንዱ አቅጣጫ አንድ የአንድ-ኮር በር ስላለ፣ አንባቢያና ጽሑፍ በአንድ ጊዜ ሊቀጥሉ ይችላሉ። `TlsSplit`፣ `is_ktls_offloaded`፣ `user_tls_size` እና `alpn_protocol`ን ያቀርባል።

## ኒል ልቀት ከተፈጸመ በኋላ ስሜታ

የመዝገብ ጥበቃ ለኒል ከተሰጠ በኋላ፣ የተጠቃሚ አቅጣ ምንም TLS መዝገብ አይቀንስም፣ ከዚህ ሶስት ልዩነቶች ይወጣሉ፦

- የLinux kTLS መንገድ 2 ባይቶች የTLS `close_notify` ማስጠንቀቂያን ይለይና ይጠቀማል፣ የተቃራኒው ወገን በመደበኛ ሁኔታ ሲዘጋ የሚፈጠረውን `EIO` ወደ EOF `Ok(0)` በጽሩ ይቀይረዋል፣ ሌሎቹን እውነተኛ `EIO`ዎች ግን ይጠብቃል። ሌሎች ያልተቀበሉ የቁጥጥር መዝገቦች (እንደ TLS 1.3 `NewSessionTicket`) አሁንም በ`EIO` ይገለጣሉ፤ ከርነል ከተሸጋገረ በኋላ የሚሠራው ሰርቨር፣ የተቃራኒው ወገን በመደበኛ `recv`/`read` ካነበበ፣ `send_tls13_tickets = 0` ሊያደርግ ይኖርበታል።
- ኒሉ በራሱ `close_notify` ላይልል፤ ኒል ከተለቀቀ በኋላ `shutdown` ት.ሲ.ፒ ግማሽ-ዝግ ብቻ ያከናውናል።
- `KeyUpdate` እና የስብስብ ቲኬት ካሽ በተጠቃሚ ሁኔታ ማሽኑ ሲፈቱ ይፈታሉ። ከርነል መዝገቦችን ስለሚያጸዳ፣ `KeyUpdate` እና `NewSessionTicket` ወደ ተጠቃሚ ሁኔታ አይመለሱም፤ kTLSም አዲስ ቁልፍ የሚጫን መገናኛ አይኖረውም። ስለዚህ ከርነል ከተሸጋገረ በኋላ ግንኙነቱ `KeyUpdate`ን አይከተልም፣ የክሪፕቶግራፊ ስዊቶችን የጥብቅነት ወሰንም አይከታተልም፤ ረጅም ጊዜ ለሚቆዩ ግንኙነቶች ወሰኑ ከመድረሱ በፊት ራሳቸው እንደገና መገንባት ወይም በተጠቃሚ ሁኔታ TLS ውስጥ መቆየት ይኖርባቸዋል።

## የፋይል አደራደር

- `src/stream/`፦ `TlsConnector`፣ `TlsAcceptor`፣ `TlsStream`፣ `TlsReadHalf`፣ `TlsWriteHalf`፣ `TlsIo`፣ `SecretExtract` እና `KtlsState`። በተግባራቸው መሠረት `connector.rs` (የክላይንትና የሰርቨር መግቢያዎች)፣ `state.rs` (የሁኔታ ማሽንና የመዝገብ መስኮት)፣ `record/` (የመዝገብ ማጸዳዳትና ማስደበቅ፦ `mod.rs` ማከፋፈያ፣ `decrypt.rs` ማጸዳዳት፣ `encrypt.rs` ማስደበቅ)፣ `drive.rs` (የማስተላለፍ ድራይቭ)፣ `rw.rs` (የአንባቢያና ጽሑፍ ማስተላለፍ)፣ `handshake.rs` (እገጋ፣ ማሻሻያና መዝጊያ)፣ `split.rs` (`TlsSplit` እና የአንባቢያና ጽሑፍ ግማሾች)፣ `sni.rs` (የClientHello SNI እየጨመረ መመልከትና የክፍል ተንታኝ)፣ `ktls.rs` (ወደ ከርነል ማሸጋገር)፣ `idle.rs` (`TlsState` እና የመገንባትና መፍታት መግቢያዎች) የተከፋፈሉ ናቸው።
- `src/ktls.rs`፦ ከፍሰት ቁልፍ ወደ `KtlsKey` የሚደረገውን የጥራት Rust ለውጥ ይይዛል፤ የማሸጋገር መመርመርና ሶኬት ማስገጠም የ`AsKtlsFd` የማስተላለፊያ ውሎች ናቸው፤ ይህ crate ለፕላትፎርም ፓኬጅ ስም አይሰጥም።
- `src/error.rs`፦ `TlsError`ን እና ወደ `io::Error` ያለውን ማዛመድ ይይዛል፤ የ`Io` ልዩነት `hio_trait::IoError`ን ምንም ሳይለውጥ ይጠብቃል።
- `examples/tls_echo.rs`፦ እገጋን፣ ማስመለስንና መዝጊያን ሙሉ በሙሉ ያሳያል፤ `examples/sni_resolver.rs` ደግሞ በSNI ትንታኔ ኮልባክ የሚቀርብ ኮንፊገሬሽን ያለውን እገጋ ያሳያል።

## አጠቃቀምና መገናኛዎች

ክላይንት `TlsConnector::connect`ን፣ ሰርቨር ደግሞ `TlsAcceptor::accept`ን ይጠቀማሉ። ሁለቱም `TlsIo`ን የሚያከናውን ማንኛውንም ፍሰት ይቀበላሉ፣ እንዲሁም ሊቀዱ ይችላሉ፤ በመገንባት ጊዜ የሚሰጠው `Rc<BufPool>` ለእያንዳንዱ ፍሰት መስኮት ይሰጣል፣ እና ከዋናው ቡፈር ጋር የአንድን 1 Hz የመልሶ ማስገቢያ ሥርዓት ይጋራል።

`TlsIo` በመደበኛ ግንባታ `AsyncReadRentVec + AsyncWriteRentVec` ጋር እኩል ነው፤ በLinux ላይ `ktls` ከተቀላቀለ ግን `AsKtlsFd`ንም ይጠይቃል። `TlsStream::get_ref` የመሠረቱን ማስተላለፊያ በመዋህድ ይሰጣል።

ሴርቴፊቶች በ SNI ለውጥ ጊዜ `TlsAcceptor::accept_with_resolver`ን ይጠቀሙ። ይህ የመጀመሪያውን ClientHello ወደ የቦጣልታ ስፋት ያነቃል፣ በክሊየንቱ የሰጠውን የሆስት ስም በመጠቀም ገደብ ለመፍታት ተመልሳ ይጠታል፣ ከዚያም ያውን ራስ-ቶም ስፋት ወደ ግርግር ያስረክባል፣ ስለዚህ ጥርሰትን እንደገና አይነቃውም። ተመልሳ `None` ሲመልስ በ `TlsError::NoCertificate` ግንኙነቱ ያጠናቀቃል።

የሚከተለው ምሳሌ `examples/sni_resolver.rs` ይመሳሰል፦

```rust
//! ከተሰራገበ TLS ግንኙነት SNI በመጠቀም የገንኘት አቀማመጥን ያስፈትሳል።
//!
//! ሴርቴፊቶች በፕሮሰስ ውስጥ ይፈጠራሉ፣ የገደብ ተመልሳ በክሊየንቱ የሰጠውን የሆስት ስም ማየት ይችላል፣ ገንኘቱ አንድ ክፍተት ክፈትን ያነቃና
//! ግንኙነቱን ይዘጋል። ሙሉው ሂደት በየተወሰነ ውጤት የማስታወሻ ተዋጫይ ላይ ይሠራል።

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

/// በራስ-ተቀባይ ሴርቴፊት የተደረገው የገንኘት ስም።
const SERVER_NAME: &str = "tenant.example.com";

/// ክሊየንቱ የላኩ ባይቶች።
const PAYLOAD: &[u8] = b"ping";

/// ከተመሳሳይ ራስ-ተቀባይ ሴርቴፊት የክሊየንት እና የገንኘት አቀማመጥን ለመገንባት።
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

`parse_client_hello_sni` ያውን ራስ-ቶም የቅርጭብ ማጣሪያ ያሳይታል፣ ለ QUIC `CRYPTO` ስፇት ገንዳ ጠቀም ይጠቀማል፦ የ ClientHello ግርግር ይዘትን ያስገባ (አንድ ባይት ዓይነት እና ሦስት ባይት ርዝመት ሳይገኛ)፣ የመጀመሪያውን DNS ስም ያነቃል።

የማቆያ ዘዴን በተጠቃሚ ጥናቅ ነው፣ [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) በእነዚህ ላይ ተጨማሪ የአንድ-አካል ሴርቴፊት ማቆያ ይሰጣል።

የኒል ልቀት ለመጠቀም፣ በፍጥነት ቁልፍ ልቀት ይከፈቱ፣ ከዚያ በሊኒክስ ሥነ-ሥርጭት `ktls` ባህሪ ይቆጣ፦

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

## የኬርኔል ማስተላለፊያ ሁኔታ

`TlsStream::ktls_state()` ይህ ግንኙነት ስንት ደረጃ ላይ እንዳለ ያሳያል፣ `is_ktls_offloaded()` ደግሞ `ktls_state() == KtlsState::Offloaded` ሁኔታ ይሰራል፦

- `Unsupported`፦ አሁን ተጠቃሚ-ጎን TLS ነው——ቅላት ውስጥ `ktls` የለም፣ ማስተላለፊያ ባዶ መግለጫዎችን ማግኘት አልቻለም፣ ኬርኔል `tls` ሞዱል የለም፣ ወይም ተጠቃሚ-ጎን ከስታት ሜካኒዝ አልተፈናጁትም መዝገቦች አሉ፤
- `CipherUnsupported`፦ በግርግር የተገኘው የመስፈርት ስብስብ ኬርኔል መዝገብ ቅርጸት የለውም፣ ግንኙነቱ ኬርኔል ሌላ ስብስብ ቢተላለፍም በተጠቃሚ-ጎን ይቀጥላል፤
- `Offloaded`፦ ኬርኔል መዝገብ ጥበቃን ይቀበላል፣ ተጠቃሚ-ጎን ከስታት ሜካኒዝ ሰጥቶታል፤
- `Failed`፦ የተለይ ሽግግር ተጠቃሚ-ጎን ከስታት ሜካኒዝን ቀበላ ግን ማቀድ አልተሳለም፣ ግንኙነቱ ከዚያ በኋላ `ConnectionAborted` ግጭት ይሰጣል።

`hio_trait::Cap::ktls` "በግንባታ እና በፈተና ጊዜ አክቲቭ" ይገልጻል፣ `KtlsState` ደግሞ "ይህ ስፇት በተግባር ስንት ደረጃ ላይ ደርሷል" ይገልጻል፣ ሁለቱን አያላያዙ። `USER_TLS_SIZE` የተጠቃሚ-ጎን ግንኙነት ከስታት ሜካኒዝ የባይት ሰገረ-ገደብ ነው፣ `user_tls_size` ይህን ስፇት በአሁኑው ያለውን መጠን ይመልሳል፣ በማስተላለፊያ ካደረገ በኋላ ዜሮ ይሆናል።

`ktls_version`፣ `ktls_cipher`፣ `ktls_key_of_secret` እና `ktls_key_of_raw` የ rustls ስሪት፣ የመስፈርት ስብስብ እና የፍሰት ቁልፍ ወደ kTLS ቅድመ-ግብረት መቀየሪያ ያሳያሉ፤ እነዚህ በመሥሪያ ጎን የማቀሻ ግምቶችን ሲገነባ ያገለግላሉ።

በrustls ግዛት `alpn_protocols` ሲገዘብ፣ ግጭት ከጨረሰ በኋላ ውጤቱ ሊፈተሽ ይቻላል፦

```rust
let proto = tls.alpn_protocol();
```

## የመጣ/መጻ ማጣመር

ግጭት ከጨረሰ በኋላ `TlsStream`ን ወደ ሁለት ግማሾች ማጣመር ይቻላል፣ መጣ እና መጻ ገባዝ ይፈጸማሉ፦

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` አንድ `FnOnce(S) -> (R, W)` ገዢ ብቻ ይቀበላል፣ ስለዚህ TLS ሥርጭት ለወሳኝ ሶኬት ዓይነት አይጠይቅም፣ ማንኛውም የፍሰት ማጣመሪያ ክርስ ሊሠራ ይችላል።

ሁለቱ ግማሾች TLS ሁኔታ እና ሁለት አቅጣዎች የራስ-ሰር ግርጌር ይጋራሉ፦ የማጠጋጋታ መጣ የመጣን ግርጌር ብቻ ይይዝ፣ የመዝገብ መጻ የመጻን ግርጌር ብቻ ይይዝ፣ አንዱ ንጥጎ ከጠበቀ በኋላ ሌላው ገባዝ ሊል ይችላል። እያንዳንዱ ግማሽ `is_ktls_offloaded`፣ `user_tls_size` እና `alpn_protocol` ይሰጣል። ማጣመር ከተፈጸመ በኋላ ALPN በአንድ ባይት አሠማሪያ ይመለሳል፣ `h2`፣ `http/1.1` ከሆነ የማይመለስ፣ ብቻ ማጣመር ከፈጸመ በኋላ `TlsStream` ብቻ ይገልጸዋል።

የክብ ተግባራዊ ምሳሌ `examples/tls_echo.rs` ይገባል፦

```rust
//! በ TLS ማዳመጫ እና TLS ክሊየንት አንድ ክፍተት ክፈትን አሳይ።
//!
//! ፕሮግራሙ በየተወሰነ ውጤት የማስታወሻ ተዋጫይ ላይ ይሠራል፦ ሴርቴፊቶች በፕሮሰስ ውስጥ ይፈጠራሉ፣ በሁለቱም ጫፎች ግርግር በአንድ-አካል ሠራተኛ
//! በመጠቀም ይሸጋገራል፣ ስለዚህ በማንኛውም መዋቅር ላይ የሚጠቀሰው የክፍተት መጠን አንድ ይሆናል።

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

/// በራስ-ተቀባይ ሴርቴፊት የተደረገው የገንኘት ስም።
const SERVER_NAME: &str = "localhost";

/// ክሊየንቱ የላክ እና የሚጠበቅ አሳይ መጠን።
const PAYLOAD_LEN: usize = 64 * 1024;

/// ከተመሳሳይ ራስ-ተቀባይ ሴርቴፊት የክሊየንት እና የገንኘት አቀማመጥን ለመገንባት።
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
    // ገንኘቱ አንድ ግንኙነት ይቀበላል፣ አንድ ክፍተት ክፈትን ያነቃና በተመሳሳይ መልኩ ይመልሳል።
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ክሊየንቱ በቅድመ ይዘጋ፤ ከዚያ በፊት የተመለሰው ዳታ አይነቀ።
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

    // የክሊየንቱ የመዘጊያ መረጃ የገንኘቱን ማነቃት ያቋራል፣ ገንኘቱ በማስተላለፊያ ከመዘጋት በፊት
    // ባራኛውን የመዘጊያ መረጃ ይላካል።
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## የፍጥነት ፍተሻ ዝርዝር

${ ./bench/detail.md }
