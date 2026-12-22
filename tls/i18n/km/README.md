# hio_tls

ខ្នាត TLS របស់ hio។ វាបញ្ចុះដំណើរការ state machine មិនមាន buffer របស់ [rustls](https://docs.rs/rustls) ដោយផ្ទាល់ ដំណើរការលើ stream ណាមួយ `AsyncReadRentVec + AsyncWriteRentVec` ហើយលែងរក្សា buffer ផ្ញើ/ទទួល 16 KB សម្រាប់រាល់ connection ទៀត។

អត្ថបទលាក់ស្បាស់ដែលអានចូលក្បឿងប្រអប់ទំនាបមួយនឹងត្រូវបានបញ្ជូនទៅឱ្យ rustls ដើម្បីដំណើរការនៅកន្លែងនោះ អត្ថបទជាសាមញ្ញដែលបានដោះលាក់ស្បាស់ត្រូវបានសរសេរផ្ទាល់ចូលប្រអប់ទំនាបរបស់អ្នកកំហ្វង; ប្រដាប់ក្នុងមូលប្រអប់ដែលប្រើអស់នឹងត្រូវត្រឡប់ទៅមូលភ្លាមៗ។ ច្រកភ្ជាប់រក្សាសុខភាពនៅស្ងៀមមិនប្រើប្រាស់ប្រដាប់ប្រអប់ទំនាបណាមួយទេ ម៉ាស៊ីនស្ថានភាពក្នុងដែនអ្នកប្រើប្រាស់ប្រហែល 1.2 KB។

លក្ខណៈសម្បត្តិ (feature) មិនត្រូវបានបើកដំណើរការតាមតម្រូវការ។ នៅលើ Linux បន្ទាប់ពីបើក `ktls` និង handshake រួចរាល់ គឺផ្តល់ key សម្រាប់ផ្ញើ/ទទួលទៅឱ្យ kernel៖ ការការពារ record ត្រូវបានផ្លាស់ទៅក្នុង socket memory របស់ TLS user-space ធ្វើឱ្យ memory TLS ថយចុះមក 0 ហើយ zero-copy sender ដូចជា `send_file` អាចប្រើប្រាស់ដោយផ្ទាល់លើ connection ដែលបាន encrypt រួច។ `ktls_compiled()` រាយការណ៍នៅពេល compile time ថា build បច្ចុប្បន្នមានសមត្ថភាពនេះឬអត់ ដោយមិន probe kernel។

## ការវាយតម្លៃសមត្ថភាព

${ ./bench.md }

## លក្ខណៈសម្គាល់ស្នូល

- ម៉ាស៊ីនស្ថានភាពមិនមានប្រអប់ទំនាប: ច្រកភ្ជាប់រក្សាទុកតែស្ថានភាព និងតារាងកូដពិន្ទុរបស់ rustls មិនមានប្រអប់ទំនាបទ្វេសម្រាប់កំណត់ដែលអាចពង្រីកបានទេ។
- ការប្រើប្រាស់សូន្យនៅពេលស្ងៀម: បង់្គត់ប្រអប់ទំនាបអត្ថបទលាក់ស្បាស់ (`rx_buf`) និងប្រអប់ទំនាបអត្ថបទជាសាមញ្ញបណ្តោះពេល (`PlainBuf`) ជាប្រដាប់អនុវត្តក្នុងមួយដែលទាមទារតាមតម្រូវការ ម្ខាងណាដែលរំលាយចេញ ឬនៅស្ងៀម នឹងត្រូវត្រឡប់ទៅ `BufPool` ភ្លាមៗ `live_block_cnt` ត្រឡប់ទៅ 0; បង់្គត់ប្រអប់ទំនាបអត្ថបទលាក់ស្បាស់ពង្រីកតាមតម្រូវការចាប់ពី 4 KB។
- ការអាននិងសរសេរជាហូរកម្រិតកំណត់ត្រា៖ ការអានម្តងមួយដំណាក់កាលនឹងដំណើរការកំណត់ត្រាតែមួយ។ ការសរសេរដោយប៊ូហ្វ័រធំនឹងបែងចែកដោយស្វ័យប្រវត្តិទៅជាកំណត់ត្រាច្រើន ហើយបញ្ជូនជាក្រុមក្នុងការហៅម្តងតែមួយ ដោយមិនលើសពី 64 KB។ អត្ថសម្ងាត់ដែលបានបញ្ជូនជាក្រុមនឹងត្រូវបានសរសេរជាប្លុកបូលតែមួយតាមរយៈ `write_all` ម្តង។ អត្ថសាធម៌ដែលនៅសល់ពីប៊ូហ្វ័រតូចនឹងត្រូវរក្សាទុកបណ្តោះអាសន្នសម្រាប់ការអានលើកក្រោយ។ នៅពេលដែលបង្អួចរក្សាទុកបណ្តោះអាសន្នក៏ពេញដែរ កំណត់ត្រាដែលត្រូវបានដោះសោររួចនៅក្នុង rustls ក៏នឹងត្រូវរក្សាទុកសម្រាប់ការអានលើកក្រោយដែរ ដោយមិនប្រែក្លាយទៅរង់ចាំការផ្ទេរវិញឡើយ។
- ការបិទពាក់កណ្តាលស្អាត: `shutdown` នៃផ្លូវដែនអ្នកប្រើប្រាស់ មុនសិនផ្ញើ `close_notify` រួចបិទទិសដៅសរសេរនៅក្រោម; បន្ទាប់ពីអ្នកឈរក្រោមបិទ ការអានត្រឡប់ទៅ 0 ការកាត់បន្ថយនឹងរាយការណ៍ `UnexpectedEof`។
- Kernel offload៖ ក្រោមលក្ខណៈសម្បត្តិ `ktls` ត្រង់ `AsKtlsFd` របស់ transport រាយការណ៍ `ktls_supported()` និង raw descriptor។ ពេល handshake រួចរាល់ហើយគ្មាន residual data គឺផ្តល់ key ទៅ `install_ktls` របស់ driver ដើម្បី install kTLS។ បើ transport ឬ kernel មិន support ក៏នៅតែបន្តក្នុង user-space ដោយរលូន។ Crate នេះមិនពឹងផ្អែកដោយផ្ទាល់លើ `hio_linux_sys` ទេ។
- Pass-through និង zero coupling៖ `TlsStream` បញ្ជូន `AsDriverSock` ហើយ `hio_fs::send_file` អាចសរសេរដោយផ្ទាល់លើ TLS stream។ Crate នេះមិន couple ដោយផ្ទាល់លើ idle batch listening feature ទេ អ្នកប្រើអាចប្រើ `into_parts` / `from_parts` យក `TcpStream` និង `TlsState` ដែលនៅពេល idle ទៅឱ្យ `hio_tcp::idle::IdleTcpSet` គ្រប់គ្រង។
- ALPN negotiation៖ `alpn_protocol` ត្រឡប់ application protocol ដែល handshake បានជ្រើសរើស។ ការផ្ទុក compact 16 byte inline សម្រាប់ protocol ទូទៅ និង custom protocol ដែលមិនលើស 14 byte ដោយស្វ័យប្រវត្តិ ពេល protocol វែងពេក auto-fallback ទៅ thin box storage ហើយ `TlsStream` `TlsSplit` និង `TlsState` នៅតែរក្សាទុកពេញលេញបន្ទាប់ពី kernel offload។
- Error fidelity៖ `TlsError::Io` ផ្ទុក `hio_trait::IoError` ដោយផ្ទាល់ ប្រភេទ error ក្រោម និង original code មិនបាត់បង់នៅពេល map ទៅ `io::Error` ហើយ conversion មិន allocate។
- Full-duplex split៖ `into_split_with` បែងចែក connection ជា `TlsReadHalf` និង `TlsWriteHalf` តាម closure ដែល caller បានផ្តល់។ ទាំងពីរ dereference ទៅ `TlsSplit<R, W>` ចែករំលែក TLS state ដូចគ្នា រាល់ direction មាន single-core lock 1 បន្តិច ដូច្នេះ read និង write អាចដំណើរការទៅមុខទាំងពេលគ្នា។ `TlsSplit` ផ្តល់ `is_ktls_offloaded` `user_tls_size` និង `alpn_protocol`។

## អត្ថន័យបន្ទាប់ពីផ្ទេរទៅ kernel

បន្ទាប់ពីផ្តល់ការការពារកំណត់ទៅ kernel ដែនអ្នកប្រើប្រាស់មិនបកស្រាយកំណត់ TLS នីមួយៗទៀតទេ ដែលបង្កើតឱ្យមានភាពខុសគ្នាចំនួនបី:

- Linux kTLS path ចាត់ទុក និង consume 2 byte TLS `close_notify` alert បម្រែបម្រួល `EIO` ដែល peer close ធម្មតាបង្ក ជា EOF `Ok(0)` ដោយរលោង ហើយរក្សា `EIO` ផ្សេងទៀតដែលជាពិត។ Control records ផ្សេងទៀតដែលមិនត្រូវបាន process (ដូច TLS 1.3 `NewSessionTicket`) នៅតែត្រូវបាន expose តាម `EIO`។ ប្រសិនបើ server ដែលបាន offload ត្រូវបានអានដោយ peer ដោយប្រើ `recv`/`read` ធម្មតា គួរកំណត់ `send_tls13_tickets = 0`។
- kernel មិនអាចផ្ញើ `close_notify` ដោយដើរតាមចិត្តទេ `shutdown` បន្ទាប់ពីផ្ទេរ គឺធ្វើតែការបិទពាក់កណ្តាល TCP។
- KeyUpdate និង session ticket cache ត្រូវបាន release តាម user-space state machine។ Kernel decrypt records `KeyUpdate` និង `NewSessionTicket` មិនត្រឡប់ទៅ user-space ទេ ហើយ kTLS ក៏គ្មាន interface ដើម្បី install key ថ្មីដែរ ដូច្នេះ connection ដែលបាន offload មិន follow `KeyUpdate` ទេ ហើយក៏មិន track កម្រិត confidentiality របស់ cipher suite ទៀត។ Connection រយៈពេលវែងត្រូវ rebuild ខ្លួនឯងមុនដល់កម្រិត ឬរក្សាក្នុង user-space TLS។

## រចនាសម្ព័ន្ធ files

- `src/stream/`៖ `TlsConnector` `TlsAcceptor` `TlsStream` `TlsReadHalf` `TlsWriteHalf` `TlsIo` `SecretExtract` និង `KtlsState`។ បែងចែកតាមទំនួលខ្លួនជា `connector.rs` (ចំណុចចូល client និង server) `state.rs` (state machine និង record window) `record/` (ការ encrypt/decrypt record៖ `mod.rs` dispatch `decrypt.rs` decrypt `encrypt.rs` encrypt) `drive.rs` (transport driver) `rw.rs` (read/write transport) `handshake.rs` (handshake refresh និង close) `split.rs` (`TlsSplit` និង read/write halves) `sni.rs` (incremental ClientHello SNI sniffing និង slice parser) `ktls.rs` (kernel offload) `idle.rs` (`TlsState` និង entry សម្រាប់ install/uninstall)។
- `src/ktls.rs`៖ pure Rust conversion ពី traffic key ទៅ `KtlsKey` offload detection និង socket installation ត្រូវបានកំណត់តាម `AsKtlsFd` transport contract ហើយ crate នេះមិន naming platform package ទេ។
- `src/error.rs`៖ `TlsError` និង mapping ទៅ `io::Error` variant `Io` រក្សា `hio_trait::IoError` ដូចមុន។
- `examples/tls_echo.rs`៖ បង្ហាញពេញលេញ handshake echo និង close។ `examples/sni_resolver.rs` បង្ហាញ handshake ដែល SNI resolution callback ផ្តល់ configuration។

## ការប្រើ និង interface

Client ប្រើ `TlsConnector::connect` server ប្រើ `TlsAcceptor::accept`។ ទាំងពីរ accept stream ណាមួយដែល implement `TlsIo` ទាំងពីរអាច clone បាន។ `Rc<BufPool>` ដែលបាន pass នៅពេល construction ផ្តល់ window សម្រាប់រាល់ stream ហើយចែករំលែក 1 Hz reclamation ដូចគ្នានឹង core buffer។

`TlsIo` ក្នុង build ធម្មតា equivalent ជា `AsyncReadRentVec + AsyncWriteRentVec` Linux ដែល enable `ktls` ត្រូវការ `AsKtlsFd` បន្ថែម។ `TlsStream::get_ref` borrow transport ក្រោម។

នៅពេលវិញ្ញាបនបត្រប្រែប្រួលតាម SNI ត្រូវប្រើ `TlsAcceptor::accept_with_resolver`។ វាអាន ClientHello ដំបូងចូលក្នុងប្លុកប្រមូលផ្តុំ រង់ចាំ callback ដោះស្រាយដោយប្រើឈ្មោះម៉ាស៊ីនដែល client ផ្តល់ឱ្យ រួចបញ្ជូនប្លុកដដែលនោះទៅដំណើរការ handshake ដូច្នេះមិនអាន ciphertext ម្តងទៀតទេ។ នៅពេល callback ផ្តល់ `None` វានឹងបិទតភ្ជាប់ដោយ `TlsError::NoCertificate`។

ឧទាហរណ៍ខាងក្រោមត្រូវនឹង `examples/sni_resolver.rs`៖

```rust
//! ដោះស្រាយការកំណត់រចនាសម្ព័ន្ធខាងម៉ាស៊ីនមេពី SNI តាមរយៈតភ្ជាប់ TLS ក្លែងធ្វើមួយ។
//!
//! វិញ្ញាបនបត្រត្រូវបានបង្កើតនៅក្នុងដំណើរការ ឯ callback ដោះស្រាយអាចមើលឃើញឈ្មោះម៉ាស៊ីនដែល client ផ្តល់ឱ្យ បន្ទាប់ពីម៉ាស៊ីនមេអានទិន្នន័យបន្ទុកមួយសំណុំ
//! វានឹងបិទតភ្ជាប់។ ដំណើរការទាំងមូលដំណើរការលើខាងក្រោយអង្គចងចាំដែលមានលក្ខណៈកំណត់ជាក់លាក់។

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

/// ឈ្មោះម៉ាស៊ីនមេដែលផ្ទុកក្នុងវិញ្ញាបនបត្រហត្ថាឡេខ្លួនឯង។
const SERVER_NAME: &str = "tenant.example.com";

/// អូក្តដែល client ផ្ញើ។
const PAYLOAD: &[u8] = b"ping";

/// កំណត់រចនាសម្ព័ន្ធខាង client និងម៉ាស៊ីនមេដែលបង្កើតពីវិញ្ញាបនបត្រហត្ថាឡេខ្លួនឯងដូចគ្នាមួយ។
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

`parse_client_hello_sni` បង្ហាញឧបករណ៍ដោះស្រាយ slice តែមួយ ដើម្បីឱ្យហ្វ្លូ `CRYPTO` របស់ QUIC អាចប្រើរួមបាន៖ វាទទួលរាងសម្ងាត់នៃ handshake របស់ ClientHello (មិនរួម byte ប្រភេទមួយនិង byte ប្រវែងបី) ហើយអានឈ្មោះ DNS ដំបូង។

យុទ្ធសាស្ត្រស្តុកទុកក្នុង cache ត្រូវបានទទួលខុសត្រូវដោយភាគីហៅប្រើ រីឯ [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ផ្តល់ cache វិញ្ញាបនបត្រសម្រាប់មួយ core លើខាងលើ hook នេះ។

ដើម្បីបើកការផ្ទេរទៅ kernel មុនសិនបើកការដកយកកូដពិន្ទុ រួចបើកលក្ខណៈពិសេស `ktls` ក្នុងការរំលង Linux:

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

## ស្ថានភាព offload ទៅខាងក្នុង

`TlsStream::ktls_state()` បង្ហាញថាតភ្ជាប់នេះបានដំណើរការដល់ដំណាក់កាលណា ហើយ `is_ktls_offloaded()` ស្មើនឹង `ktls_state() == KtlsState::Offloaded`៖

- `Unsupported`៖ បច្ចុប្បន្ននៅតែជា TLS ក្នុងស្ថានភាព user-space—ការកសាងមិនមាន `ktls` ការផ្ទេរមិនអាចទទួលបាន descriptor សុទ្ធ ខាងក្នុងមិនមាន module `tls` ឬ state machine ក្នុងស្ថានភាព user-space នៅតែកំពុងរក្សាទុក record ដែលមិនទាន់បានបញ្ចេញ;
- `CipherUnsupported`៖ cipher suite ដែលបានព្រមព្រៀងគ្នាមិនមានទម្រង់ record សម្រាប់ខាងក្នុងទេ ដូច្នេះទោះបីខាងក្នុងអាច offload cipher suite ផ្សេងទៀតក៏ដោយ វានៅតែស្ថិតក្នុងស្ថានភាព user-space;
- `Offloaded`៖ ខាងក្នុងបានទទួលបន្តការការពារ record ហើយ state machine ក្នុងស្ថានភាព user-space ត្រូវបានបញ្ចេញរួចហើយ;
- `Failed`៖ ការប្រគល់គន្លឹះបានយក state machine ក្នុងស្ថានភាព user-space ទៅហើយ ប៉ុន្តែការដំឡើងបានបរាជ័យ ហើយតាំងពីពេលនោះតភ្ជាប់នឹងរាយការណ៍កំហុសជា `ConnectionAborted`។

`hio_trait::Cap::ktls` ពិពណ៌នាថា "អាចប្រើបាននៅពេលកុំផ្លាយនិងពេល probe" រីឯ `KtlsState` ពិពណ៌នាថា "ហ្វ្លូនេះបានដំណើរការដល់ដំណាក់កាលណាជាក់ស្តែង" ដូច្នេះកុំយកពីរនេះមកប្រើច្រឡំគ្នា។ `USER_TLS_SIZE` គឺជាដែនកំណត់អតិបរមា byte សម្រាប់ state machine តភ្ជាប់ក្នុងស្ថានភាព user-space មួយ ហើយ `user_tls_size` ផ្តល់ទំហំដែលហ្វ្លូនេះកំពុងប្រើនាពេលបច្ចុប្បន្ន ដែលនឹងក្លាយជា 0 បន្ទាប់ពី offload រួច។

`ktls_version`、`ktls_cipher`、`ktls_key_of_secret` និង `ktls_key_of_raw` បង្ហាញការបំលែងពីកំណែ rustls cipher suite និង traffic key ទៅទម្រង់កំណត់របស់ kTLS; ពួកវាត្រូវបានប្រើតែនៅពេលបង្កើត parameter ដំឡើងនៅខាង driver ប៉ុណ្ណោះ។

បន្ទាប់ពីកំណត់ `alpn_protocols` នៅក្នុងការកំណត់ rustls នៅពេលជំនួបដៃបញ្ចប់ អាចស្វែងរកលទ្ធផលសម្រេចកិច្ចសន្យា:

```rust
let proto = tls.alpn_protocol();
```

## ការបំបែកអាន/សរសេរ

បន្ទាប់ពីជំនួបដៃបញ្ចប់ អាចបំបែក `TlsStream` ជាពីរពាក់កណ្តាល ឱ្យការអាន និងសរសេរដំណើរការដាច់ដោយឡែក:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ទទួលតែ `FnOnce(S) -> (R, W)` មួយ ដូច្នេះជាន់ TLS មិនពឹងផ្អែកលើប្រភេទ socket ជាក់លាក់ closure ណាមួយដែលអាចបំបែកការផ្ទេរបានគឺឆានាពេល។

ពាក់កណ្តាលទាំងពីររួមប្រើស្ថានភាព TLS និងបង់្គត់តម្រូវមួយកែរតម្រូវសម្រាប់ទិសដៅទាំងពីរ: ការអានអត្ថបទលាក់ស្បាស់ប្រើតែបង់្គត់អាន ការផ្ញើកំណត់ប្រើតែបង់្គត់សរសេរ នៅពេលម្ខាងអង្វរឈរក្រោម ម្ខាងទៀតនៅតែអាចផ្ញើបាន។ ពាក់កណ្តាលនីមួយៗផ្តល់ `is_ktls_offloaded`, `user_tls_size` និង `alpn_protocol`។ ALPN បន្ទាប់ពីបំបែកត្រូវបានឆ្លើយដោយ cache មួយ byte ប្រូតូកុលលមិនមែន `h2` ឬ `http/1.1` ត្រូវបានរាយការណ៍ដោយ `TlsStream` តែមុនពេលបំបែក។

ឧទាហរណ៍ដំណើរការពេញលេញខាងក្រោមត្រូវនឹង `examples/tls_echo.rs`:

```rust
//! ប្រើ TLS listener និង TLS client ដើម្បី echo ទិន្នន័យបន្ទុកមួយសំណុំត្រឡប់មកវិញ។
//!
//! កម្មវិធីដំណើរការលើខាងក្រោយអង្គចងចាំដែលមានលក្ខណៈកំណត់ជាក់លាក់៖ វិញ្ញាបនបត្រត្រូវបានបង្កើតនៅក្នុងដំណើរការ ហើយ handshake ទាំងពីរខ្សែត្រូវបានរុញទៅមុខដោយអ្នកប្រតិបត្តិករមួយ core
//! ដោយការ poll ដូច្នេះទំហំទិន្នន័យបន្ទុកដែលបានបោះពុម្ពនឹងដូចគ្នានៅលើគ្រប់ platform។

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

/// ឈ្មោះម៉ាស៊ីនមេដែលផ្ទុកក្នុងវិញ្ញាបនបត្រហត្ថាឡេខ្លួនឯង។
const SERVER_NAME: &str = "localhost";

/// ចំនួន byte ដែល client ផ្ញើ និងរំពឹងទុកឱ្យ echo ត្រឡប់មកវិញ។
const PAYLOAD_LEN: usize = 64 * 1024;

/// កំណត់រចនាសម្ព័ន្ធខាង client និងម៉ាស៊ីនមេដែលបង្កើតពីវិញ្ញាបនបត្រហត្ថាឡេខ្លួនឯងដូចគ្នាមួយ។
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
    // ម៉ាស៊ីនមេទទួលតភ្ជាប់មួយ អានទិន្នន័យបន្ទុកមួយសំណុំ ហើយ echo វាត្រឡប់មកដដែល។
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Client បិទមុន; មុនពេលនោះ ទិន្នន័យ echo នៅតែអាចអានបាន។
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

    // ការជូនដំណឹងបិទរបស់ client បញ្ចប់ការអានរបស់ម៉ាស៊ីនមេ ហើយម៉ាស៊ីនមេនឹង
    // ផ្ញើការជូនដំណឹងបិទរបស់ខ្លួនមុនពេលបិទការផ្ទេរ។
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## ព័ត៌មានលម្អិតអំពីការវាយតម្លៃប្រសិទ្ធភាព

${ ./bench/detail.md }
