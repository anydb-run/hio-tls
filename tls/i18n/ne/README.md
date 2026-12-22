# hio_tls

hio को TLS तह। यो [rustls](https://docs.rs/rustls) को नबफरिङ्ड स्टेटमेशिनलाई सिधै चलाउँछ, जुन कुनै पनि `AsyncReadRentVec + AsyncWriteRentVec` स्ट्रिममा सञ्चालित हुन्छ, र अब हरेक कनेक्सनको लागि 16 KB पठाई/पढाइ बफर स्थायी राख्दैन।

Ciphertext एउटा buffer-pool block मा पढिएपछि in-place rustls लाई दिइन्छ, decrypt भएको plaintext सिधै caller को buffer मा लेखिन्छ; block एकपटक सकिएपछि तुरुन्तै pool मा फिर्ता जान्छ। विश्राममा रहेका keep-alive connection ले कुनै पनि buffer block प्रयोग गर्दैनन्, user-mode state machine लगभग 1.2 KB हुन्छ।

यो feature सँगै on हुँदैन। Linux मा `ktls` on गरिँदा, handshake पूरा भएसँगै पठाई/पढाइ कीहरूलाई कर्नेलमा हस्तान्तरण गरिन्छ: रेकर्ड सुरक्षा socket भित्र सार्छ, user-state TLS memory 0 मा झर्छ, `send_file` जस्ता zero-copy sender ले सिधै encrypt गरिएको कनेक्सनमा काम गर्न सक्छ।`ktls_compiled()` ले compile-time मा report गर्छ कि current build मा यो capacity छ कि छैन, kernel probe गर्दैन।

## प्रदर्शन परीक्षण

${ ./bench.md }

## मूल विशेषताहरू

- बफररहित state machine: connection ले rustls को state र key schedule मात्र राख्छ, growth-योग्य record double-buffer छैन।
- विश्राममा शून्य प्रयोग: ciphertext window (`rx_buf`) र staged plaintext (`PlainBuf`) दुई स्वतन्त्र on-demand block हुन्, प्रत्येक drain वा विश्राममा गइएपछि तुरुन्तै `BufPool` मा फिर्ता हुन्छन्, `live_block_cnt` 0 मा फर्कन्छ; ciphertext window 4 KB बाट on-demand बढ्छ।
- रेकर्ड-स्तरीय स्ट्रिमिङ रिड-राइट: एकपटकमा एउटा रेकर्ड पढेर प्रशोधन गरिन्छ; ठूलो बफरमा लेख्दा स्वतः धेरै रेकर्डमा विभाजित गरी एकै कलमा अधिकतम 64 KB सम्म ब्याचमा पठाइन्छ। ब्याच गरिएको सिफर्ड डेटालाई एउटा पुल ब्लकका रूपमा एकपटक `write_all` मार्फत लेखिन्छ, र सानो बफरमा बाँकी रहेको प्लेनटेक्स्ट अर्को पढाइसम्म अस्थायी रूपमा भण्डारण गरिन्छ; अस्थायी भण्डारण विन्डो पनि भरिएमा rustls भित्र पहिले नै डिक्रिप्ट गरिएका रेकर्डहरू पनि अर्को पढाइसम्म कुरिन्छन्, सञ्चरणको प्रतीक्षा गर्न अर्को दिशामा जाँदैनन्।
- साफ half-close: user-mode path को `shutdown` ले पहिले `close_notify` पठाएर त्यसपछि bottom-layer write direction बन्द गर्छ; peer बन्द भएपछि read ले 0 return गर्छ, truncation भए `UnexpectedEof` report हुन्छ।
- Kernel offload: `ktls` feature मा transport को `AsKtlsFd` ले `ktls_supported()` र bare descriptor report गर्छ; handshake पूरा र residual data नभएको अवस्थामा key लाई driver को `install_ktls` मा handover गर्छ, driver ले kTLS install गर्छ। Transport वा kernel support नभए user-space मा seamless रहन्छ। यो crate ले `hio_linux_sys` मा direct dependency राख्दैन।
- Pass-through र zero coupling: `TlsStream` ले `AsDriverSock` forward गर्छ, `hio_fs::send_file` ले सिधै TLS स्ट्रिममा write गर्न सक्छ; यो crate ले idle batch listen feature मा direct coupling राख्दैन, caller ले idle अवस्थामा `into_parts` / `from_parts` बाट bottom-layer `TcpStream` र `TlsState` निकालेर `hio_tcp::idle::IdleTcpSet` मा handover गर्न सक्छ।
- ALPN negotiation: `alpn_protocol` ले handshake मा select गरिएको application protocol return गर्छ; 16 byte compact storage मा common protocol र 14 byte भन्दा नबढीका custom protocol inline राखिन्छ, अत्यधिक लामो protocol ले automatic गरी thin-box storage मा fall back गर्छ, `TlsStream`, `TlsSplit` र `TlsState` kernel offload पछि पनि सम्पूर्ण रूपमा रहन्छन्।
- Error fidelity: `TlsError::Io` ले सिधै `hio_trait::IoError` carry गर्छ, bottom-layer error kind र original code `io::Error` मा map गर्दा हराउँदैनन्, conversion मा allocation हुँदैन।
- Full-duplex split: `into_split_with` ले caller ले दिएको closure अनुसार connection लाई `TlsReadHalf` र `TlsWriteHalf` मा विभाजन गर्छ; दुवै `TlsSplit<R, W>` मा dereference हुन्छ, एउटै TLS state share गर्छ, प्रत्येक direction मा एउटा single-core lock, read र write एउटै बेला अगाडि बढ्न सक्छ।`TlsSplit` ले `is_ktls_offloaded`, `user_tls_size` र `alpn_protocol` प्रदान गर्छ।

## Kernel offload पछिका semantics

Record protection kernel मा दिइएपछि, user-mode ले कहिल्यै TLS record parse गर्दैन, जसबाट तीन भिन्नता उत्पन्न हुन्छन्:

- Linux kTLS path ले 2-byte TLS `close_notify` alert identify र consume गर्छ, peer को normal close ले उत्पन्न `EIO` लाई clean गरी EOF `Ok(0)` मा converge गरी बाँकी real `EIO` राख्छ; बाँकी unhandled control records (जस्तै TLS 1.3 `NewSessionTicket`) अझ `EIO` मा exposed हुन्छन्, offload पछिको server मा peer ले ordinary `recv`/`read` ले read गर्दा `send_tls13_tickets = 0` set गर्नुपर्छ।
- Kernel ले स्वतः `close_notify` पठाउन सक्दैन, offload पछिको `shutdown` ले TCP half-close मात्र गर्छ।
- KeyUpdate र session ticket cache user-space state machine सँगै release हुन्छ। Kernel ले record decrypt गर्छ, `KeyUpdate`, `NewSessionTicket` user-space मा फर्कँदैनन्, र kTLS मा नयाँ key install गर्ने interface छैन; त्यसैले offload पछिको connection ले `KeyUpdate` follow गर्दैन, न cipher suite को confidentiality cap track गर्छ; long-lived connection मा cap पुग्नुअघि आफैले rebuild गर्नुपर्छ, वा user-space TLS मा राख्नुपर्छ।

## फाइल लेआउट

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` र `KtlsState`। Duty अनुसार विभाजन: `connector.rs` (client र server entry point), `state.rs` (state machine र record window), `record/` (record encrypt/decrypt: `mod.rs` dispatch, `decrypt.rs` decrypt, `encrypt.rs` encrypt), `drive.rs` (transport drive), `rw.rs` (read/write transport), `handshake.rs` (handshake, refresh र close), `split.rs` (`TlsSplit` र read/write half), `sni.rs` (incremental ClientHello SNI sniff र slice parser), `ktls.rs` (kernel offload), `idle.rs` (`TlsState` र disassemble/assemble entry)।
- `src/ktls.rs`: traffic key बाट `KtlsKey` मा pure Rust conversion; offload probe र socket install `AsKtlsFd` transport contract मा पर्छ, यो crate ले platform package को नाम राख्दैन।
- `src/error.rs`: `TlsError` र `io::Error` मा map; `Io` variant ले `hio_trait::IoError` as-is राख्छ।
- `examples/tls_echo.rs`: handshake, echo र close को complete demo; `examples/sni_resolver.rs` ले SNI resolution callback बाट config supply गर्ने handshake demo गर्छ।

## प्रयोग र इन्टरफेस

Client ले `TlsConnector::connect` प्रयोग गर्छ, server ले `TlsAcceptor::accept`। दुवैले कुनै पनि `TlsIo` implement गर्ने stream receive गर्छन्, दुवै clone गर्न सकिन्छ; construct मा pass गरिएको `Rc<BufPool>` ले हरेक stream को window प्रदान गर्छ, core buffer सँगै एउटै 1 Hz reclaim share गर्छ।

`TlsIo` normal build मा `AsyncReadRentVec + AsyncWriteRentVec` सँग equivalent; Linux मा `ktls` enable भएमा `AsKtlsFd` पनि आवश्यक।`TlsStream::get_ref` ले bottom-layer transport borrow गर्छ।

SNI सँगै प्रमाणपत्र परिवर्तन हुँदा `TlsAcceptor::accept_with_resolver` प्रयोग गरिन्छ। यसले पहिलो ClientHello लाई पुल गरिएको ब्लकमा पढ्छ, क्लाइन्टले दिएको होस्टनाममा रिजोल्युसन कलब्याकका लागि पर्खेपछि त्यही ब्लक ह्यान्डसेकलाई सुम्पिन्छ, जसले गर्दा सिफरटेक्स्ट दोहोर्‍याएर पढिँदैन। कलब्याकले `None` फिर्ता गर्दा कनेक्सन `TlsError::NoCertificate` सँगै समाप्त हुन्छ।

तलको उदाहरण `examples/sni_resolver.rs` सँग मेल खान्छ:

```rust
//! एउटा अनुकरण गरिएको TLS कनेक्सनको SNI बाट सर्भर कन्फिगरेसन विश्लेषण गर्ने।
//!
//! प्रमाणपत्र प्रोसेसभित्रै उत्पन्न गरिन्छ, रिजोल्युसन कलब्याकले क्लाइन्टले दिएको होस्टनाम हेर्न सक्छ, र सर्भरले एउटा पेलोड पढेपछि
//! कनेक्सन बन्द गर्छ। सम्पूर्ण प्रक्रिया नियतात्मक मेमोरी ब्याकएन्डमा चल्छ।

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

/// स्व-हस्ताक्षरित प्रमाणपत्रमा राखिएको सर्भर नाम।
const SERVER_NAME: &str = "tenant.example.com";

/// क्लाइन्टले पठाएका बाइटहरू।
const PAYLOAD: &[u8] = b"ping";

/// एउटै स्व-हस्ताक्षरित प्रमाणपत्रका लागि क्लाइन्ट र सर्भर कन्फिगरेसन तयार गर्ने।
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

`parse_client_hello_sni` ले QUIC को `CRYPTO` स्ट्रीमले पुनःप्रयोग गर्न सकून् भनेर एउटै स्लाइस पार्सर उपलब्ध गराउँछ: ClientHello को ह्यान्डसेक बडी (एक बाइट टाइप र तीन बाइट लम्बाइ बाहेक) पास गर्दा पहिलो DNS नाम पढिन्छ।

क्यासिङ रणनीति कल गर्ने पक्षले सम्हाल्छ; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ले यस हुकका आधारमा एकल-कोर प्रमाणपत्र क्यास प्रदान गर्छ।

Kernel offload चालु गर्न, पहिले key extraction खोल्नुपर्छ, त्यसपछि Linux build मा `ktls` feature चालु गर्नुपर्छ:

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

## कर्नेल अनलोडिङ अवस्था

`TlsStream::ktls_state()` ले यो कनेक्सन कुन चरणसम्म पुग्यो भन्ने देखाउँछ; `is_ktls_offloaded()` भनेको `ktls_state() == KtlsState::Offloaded` सँग बराबर हो:

- `Unsupported`: अहिलेसम्म यूजर-स्पेस TLS नै चलिरहेको छ—बिल्डमा `ktls` छैन, ट्रान्सपोर्टले नग्न डिस्क्रिप्टर पाउन सकेको छैन, कर्नेलमा `tls` मोड्युल छैन, वा यूजर-स्पेस स्टेट मेसिनले अझै खाली नगरिएका रेकर्ड थिचिरहेको छ;
- `CipherUnsupported`: सहमत भएका सिफर सुटको कर्नेल रेकर्ड फर्म्याट छैन; कर्नेलले अन्य सुट अनलोड गर्न सक्नुभए पनि यो यूजर-स्पेसमै रहन्छ;
- `Offloaded`: कर्नेलले रेकर्ड सुरक्षा सम्हालिसकेको छ र यूजर-स्पेस स्टेट मेसिन खाली भइसकेको छ;
- `Failed`: कुञ्जी हस्तान्तरणले यूजर-स्पेस स्टेट मेसिन लिइसकेको थियो तर स्थापना असफल भयो; यसपछि कनेक्सनले `ConnectionAborted` त्रुटि दिन्छ।

`hio_trait::Cap::ktls` ले "कम्पाइल-टाइम र पत्ता लगाउने समयमा उपलब्धता" जनाउँछ, जबकि `KtlsState` ले "यो स्ट्रीम वास्तवमा कुन चरणसम्म पुग्यो" भन्ने जनाउँछ; यी दुवैलाई आपसमा मिसाउनु हुँदैन। `USER_TLS_SIZE` यूजर-स्पेस कनेक्सन स्टेट मेसिनको अधिकतम बाइट सीमा हो, र `user_tls_size` ले त्यो स्ट्रीमले अहिले कति बाइट खपत गरेको छ फिर्ता गर्छ; अनलोडपछि यो 0 हुन्छ।

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` र `ktls_key_of_raw` ले rustls संस्करण, सिफर सुट तथा ट्राफिक कुञ्जीलाई kTLS प्रतिनिधित्वमा रूपान्तरण गर्ने जानकारी उपलब्ध गराउँछन्; यी निर्माण-ड्राइभर पक्षका स्थापना प्यारामिटर तयार गर्दा मात्र प्रयोग गरिन्छन्।

rustls config मा `alpn_protocols` set गरेपछि, handshake सकिनासाथ negotiated result query गर्न सकिन्छ:

```rust
let proto = tls.alpn_protocol();
```

## Read/write split

Handshake पूरा भएपछि `TlsStream` लाई दुई आधा भागमा split गर्न सकिन्छ, read र write ले आफ्नै गतिमा अगाडि बढ्न सक्छन्:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ले एक मात्र `FnOnce(S) -> (R, W)` ग्रहण गर्छ, त्यसैले TLS layer ले कुनै specific socket type मा depend गर्दैन, transport split गर्न सक्ने कुनै पनि closure हुन्छ।

दुई आधा भागमा TLS state र दुई direction को spinlock साझा हुन्छ: ciphertext read ले read lock मात्र occupy गर्छ, record send ले write lock मात्र occupy गर्छ, एक side network मा wait गर्दा अर्को side ले send गर्न सक्छ। प्रत्येक आधा भागले `is_ktls_offloaded`, `user_tls_size`, र `alpn_protocol` supply गर्छ। Split पछिको ALPN एक byte cache ले answer गर्छ, `h2` र `http/1.1` बाका protocol split अघि मात्र `TlsStream` ले report गर्छ।

तलको पूर्ण चलाउन सकिने example `examples/tls_echo.rs` सँग मेल खान्छ:

```rust
//! TLS लिसनर र TLS क्लाइन्टमार्फत एउटा पेलोड इको गर्ने।
//!
//! प्रोग्राम नियतात्मक मेमोरी ब्याकएन्डमा चल्छ: प्रमाणपत्र प्रोसेसभित्रै उत्पन्न गरिन्छ, र दुवै छेउको ह्यान्डसेक एकल-कोर एक्जिक्युटरले
//! पोलिङ गरेर अघि बढाउँछ; त्यसैले मुद्रित पेलोड लम्बाइ सबै प्लेटफर्ममा समान हुन्छ।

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

/// स्व-हस्ताक्षरित प्रमाणपत्रमा राखिएको सर्भर नाम।
const SERVER_NAME: &str = "localhost";

/// क्लाइन्टले पठाएको र फिर्ता पाउने अपेक्षा गरेको बाइट सङ्ख्या।
const PAYLOAD_LEN: usize = 64 * 1024;

/// एउटै स्व-हस्ताक्षरित प्रमाणपत्रका लागि क्लाइन्ट र सर्भर कन्फिगरेसन तयार गर्ने।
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
    // सर्भरले एउटा कनेक्सन स्वीकार्छ, एउटा पेलोड पढ्छ र त्यसलाई जस्ताको तस्तै फिर्ता गर्छ।
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // क्लाइन्ट पहिले बन्द हुन्छ; त्यसअघि इको गरिएको डेटा अझै पढ्न सकिन्छ।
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

    // क्लाइन्टको बन्द सूचनाले सर्भरको पढाइ समाप्त गर्छ, र सर्भरले ट्रान्सपोर्ट बन्द हुनुअघि
    // आफ्नो बन्द सूचना पठाउँछ।
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## कार्यसम्पादन मूल्याङ्कन विवरण

${ ./bench/detail.md }
