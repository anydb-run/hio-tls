# hio_tls

hio चा TLS स्तर. तो थेट [rustls](https://docs.rs/rustls) च्या बफररहित स्टेट मशीनला चालवतो आणि कोणत्याही `AsyncReadRentVec + AsyncWriteRentVec` स्ट्रीमवर चालतो; आता प्रत्येक कनेक्शनसाठी 16 KB चे रिसीव आणि सेंड बफर सतत राखण्याची गरज नाही.

छिफ़्टन एका बफर-पूल ब्लॉकमध्ये वाचून ठिकाणीच rustls ला निष्कासनासाठी दिली जाते; उद्घाटन झालेला मूळ मजकूर थेट कॉलर्स बफरमध्ये लिहिले जातो; ब्लॉक वापरून संपताच तो लगेच पूलमध्ये परतला जातो. निष्क्रिय कंटिन्ज्युटी कनेक्शन कोणताही बफर ब्लॉक घेत नाही, यूझर-स्टेट मशीन सुमारे 1.2 KB आहे.

डीफॉल्टने हे फीचर सक्रिय केलेले नसते. Linux वर `ktls` सक्रिय केल्यानंतर, हँडशेक पूर्ण होताच रिसीव आणि सेंड कीज कर्नेलकडे सोपवल्या जातात: रेकॉर्ड संरक्षण सॉकेटमध्ये हलते, यूझर-स्पेसमधील TLS मेमरी 0 पर्यंत कमी होते आणि `send_file` यांसारखे झिरो-कॉपी सेंडर्स थेट एन्क्रिप्ट केलेल्या कनेक्शनवर काम करू शकतात. `ktls_compiled()` कंपाइलेशनवेळी सध्याच्या बिल्डमध्ये ही क्षमता आहे की नाही ते सांगते; ते कर्नेलची तपासणी करत नाही.

## कार्यक्षमता मूल्यमापन

${ ./bench.md }

## मुख्य वैशिष्ट्ये

- बफरहीन स्थितिकी मशीन: कनेक्शन फक्त rustls ची स्थिती आणि किई-तालिका राखते, वाढवता येणारी रिकॉर्ड ड्यूल-बफर नाही.
- निष्क्रिय वेळी शून्य वापर: छिफ़्टन विंडो (`rx_buf`) आणि आंतरिम मूळ मजकूर (`PlainBuf`) हे दोन स्वतंत्र आवश्यकतेनुसार विचारले जाणारे ब्लॉक आहेत, प्रत्येक शून्य किंवा निष्क्रिय झाल्यावर लगेच `BufPool` मध्ये परतले जाते, `live_block_cnt` 0 वर परत जातो; छिफ़्टन विंडो 4 KB पासून आवश्यकतेनुसार वाढते.
- रेकॉर्ड-स्तरीय स्ट्रीमिंग रीड-राइट: प्रत्येक वाचनात एक रेकॉर्ड प्रक्रिया केला जातो; मोठ्या बफरमधील लेखन स्वयंचलितपणे अनेक रेकॉर्डमध्ये विभागले जाते आणि एकाच कॉलमध्ये कमाल 64 KB पर्यंत बॅचमध्ये पाठवले जाते. बॅच केलेला सिफर्ड डेटा एका पूल ब्लॉकमध्ये एका `write_all` कॉलद्वारे लिहिला जातो, तर छोट्या बफरमधील उरलेला प्लेनटेक्स्ट पुढच्या वाचनासाठी तात्पुरता साठवला जातो; हे तात्पुरते विंडोही भरल्यास, rustls मध्ये आधीच डिक्रिप्ट केलेले रेकॉर्डही पुढच्या वाचनासाठी राखले जातात आणि त्यांच्यासाठी ट्रान्समिशनची वाट पाहिली जात नाही.
- स्वच्छ अर्ध-बंद: यूझर-स्टेट मार्गाचा `shutdown` आधी `close_notify` पाठवतो आणि मग मूल-स्तरातील लेखन दिशा बंद करतो; विरोधी टोकाचा बंद झाल्यानंतर वाचन 0 परत करते, कट झाल्यास `UnexpectedEof` अहवाल देते.
- कर्नेल अनलोडिंग: `ktls` फीचर अंतर्गत, ट्रान्समिशनमधील `AsKtlsFd` हे `ktls_supported()` आणि निःसंरक्षित डिस्क्रिप्टर सांगते; हँडशेक पूर्ण झाल्यानंतर आणि कोणताही उरलेला डेटा नसताना कीज ड्रायव्हरकडील `install_ktls` ला सोपवल्या जातात आणि ड्रायव्हर kTLS इंस्टॉल करतो. ट्रान्समिशन किंवा कर्नेल यास समर्थन देत नसेल, तर प्रक्रिया सहजपणे यूझर-स्पेसमध्येच राहते. हा crate थेट `hio_linux_sys` वर अवलंबून नाही.
- पारदर्शक पासथ्रू आणि शून्य कपलिंग: `TlsStream` हे `AsDriverSock` फॉरवर्ड करते आणि `hio_fs::send_file` थेट TLS स्ट्रीमवर लिहू शकते; हा crate इनएक्टिव बॅच लिसनिंग फीचरशी थेट कपल केलेला नाही. इनएक्टिव अवस्थेत कॉलर `into_parts` / `from_parts` वापरून अंतर्निहित `TcpStream` आणि `TlsState` परत मिळवू शकते आणि त्यांना `hio_tcp::idle::IdleTcpSet` कडे हँडल करू शकते.
- ALPN नेगोशिएशन: `alpn_protocol` हँडशेकमध्ये निवडलेला अॅप्लिकेशन प्रोटोकॉल परत देते; 16 बाइट्सच्या कॉम्पॅक्ट इनलाइन स्टोरेजमध्ये सामान्य प्रोटोकॉल आणि कमाल 14 बाइट्सचे कस्टम प्रोटोकॉल साठवले जातात. त्यापेक्षा लांब प्रोटोकॉल स्वयंचलितपणे स्लिम-बॉक्स स्टोरेजकडे जातात आणि कर्नेल अनलोडिंगनंतरही `TlsStream`, `TlsSplit` व `TlsState` पूर्णपणे जतन राहतात.
- त्रुटींची अखंडता: `TlsError::Io` थेट `hio_trait::IoError` वाहून नेतो. `io::Error` मध्ये मॅप करताना अंतर्निहित त्रुटींचे प्रकार आणि मूळ कोड हरपत नाहीत आणि या रूपांतरणासाठी कोणतीही अलोकेशन होत नाही.
- फुल-डुप्लेक्स विभाजन: `into_split_with` कॉलरने दिलेल्या क्लोजरनुसार कनेक्शन `TlsReadHalf` आणि `TlsWriteHalf` मध्ये विभागते; दोन्ही `TlsSplit<R, W>` ला डिरेफरन्स होतात, त्यामुळे ते एकच TLS स्टेट शेअर करतात. प्रत्येक दिशेसाठी एक सिंगल-कोर गेट असल्याने रीड आणि राइट एकाच वेळी पुढे जाऊ शकतात. `TlsSplit` हे `is_ktls_offloaded`, `user_tls_size` आणि `alpn_protocol` प्रदान करते.

## कर्नेल ऑफ्लोडनंतरची अर्थव्यत्ता

रिकॉर्ड सुरक्षा कर्नेलना दिल्यानंतर, यूझर-स्टेट आता कोणतेही TLS रिकॉर्ड वाचून न्याय करत नाही, यापासून तीन फरक निर्माण होतात:

- Linux kTLS पाथव 2 बाइट्सचा TLS `close_notify` अलर्ट ओळखून तो वापरतो. समोरच्या बाजूच्या सामान्य क्लोजमुळे येणारा `EIO` स्वच्छपणे EOF `Ok(0)` मध्ये रूपांतरित केला जातो; इतर वास्तविक `EIO` मात्र जतन राहतात. इतर अनहँडल्ड कंट्रोल रेकॉर्ड (जसे TLS 1.3 चा `NewSessionTicket`) अजूनही `EIO` वाटून उघड केले जातात. अनलोड केलेल्या सर्व्हरला समोरची बाजू सामान्य `recv`/`read` वापरून वाचत असेल, तर `send_tls13_tickets = 0` सेट करावे.
- कर्नेल सक्रियरित्या `close_notify` पाठवू शकत नाही, ऑफ्लोडनंतरचा `shutdown` फक्त TCP अर्ध-बंद करतो.
- KeyUpdate आणि सेशन टिकट कॅश यूझर-स्पेस स्टेट मशीनसोबतच मुक्त केले जातात. कर्नेल रेकॉर्ड डिक्रिप्ट करत असल्यामुळे `KeyUpdate` आणि `NewSessionTicket` यूझर-स्पेसमध्ये परत येत नाहीत; तसेच kTLS मध्ये नवीन कीज इंस्टॉल करण्यासाठी कोणताही इंटरफेस नसल्यामुळे अनलोड केलेले कनेक्शन `KeyUpdate` अनुसरत नाही आणि क्रिप्टोग्राफिक स्वीटस्पॅटची गोपनीयता-सीमाही ट्रॅक करत नाही. दीर्घकाळ चालणाऱ्या कनेक्शनना ही सीमा गाठण्यापूर्वी स्वतः पुन्हा कनेक्शन तयार करावे लागते किंवा ते यूझर-स्पेस TLS मध्येच ठेवावे लागते.

## फाइल रचना

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` आणि `KtlsState`. कार्यानुसार ते `connector.rs` (क्लायंट आणि सर्व्हर एंट्रीपॉइंट्स), `state.rs` (स्टेट मशीन आणि रेकॉर्ड विंडो), `record/` (रेकॉर्ड एन्क्रिप्शन-डिक्रिप्शन: `mod.rs` डिस्पॅच, `decrypt.rs` डिक्रिप्शन, `encrypt.rs` एन्क्रिप्शन), `drive.rs` (ट्रान्समिशन ड्रायव्हर), `rw.rs` (रीड-राइट ट्रान्समिशन), `handshake.rs` (हँडशेक, रिफ्रेश आणि क्लोज), `split.rs` (`TlsSplit` व रीड-राइट हाफ्स), `sni.rs` (इन्क्रीमेंटल ClientHello SNI स्निफिंग आणि स्लाइस पार्सर), `ktls.rs` (कर्नेल अनलोडिंग) आणि `idle.rs` (`TlsState` व डीकं/रीकं एंट्रीपॉइंट्स) मध्ये विभागलेले आहेत.
- `src/ktls.rs`: ट्रॅफिक कीजचे `KtlsKey` मध्ये शुद्ध Rust रूपांतरण. अनलोडिंग शोधणे आणि सॉकेट इंस्टॉल करणे हे `AsKtlsFd` ट्रान्समिशन कॉन्ट्रॅक्टचा भाग आहे; हा crate प्लॅटफॉर्म पॅकेजला नाव देत नाही.
- `src/error.rs`: `TlsError` आणि `io::Error` मधील मॅपिंग; `Io` व्हेरिएंट `hio_trait::IoError` मूळ स्वरूपात जतन करते.
- `examples/tls_echo.rs`: हँडशेक, इको आणि क्लोजचे संपूर्ण प्रदर्शन; `examples/sni_resolver.rs`: SNI रिझॉल्व्हर कॉलबॅकद्वारे कॉन्फिगरेशन प्रदान करून हँडशेक करण्याचे प्रदर्शन.

## वापर आणि इंटरफेस

क्लायंटसाठी `TlsConnector::connect` आणि सर्व्हरसाठी `TlsAcceptor::accept` वापरा. दोन्ही कोणत्याही `TlsIo` राबवणाऱ्या स्ट्रीमला स्वीकारतात आणि क्लोन करता येतात; निर्माणवेळी दिलेला `Rc<BufPool>` प्रत्येक स्ट्रीमसाठी विंडो प्रदान करतो आणि मुख्य बफरसोबत एकच 1 Hz रिसायकलिंग शेअर करतो.

सामान्य बिल्डमध्ये `TlsIo` हे `AsyncReadRentVec + AsyncWriteRentVec` च्या समतुल्य आहे; Linux वर `ktls` सक्रिय असताना `AsKtlsFd` चीही आवश्यकता असते. `TlsStream::get_ref` अंतर्निहित ट्रान्समिशनचा रेफरन्स उधार घेते.

SNI नुसार प्रमाणपत्र बदलत असताना `TlsAcceptor::accept_with_resolver` वापरा. पहिला ClientHello पूल केलेल्या ब्लॉकमध्ये वाचून, क्लायंटने दिलेल्या होस्टनावासाठी रिझॉल्यूशन कॉलबॅकची वाट पाहून, तोच ब्लॉक हँडशेकला दिला जातो; त्यामुळे सिफर्ड डेटा पुन्हा वाचला जात नाही. कॉलबॅक `None` परतवल्यास `TlsError::NoCertificate` ने कनेक्शन संपवले जाते.

खालील उदाहरण `examples/sni_resolver.rs` शी संबंधित आहे:

```rust
//! एखाद्या सिम्युलेटेड TLS कनेक्शनमधील SNI वरून सर्व्हर कॉन्फिगरेशन पार्स करणे.
//!
//! प्रमाणपत्र प्रक्रियेच्या अंतर्गत तयार केले जाते; रिझॉल्यूशन कॉलबॅकमध्ये क्लायंटने दिलेले होस्टनाव दिसते, सर्व्हर एक पेलोड वाचल्यानंतर
//! कनेक्शन बंद करतो. संपूर्ण प्रक्रिया नियतात्मक मेमरी बॅकएंडवर चालते.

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

/// स्व-स्वाक्षरित प्रमाणपत्रात समाविष्ट असलेले सर्व्हर नाव.
const SERVER_NAME: &str = "tenant.example.com";

/// क्लायंटने पाठवलेले बाइट्स.
const PAYLOAD: &[u8] = b"ping";

/// समान स्व-स्वाक्षरित प्रमाणपत्रासाठी क्लायंट आणि सर्व्हर कॉन्फिगरेशन तयार करणे.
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

`parse_client_hello_sni` हा एकच स्लाइस पार्सर उघड करतो, ज्याचा QUIC च्या `CRYPTO` स्ट्रीमने पुनर्वापर करता येतो: ClientHello चा हँडशेक बॉडी (एक बाइटचा प्रकार आणि तीन बाइटची लांबी वगळून) पास केल्यास पहिले DNS नाव वाचले जाते.

कॅशिंग धोरणाची जबाबदारी कॉलरची असते; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) या हुकवर आधारित एक-कोर प्रमाणपत्र कॅश प्रदान करते.

कर्नेल ऑफ्लोड सुरू करण्यासाठी, आधी किई एक्सट्रॅक्शन सुरू करा, मग Linux बिल्डमध्ये `ktls` वैशिष्ट्य सुरू करा:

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

## कर्नेल अनलोडिंग स्थिती

`TlsStream::ktls_state()` हे दर्शवते की हे कनेक्शन कोणत्या टप्प्यापर्यंत पोहोचले आहे; `is_ktls_offloaded()` हे `ktls_state() == KtlsState::Offloaded` च्या समतुल्य आहे:

- `Unsupported`: सध्या अजूनही यूझर-स्पेस TLS आहे—बिल्डमध्ये `ktls` नाही, ट्रान्सपोर्टला निखळ डिस्क्रिप्टर मिळत नाही, कर्नेलमध्ये `tls` मॉड्यूल नाही, किंवा यूझर-स्पेस स्टेट मशीनवर अजून रिकामे न केलेले रेकॉर्ड दाबलेले आहेत;
- `CipherUnsupported`: कराराने निश्चित झालेल्या सिफर सुइटसाठी कर्नेलचा रेकॉर्ड फॉर्मॅट नाही; कर्नेलला इतर सुइट्स अनलोड करता आले तरी हे कनेक्शन यूझर-स्पेसमध्येच राहते;
- `Offloaded`: कर्नेलने रेकॉर्ड संरक्षण स्वतःच्या ताब्यात घेतले आहे आणि यूझर-स्पेस स्टेट मशीन मुक्त झाली आहे;
- `Failed`: की एक्सचेंजने यूझर-स्पेस स्टेट मशीन ताब्यात घेतली असली तरी इंस्टॉलेशन अपयशी ठरले आहे; त्यानंतर हे कनेक्शन `ConnectionAborted` त्रुटी देते.

`hio_trait::Cap::ktls` हे "कंपाइल-टाइम आणि प्रोबिंग-टाइममध्ये उपलब्धता" दर्शवते, तर `KtlsState` हे "या स्ट्रीमने प्रत्यक्षात कोणता टप्पा गाठला आहे" ते दर्शवते; दोन्ही एकमेकांत वापरू नका. `USER_TLS_SIZE` ही यूझर-स्पेस कनेक्शन स्टेट मशीनची कमाल बाइट मर्यादा आहे; `user_tls_size` ही स्ट्रीमने सध्या वापरलेला आकार परतवते आणि अनलोडिंगनंतर तो 0 असतो.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` आणि `ktls_key_of_raw` ही rustls आवृत्ती, सिफर सुइट आणि ट्रॅफिक कीज कर्ना kTLS प्रतिनिधित्वात रूपांतरित करणारे रूपांतर उघड करतात; त्यांचा वापर केव्हा ड्राइव्हर-साइड इंस्टॉलेशन पॅरामीटर तयार करताना केला जातो.

rustls सेटिंगमध्ये `alpn_protocols` सेट केल्यान, हँडशेक पूर्ण होताच सौकळ निकाल तपासता येतो:

```rust
let proto = tls.alpn_protocol();
```

## वाचन-लेखन विभाजन

हँडशेक पूर्ण झाल्यावर `TlsStream` दोन भागांत विभागले जाऊ शकते, वाचन आणि लेखन प्रत्येक स्वतंत्रपणे पुढे नेतात:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` फक्त एक `FnOnce(S) -> (R, W)` स्वीकारते, त्यामुळे TLS पातळी विशिष्ट सोकेट प्रकारावर अवलंबून नसते, ट्रांसपोर्ट विभाजन करू शकणाऱ्या कोणत्याही क्लोजरने चालेल.

दोन भाग TLS स्थिती आणि दोन्ही दिशांचे सिंगल-कोर लॉक सामायिक करतात: छिफ़्टन वाचन फक्त वाचन लॉक वापरते, रिकॉर्ड पाठवणे फक्त लेखन लॉक वापरते, एका टोकाचे नेटवर्कची वाट पाहत असताना दुसरा टोका पाठवू शकतो. प्रत्येक भाग `is_ktls_offloaded`, `user_tls_size` आणि `alpn_protocol` प्रदान करते. विभाजनानंतरचे ALPN एका बायट कॅशेने उत्तर देते, `h2`, `http/1.1` सोबत इतर प्रोटोकॉल फक्त विभाजनापूर्वी `TlsStream` द्वारे नोंदवले जातात.

खालील संपूर्ण चालवता येणारे उदाहरण `examples/tls_echo.rs` ला संबंधित आहे:

```rust
//! TLS लिसनर आणि TLS क्लायंटद्वारे एक पेलोड इको करणे.
//!
//! प्रोग्राम नियतात्मक मेमरी बॅकएंडवर चालतो: प्रमाणपत्र प्रक्रियेच्या अंतर्गत तयार केले जाते, दोन्ही बाजूंचे हँडशेक एकाच कोरच्या एक्झिक्युटरद्वारे
//! पोल करून पुढे नेले जातात; त्यामुळे प्रिंट केलेली पेलोड लांबी प्रत्येक प्लॅटफॉर्मवर समान राहते.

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

/// स्व-स्वाक्षरित प्रमाणपत्रात समाविष्ट असलेले सर्व्हर नाव.
const SERVER_NAME: &str = "localhost";

/// क्लायंटने पाठवलेले आणि परत मिळण्याची अपेक्षा असलेले बाइट्सचे प्रमाण.
const PAYLOAD_LEN: usize = 64 * 1024;

/// समान स्व-स्वाक्षरित प्रमाणपत्रासाठी क्लायंट आणि सर्व्हर कॉन्फिगरेशन तयार करणे.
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
    // सर्व्हर एक कनेक्शन स्वीकारतो, एक पेलोड वाचतो आणि ते तसेच परत पाठवतो.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // क्लायंट आधी बंद होतो; त्यापूर्वी इको केलेला डेटा अजूनही वाचता येतो.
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

    // क्लायंटचा क्लोज नोटिस सर्व्हरचे वाचन समाप्त करतो; सर्व्हर ट्रान्सपोर्ट क्लोज होण्यापूर्वी
    // स्वतःचा क्लोज नोटिस पाठवतो.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## कार्यक्षमता मूल्यमापनेचा तपशील

${ ./bench/detail.md }
