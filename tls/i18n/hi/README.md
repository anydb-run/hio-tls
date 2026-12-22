# hio_tls

hio का TLS स्तर। यह [rustls](https://docs.rs/rustls) के बिना बफ़र वाले स्टेट मशीन को सीधे चलाता है और किसी भी `AsyncReadRentVec + AsyncWriteRentVec` स्ट्रीम पर चलता है, जिससे प्रत्येक कनेक्शन के लिए 16 KB के स्थायी इनपुट-आउटपुट बफ़र की आवश्यकता समाप्त हो जाती है।

सिफ्रेटेड डेटा को एक बफ़र पूल ब्लॉक में पढ़ने के बाद उसे जगह पर rustls को सौंपा जाता है; डीक्रिप्टेड प्लेनटेक्स्ट को कॉलर की बफ़र में सीधे लिखा जाता है; ब्लॉक जैसे ही खाली होता है तुरंत पूल में वापस कर दिया जाता है। आइडल क़ीप-अलिव कनेक्शन किसी भी बफ़र ब्लॉक का उपयोग नहीं करते, यूजर-स्पेस स्टेट मशीन लगभग 1.2 KB होती है।

यह फ़ीचर डिफ़ॉल्ट रूप से सक्षम नहीं होता है। Linux पर `ktls` सक्षम करने पर, हैंडशेक पूरा होते ही इनपुट-आउटपुट कुंजियाँ कर्नेल को सौंप दी जाती हैं: रिकॉर्ड प्रोटेक्शन सॉकेट में स्थानांतरित हो जाता है, यूज़र-स्पेस TLS मेमोरी 0 पर आ जाती है, और `send_file` जैसे ज़ीरो-कॉपी सेंडर सीधे एन्क्रिप्टेड कनेक्शन पर लागू हो सकते हैं। `ktls_compiled()` कंपाइल-टाइम पर बताता है कि वर्तमान बिल्ड में यह क्षमता उपलब्ध है या नहीं; यह कर्नेल का पता नहीं लगाता।

## प्रदर्शन मूल्यांकन

${ ./bench.md }

## मूल फीचर्स

- बिना-बफ़र स्टेट मशीन: कनेक्शन केवल rustls की स्थिति और कीज़ तालिका रखता है, बढ़ने योग्य रिकॉर्ड डूबल-बफ़र नहीं होता।
- आइडल ज़ीरो उपयोग: सिफ्रेटेड विंडो (`rx_buf`) और ट्रांसपॉज़ प्लेनटेक्स्ट (`PlainBuf`) दो स्वतंत्र ऑन-डिमांड ब्लॉक हैं, प्रत्येक खाली होने या आइडल होने पर तुरंत `BufPool` में वापस कर दिए जाते हैं, `live_block_cnt` 0 पर लौट जाता है; सिफ्रेटेड विंडो 4 KB से शुरू होकर ऑन-डिमांड बढ़ती है।
- रिकॉर्ड-स्तरीय स्ट्रीमिंग रीड/राइट: एकल रीड एक रिकॉर्ड संसाधित करता है, बड़े बफर का राइट स्वतः कई रिकॉर्डों में विभाजित होता है और एकल कॉल में अधिकतम 64 KB तक बैच में भेजा जाता है, बैच किया गया क्रिप्टोटेक्स्ट एकल पूल ब्लॉक के रूप में एक `write_all` कॉल के माध्यम से लिखा जाता है, छोटे बफर का शेष प्लेनटेक्स्ट अगली रीड के लिए टेंपोरेरी रूप से संग्रहित रखा जाता है; टेंपोरेरी विंडो भी भर जाने पर, rustls के भीतर पहले से डिकोड की गई रिकॉर्ड भी अगली रीड के लिए रोक दी जाती है, ट्रांसफर की प्रतीक्षा में नहीं रुकी जाती।
- साफ़ हॉफ़-क़्लोज़: यूजर-स्पेस पाथ की `shutdown` पहले `close_notify` भेजती है फिर बेसलाइन राइट दिशा बंद करती है; काउंटरपार्टी बंद होने पर रीड 0 लौटता है, ट्रंकेशन पर `UnexpectedEof` रिपोर्ट होती है।
- कर्नेल ऑफ़लोडिंग: `ktls` फ़ीचर के तहत ट्रांसमिशन का `AsKtlsFd` `ktls_supported()` और नग्न डिस्क्रिप्टर की रिपोर्ट करता है; हैंडशेक पूर्ण होने पर और कोई अवशिष्ट डेटा न होने पर कुंजियाँ ड्राइवर के `install_ktls` को सौंपी जाती हैं, जो kTLS इंस्टॉल करता है। यदि ट्रांसमिशन या कर्नेल समर्थन नहीं करता है, तो यह सहजता से यूज़र-स्पेस में बना रहता है। यह क्रेट `hio_linux_sys` पर सीधे निर्भर नहीं है।
- पारदर्शी पास-थ्रू और शून्य युग्मन: `TlsStream` `AsDriverSock` को फॉरवर्ड करता है, और `hio_fs::send_file` सीधे TLS स्ट्रीम पर लिख सकता है; यह क्रेट इनएक्टिव बैच लिसनिंग फ़ीचर से सीधे जुड़ा नहीं है — कॉलर इनएक्टिव अवधि में `into_parts` / `from_parts` के माध्यम से अंतर्निहित `TcpStream` और `TlsState` वापस प्राप्त करके उन्हें `hio_tcp::idle::IdleTcpSet` को सौंप सकता है।
- ALPN नेगोशिएशन: `alpn_protocol` हैंडशेक में चुने गए एप्लिकेशन प्रोटोकॉल को लौटाता है; 16-बाइट कॉम्पैक्ट स्टोरेज सामान्य प्रोटोकॉल और 14-बाइट तक के कस्टम प्रोटोकॉल को इनलाइन रखता है, जबकि उससे लंबे प्रोटोकॉल स्वचालित रूप से स्ट्रेट-पैक स्टोरेज पर चले जाते हैं। कर्नेल ऑफ़लोडिंग के बाद भी `TlsStream`, `TlsSplit` और `TlsState` पूर्ण रूप से सुरक्षित रहते हैं।
- त्रुटि-सत्यता: `TlsError::Io` सीधे `hio_trait::IoError` समाहित करता है; `io::Error` में मैप करते समय अंतर्निहित त्रुटि का प्रकार और मूल कोड नहीं खोते, और इस रूपांतरण में कोई मेमोरी आवंटन नहीं होता।
- फुल-डुप्लेक्स विभाजन: `into_split_with` कॉलर द्वारा दिए गए क्लोज़र के आधार पर कनेक्शन को `TlsReadHalf` और `TlsWriteHalf` में बाँटता है; दोनों `TlsSplit<R, W>` पर डीरेफ़रेंस होते हैं, एक ही TLS स्टेट साझा करते हैं, और प्रत्येक दिशा के लिए एक सिंगल-कोर गेट होती है, जिससे रीड और राइट एक साथ आगे बढ़ सकते हैं। `TlsSplit` में `is_ktls_offloaded`, `user_tls_size` और `alpn_protocol` उपलब्ध हैं।

## कर्नल ऑफ़लॉड के बाद की सेंमैनटिक्स

रिकॉर्ड प्रोटेक्शन कर्नल को सौंपने के बाद, यूजर-स्पेस कोई भी TLS रिकॉर्ड पार्स नहीं करता, जिनसे तीन अंतर उत्पन्न होते हैं:

- Linux kTLS पथ 2-बाइट TLS `close_notify` अलर्ट को पहचानता और उपभोग करता है; पीयर के सामान्य बंद होने से उत्पन्न `EIO` को साफ़ तौर पर EOF `Ok(0)` में परिवर्तित कर देता है, जबकि शेष वास्तविक `EIO` को सुरक्षित रखता है। अन्य असंसाधित कंट्रोल रिकॉर्ड (जैसे TLS 1.3 का `NewSessionTicket`) अभी भी `EIO` के माध्यम से सतह पर आते हैं; ऑफ़लोडेड सर्वर के मामले में, यदि पीयर सामान्य `recv`/`read` से पढ़ रहा है, तो `send_tls13_tickets = 0` सेट करना चाहिए।
- कर्नल स्वयं `close_notify` भेज नहीं सकता, ऑफ़लॉडेड `shutdown` केवल TCP हॉफ़-क़्लोज़ करता है।
- KeyUpdate और सेशन टिकट कैश यूज़र-स्पेस स्टेट मशीन के साथ-साथ मुक्त कर दिए जाते हैं। कर्नेल रिकॉर्ड डिक्रिप्ट करता है, इसलिए `KeyUpdate` और `NewSessionTicket` यूज़र-स्पेस में वापस नहीं आते; kTLS में नई कुंजी इंस्टॉल करने का कोई इंटरफ़ेस भी नहीं है। अतः ऑफ़लोडेड कनेक्शन `KeyUpdate` का पालन नहीं करते और न ही क्रिप्टो-सूट की गोपनीयता सीमा को ट्रैक करते हैं; दीर्घकालिक कनेक्शन को सीमा पहुँचने से पहले स्वयं पुनर्निर्मित करना होगा या यूज़र-स्पेस TLS में ही रहना होगा।

## फ़ाइल संरचना

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` और `KtlsState`। जिम्मेदारी के आधार पर इनका विभाजन `connector.rs` (क्लाइंट व सर्वर एंट्री-पॉइंट), `state.rs` (स्टेट मशीन व रिकॉर्ड विंडो), `record/` (रिकॉर्ड एन्क्रिप्शन/डिक्रिप्शन: `mod.rs` डिस्पैच, `decrypt.rs` डिक्रिप्शन, `encrypt.rs` एन्क्रिप्शन), `drive.rs` (ट्रांसमिशन ड्राइव), `rw.rs` (रीड-राइट ट्रांसमिशन), `handshake.rs` (हैंडशेक, रिफ़्रेश व क्लोज़), `split.rs` (`TlsSplit` व रीड/राइट आधा), `sni.rs` (इंक्रीमेंटल ClientHello SNI स्निफ़िंग व स्लाइस पार्सर), `ktls.rs` (कर्नेल ऑफ़लोडिंग), `idle.rs` (`TlsState` व डि-कंस्ट्रक्शन/कंस्ट्रक्शन एंट्री-पॉइंट) में किया गया है।
- `src/ktls.rs`: ट्रैफ़िक कुंजियों को `KtlsKey` में परिवर्तित करने के लिए शुद्ध Rust कोड; ऑफ़लोडिंग का पता लगाना और सॉकेट इंस्टॉलेशन `AsKtlsFd` ट्रांसमिशन अनुबंध का भाग हैं। यह क्रेट किसी प्लेटफ़ॉर्म पैकेज का नाम नहीं रखता।
- `src/error.rs`: `TlsError` और `io::Error` में मैपिंग; `Io` वेरिएंट `hio_trait::IoError` को यथावत संग्रहीत करता है।
- `examples/tls_echo.rs`: हैंडशेक, इको और क्लोज़ का पूर्ण प्रदर्शन; `examples/sni_resolver.rs`: SNI रिज़ॉल्यूशन कॉलबैक द्वारा प्रदान किए गए कॉन्फ़िगरेशन से हैंडशेक का प्रदर्शन।

## उपयोग और इंटरफ़ेस

क्लाइंट `TlsConnector::connect` का उपयोग करता है और सर्वर `TlsAcceptor::accept` का। दोनों किसी भी `TlsIo` लागू करने वाली स्ट्रीम को स्वीकार करते हैं और क्लोन किए जा सकते हैं; कंस्ट्रक्शन पर पास की गई `Rc<BufPool>` प्रत्येक स्ट्रीम के लिए विंडो प्रदान करती है और कोर बफ़र के साथ एक ही 1 Hz रीसाइक्लिंग साझा करती है।

`TlsIo` सामान्य बिल्ड में `AsyncReadRentVec + AsyncWriteRentVec` के बराबर है; Linux पर `ktls` सक्षम होने पर `AsKtlsFd` की भी आवश्यकता होती है। `TlsStream::get_ref` अंतर्निहित ट्रांसमिशन को बोरो करता है।

जब प्रमाणपत्र SNI के साथ बदलता है, तो `TlsAcceptor::accept_with_resolver` का उपयोग करें। यह प्रथम ClientHello को पूल किए गए ब्लॉक में पढ़ता है, क्लाइंट द्वारा दिए गए होस्टनेम से रिज़ॉल्वर कॉलबैक की प्रतीक्षा करता है, और फिर उसी ब्लॉक को हैंडशेक को सौंपता है, जिससे क्रांजित डेटा को दोबारा पढ़ने की आवश्यकता नहीं पड़ती। जब कॉलबैक `None` लौटाता है, तो कनेक्शन `TlsError::NoCertificate` के साथ समाप्त किया जाता है।

निम्नलिखित उदाहरण `examples/sni_resolver.rs` से मेल खाता है:

```rust
//! एक सिम्युलेटेड TLS कनेक्शन के SNI से सर्वर कॉन्फ़िगरेशन का पता लगाएँ।
//!
//! प्रमाणपत्र प्रक्रिया-आंतरिक रूप से उत्पन्न किया जाता है, रिज़ॉल्वर कॉलबैक को क्लाइंट द्वारा दिया गया होस्टनेम दिखाई देता है, और सर्वर एक पेलोड पढ़ने के बाद
//! कनेक्शन को बंद कर देता है। सम्पूर्ण प्रक्रिया एक नियतात्मक मेमोरी बैकएंड पर संचालित होती है।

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

/// स्व-हस्ताक्षरित प्रमाणपत्र में शामिल सर्वर नाम।
const SERVER_NAME: &str = "tenant.example.com";

/// क्लाइंट द्वारा भेजे गए बाइट्स।
const PAYLOAD: &[u8] = b"ping";

/// उसी स्व-हस्ताक्षरित प्रमाणपत्र के लिए क्लाइंट और सर्वर कॉन्फ़िगरेशन बनाएँ।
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

`parse_client_hello_sni` उसी स्लाइस पार्सर को उजागर करता है, जिसे QUIC की `CRYPTO` स्ट्रीम पुनः उपयोग कर सकती है: ClientHello का हैंडशेक बॉडी (एक-बाइट प्रकार और तीन-बाइट लंबाई को छोड़कर) पास करें, प्रथम DNS नाम पढ़ें।

कैशिंग रणनीति कॉलर की ज़िम्मेदारी है; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) इस हुक के ऊपर सिंगल-कोर प्रमाणपत्र कैश प्रदान करता है।

कर्नल ऑफ़लॉड चालू करने के लिए, पहले की एक्सट्रैक्शन खोलें, फिर Linux बिल्ड में `ktls` फीचर चालू करें:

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

## कर्नेल ऑफ़लोडिंग स्थिति

`TlsStream::ktls_state()` बताता है कि यह कनेक्शन किस चरण तक पहुँचा है, और `is_ktls_offloaded()` का अर्थ `ktls_state() == KtlsState::Offloaded` के बराबर है:

- `Unsupported`: वर्तमान में यह अभी भी यूज़र-स्पेस TLS है—बिल्ड में `ktls` नहीं है, ट्रांसफ़र को नग्न डिस्क्रिप्टर नहीं मिल सकता, कर्नेल में `tls` मॉड्यूल नहीं है, या यूज़र-स्पेस स्टेट मशीन के पास अभी भी अप्रोसेस्ड रिकॉर्ड हैं;
- `CipherUnsupported`: सहमति से चुना गया साइफ़र सूट कर्नेल रिकॉर्ड फ़ॉर्मेट का समर्थन नहीं करता; भले ही कर्नेल अन्य सूट को ऑफ़लोड कर सके, यह फिर भी यूज़र-स्पेस में ही रहता है;
- `Offloaded`: कर्नेल ने रिकॉर्ड सुरक्षा का कार्यभार संभाल लिया है, और यूज़र-स्पेस स्टेट मशीन को मुक्त कर दिया गया है;
- `Failed`: कुंजी हस्तांतरण ने यूज़र-स्पेस स्टेट मशीन ले ली है लेकिन इंस्टॉलेशन विफल रहा; इसके बाद कनेक्शन `ConnectionAborted` त्रुटि के रूप में रिपोर्ट होता है।

`hio_trait::Cap::ktls` “कंपाइल-टाइम और प्रोब-टाइम पर उपलब्ध” का वर्णन करता है, जबकि `KtlsState` “यह स्ट्रीम वास्तव में किस चरण तक पहुँची है” का वर्णन करता है; दोनों को एक-दूसरे की जगह न इस्तेमाल करें। `USER_TLS_SIZE` एक यूज़र-स्पेस कनेक्शन स्टेट मशीन की बाइट सीमा है, `user_tls_size` उस स्ट्रीम का वर्तमान उपयोग लौटाता है, और अनलोड होने के बाद यह 0 हो जाता है।

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` और `ktls_key_of_raw` rustls संस्करण, साइफ़र सुइट और ट्रैफ़िक कुंजियों को kTLS निरूपण में बदलने के रूपांतरण उजागर करते हैं; इनका उपयोग केवल ड्राइवर-साइड इंस्टॉलेशन पैरामीटर बनाते समय किया जाता है।

rustls कॉन्फ़िग में `alpn_protocols` सेट करने के बाद, हैंडशेक समाप्त होते ही नेगोशिएटेड रिजल्ट पूछा जा सकता है:

```rust
let proto = tls.alpn_protocol();
```

## रीड/राइट स्प्लिट

हैंडशेक पूरा होने के बाद `TlsStream` को दो आधे में बाँटा जा सकता है, ताकि रीड और राइट स्वतंत्र रूप से आगे बढ़ सकें:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` केवल एक `FnOnce(S) -> (R, W)` स्वीकार करता है, इसलिए TLS लेयर किसी विशेष सोकेट टाइप पर निर्भर नहीं है, कोई भी क्लोज़र जो ट्रांसपोर्ट को स्प्लिट कर सके काम करेगा।

दोनों आधे TLS स्थिति और दोनों दिशाओं के सिंगल-कोर गेट साझा करते हैं: सिफ्रेटेड डेटा पढ़ने में केवल रीड गेट लॉक होता है, रिकॉर्ड भेजने में केवल राइट गेट, एक सिरे नेटवर्क की प्रतीक्षा करता है तब दूसरा सिरा भेज सकता है। प्रत्येक आधा में `is_ktls_offloaded`, `user_tls_size` और `alpn_protocol` उपलब्ध हैं। स्प्लिट के बाद ALPN एक बाइट कैश से जवाब देता है, `h2`, `http/1.1` के अलावा अन्य प्रोटोकॉल केवल स्प्लिट से पहले `TlsStream` रिपोर्ट करता है।

निम्नलिखित पूरा चालू करने योग्य उदाहरण `examples/tls_echo.rs` से मेल खाता है:

```rust
//! TLS लिसनर और TLS क्लाइंट के ज़रिए एक पेलोड इको करता है।
//!
//! प्रोग्राम एक नियतात्मक मेमोरी बैकएंड पर चलता है: सर्टिफ़िकेट प्रोसेस के भीतर जनरेट किए जाते हैं, और दोनों सिरों के हैंडशेक एकल-कोर एक्ज़ीक्यूटर द्वारा
//! पोलिंग से आगे बढ़ाए जाते हैं, इसलिए प्रिंट की गई पेलोड लंबाई किसी भी प्लेटफ़ॉर्म पर समान रहती है।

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

/// सेल्फ़-साइन्ड सर्टिफ़िकेट में मौजूद सर्वर का नाम।
const SERVER_NAME: &str = "localhost";

/// क्लाइंट द्वारा भेजे जाने वाले और वापस मिलने की अपेक्षा वाले बाइट्स की संख्या।
const PAYLOAD_LEN: usize = 64 * 1024;

/// एक ही सेल्फ़-साइन्ड सर्टिफ़िकेट बनाने के लिए क्लाइंट और सर्वर कॉन्फ़िगरेशन।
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
    // सर्वर एक कनेक्शन स्वीकार करता है, एक पेलोड पढ़ता है और उसे यथावत वापस भेजता है।
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // क्लाइंट पहले बंद करता है; इससे पहले इको किया गया डेटा अब भी पढ़ा जा सकता है।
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

    // क्लाइंट की क्लोज़ सूचना सर्वर की रीडिंग समाप्त कर देती है, सर्वर ट्रांसमिशन बंद होने से पहले
    // अपनी क्लोज़ सूचना भेज देता है।
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## प्रदर्शन बेंचमार्किंग का विवरण

${ ./bench/detail.md }
