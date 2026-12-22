# hio_tls

hio ৰ TLS স্তৰ। ই পোনপটীয়াকৈ [rustls](https://docs.rs/rustls) ৰ বাফাৰবিহীন স্টেট মেচিন চলায় আৰু যিকোনো `AsyncReadRentVec + AsyncWriteRentVec` স্ট্ৰীমৰ ওপৰত চলে; প্ৰতিটো সংযোগৰ বাবে স্থায়ীভাৱে 16 KB পঠিয়ান-পঢ়ান বাফাৰ ৰাখিব নালাগে।

Ciphertext-ক এক buffer pool block-ত read কৰি সেই block-তে ৰাখিলে rustls-লৈ processing কৰিবলৈ দিয়া হয়; decrypt কৰা plaintext-ক caller-ৰ buffer-ত direct-এ write কৰা হয়; block-একো use শেষ হ'লে তৎক্ষণাৎ pool-লৈ return কৰা হয়। Idle keepalive connection-সমূহে কোনো buffer block use নকৰে, user-space state machine প্ৰায় 1.2 KB।

ডিফল্টত এই বৈশিষ্ট্য সক্ৰিয় নহয়। Linux-ত `ktls` সক্ৰিয় কৰিলে হেণ্ডশেক সম্পূৰ্ণ হোৱাৰ লগে লগে পঠিয়ান-পঢ়ান কী কাৰ্নেললৈ দিয়া হয়: ৰেকৰ্ড সুৰক্ষা ছকেটলৈ স্থানান্তৰিত হয়, ইউজাৰ-স্পেচৰ TLS মেমৰি 0-লৈ নামে, আৰু `send_file`-ৰ দৰে জীৰো-কপি প্ৰেৰকসমূহে প্ৰত্যক্ষেই এনক্ৰিপ্ট কৰা সংযোগত কাম কৰিব পাৰে। `ktls_compiled()`-এ কম্পাইল সময়তে বৰ্তমান বিল্ডত এই সামৰ্থ্য আছে নে নাই সেয়া জনায়; ই কাৰ্নেল পৰীক্ষা নকৰে।

## কাৰ্যক্ষমতা মূল্যায়ন

${ ./bench.md }

## মূল বৈশিষ্ট্য

- Unbuffered state machine: connection-ত মাথোমাতো rustls ৰ state আৰু key table ৰাখা হয়, grow কৰিব পৰা record double buffer নাই।
- Idle-ত zero occupancy: ciphertext window (`rx_buf`) আৰু staged plaintext (`PlainBuf`) দুটা স্বতন্ত্ৰ on-demand block, প্ৰতিটো drain বা idle হ'লে তৎক্ষণাৎ `BufPool`-লৈ return কৰা হয়, `live_block_cnt` 0-ত ঘূৰি আহে; ciphertext window 4 KB-ৰ পৰা on-demand বাঢ়ে।
- ৰেকৰ্ড-স্তৰৰ ষ্ট্ৰীমিং পঢ়া-লিখা: প্ৰতিবাৰ পঢ়াত এটা ৰেকৰ্ডহে প্ৰক্ৰিয়াকৰণ কৰা হয়; ডাঙা বাফাৰত লিখোঁতে স্বয়ংক্ৰিয়ভাৱে কেইবাটাও ৰেকৰ্ডত বিভক্ত কৰি একেটা কলৰ ভিতৰতে সৰ্বাধিক 64 KB পৰ্যন্ত বেচত প্ৰেৰণ কৰা হয়। বেচ কৰা চিফাৰটেক্সটক এটা পুল ব্লক হিচাপে একেবাৰে `write_all`-ৰ জৰিয়তে লিখা হয়, আৰু সৰু বাফাৰত অৱশিষ্ট প্লেইনটেক্সট পৰৱৰ্তী পঢ়ালৈ সাময়িকভাৱে সঞ্চয় কৰা হয়; সাময়িক সঞ্চয়-উইণ্ডোটোও পূৰ্ণ হ’লে rustls-ৰ ভিতৰত ইতিমধ্যে ডিক্ৰিপ্ট কৰা ৰেকৰ্ডবোৰো পৰৱৰ্তী পঢ়ালৈ ৰাখি দিয়া হয়, সঞ্চালনৰ অপেক্ষাত নাথাকে।
- Clean half-close: user-space path-ৰ `shutdown`-এ প্ৰথমে `close_notify` পাঠাই পিছত underlying write direction বন্ধ কৰে; peer-এ close কৰিলে read-এ 0 return কৰে, truncation হ'লে `UnexpectedEof` report কৰে।
- কাৰ্নেল অফলোড: `ktls` বৈশিষ্ট্যৰ অধীনত প্ৰেৰণকাৰী `AsKtlsFd`-এ `ktls_supported()` আৰু নিৰ্বোধ ডিছক্ৰিপ্টৰ প্ৰতিবেদন কৰে; হেণ্ডশেক সম্পূৰ্ণ হৈ অৱশিষ্ট ডেটা নাথাকিলে কী ড্ৰাইভাৰৰ `install_ktls`-লৈ দিয়া হয়, যিয়ে kTLS ইনষ্টল কৰে। প্ৰেৰণ বা কাৰ্নেলে সমৰ্থন নকৰিলে সংযোগ নিৰ্বিঘ্নে ইউজাৰ-স্পেচতে থাকে। এই ক্ৰেটে প্ৰত্যক্ষভাৱে `hio_linux_sys`-ৰ ওপৰত নিৰ্ভৰ নকৰে।
- পাৰদৰ্শী প্ৰেৰণ আৰু শূন্য যুগ্মন: `TlsStream`-এ `AsDriverSock` ফৰৱাৰ্ড কৰে, আৰু `hio_fs::send_file`-এ পোনপটীয়াকৈ TLS স্ট্ৰীমত লিখিব পাৰে; এই ক্ৰেটে নিষ্ক্ৰিয় বেচ লিষেনিং বৈশিষ্ট্যৰ সৈতে প্ৰত্যক্ষভাৱে যুগ্মিত নহয়। কলাৰে নিষ্ক্ৰিয় অৱস্থাত `into_parts` / `from_parts` ৰ জৰিয়তে অন্তৰ্নিহিত `TcpStream` আৰু `TlsState` উভতি লৈ `hio_tcp::idle::IdleTcpSet`-ক তাৰ পৰিচালনাৰ দায়িত্ব দিব পাৰে।
- ALPN আলোচনা: `alpn_protocol`-এ হেণ্ডশেকত নিৰ্বাচিত এপ্লিকেচন প্ৰট’কল ঘূৰাই দিয়ে; 16 বাইটৰ কম্পেক্ট ইনলাইন ষ্ট’ৰেজত সাধাৰণ প্ৰট’কল আৰু 14 বাইটৰ অধিক নহোৱা কাষ্টম প্ৰট’কল ৰখা হয়, অতি দীঘল প্ৰট’কল স্বয়ংক্ৰিয়ভাৱে চিনি-বাকচ ষ্ট’ৰেজলৈ স্থানান্তৰিত হয়। কাৰ্নেল অফলোডৰ পিছতো `TlsStream`, `TlsSplit` আৰু `TlsState` সম্পূৰ্ণৰূপে সংৰক্ষিত থাকে।
- ত্ৰুটিৰ নিখুঁততা: `TlsError::Io`-এ প্ৰত্যক্ষভাৱে `hio_trait::IoError` বহন কৰে; অন্তৰ্নিহিত ত্ৰুটিৰ প্ৰকাৰ আৰু মূল ক’ড `io::Error`-লৈ মেপ কৰাৰ সময়ত হেৰাই নাযায়, আৰু ৰূপান্তৰত কোনো এল’কেচন নহয়।
- সম্পূৰ্ণ ডুপ্লেক্স বিভাজন: `into_split_with`-এ কলাৰে প্ৰদান কৰা ক্ল’জাৰ অনুসৰি সংযোগক `TlsReadHalf` আৰু `TlsWriteHalf`-ত ভাগ কৰে; দুয়োটাই `TlsSplit<R, W>`-লৈ ডিৰেফাৰেন্স কৰে আৰু একেটা TLS স্টেট ভাগ কৰে। প্ৰতিটো দিশৰ বাবে এটাকৈ ছিংগল-কোৰ গেট থাকে, সেয়ে পঢ়া আৰু লিখা একেলগে আগবাঢ়িব পাৰে। `TlsSplit`-এ `is_ktls_offloaded`, `user_tls_size` আৰু `alpn_protocol` প্ৰদান কৰে।

## Kernel offload-ৰ পিছৰ semantics

Record protection kernel-লৈ দিয়াৰ পিছত user-space-ত আর কোনো TLS record parse কৰা নহয়, ফলত তিনিটা পাৰ্থক্য হয়:

- Linux kTLS পাথে 2 বাইটৰ TLS `close_notify` এলাৰ্ট চিনাক্ত কৰি গ্ৰহণ কৰে; প্ৰতিপক্ষৰ স্বাভাৱিক বন্ধৰ ফলত উদ্ভৱ হোৱা `EIO`-ক বিশুদ্ধভাৱে EOF `Ok(0)`-লৈ ৰূপান্তৰ কৰে, আনহাতে বাকী প্ৰকৃত `EIO` সংৰক্ষণ কৰে। অন্যান্য অপ্ৰক্ৰিয়াকৃত নিয়ন্ত্ৰণ ৰেকৰ্ড (যেনে TLS 1.3-ৰ `NewSessionTicket`) এতিয়াও `EIO` ৰ জৰিয়তে প্ৰকাশ কৰা হয়; অফলোড কৰা ছাৰ্ভাৰে যদি প্ৰতিপক্ষই সাধাৰণ `recv`/`read` ব্যৱহাৰ কৰি পঢ়ে, তেন্তে `send_tls13_tickets = 0` সেট কৰা উচিত।
- Kernel-এ proactively `close_notify` পাঠাব নোৱাৰে, offload-ৰ পিছত `shutdown`-এ মাতোমাতো TCP half-close কৰে।
- KeyUpdate আৰু ছেশ্যন টিকেট কেছ ইউজাৰ-স্পেচৰ স্টেট মেচিনৰ সৈতে একেলগে মুক্ত কৰা হয়। কাৰ্নেলে ৰেকৰ্ড ডিক্ৰিপ্ট কৰে, সেয়ে `KeyUpdate` আৰু `NewSessionTicket` ইউজাৰ-স্পেচলৈ উভতি নাহে; আৰু kTLS-ত নতুন কী ইনষ্টল কৰাৰ কোনো ইণ্টাৰফেচো নাই। ফলত অফলোড কৰা সংযোগে `KeyUpdate` অনুসৰণ নকৰে আৰু ক্ৰিপ্ট’সুটৰ গোপনীয়তা-সীমাও ট্ৰেক নকৰে। দীৰ্ঘস্থায়ী সংযোগে সীমাত উপনীত হোৱাৰ আগতে নিজেই পুনৰ নিৰ্মাণ কৰিব লাগিব, নহ’লে ইউজাৰ-স্পেচৰ TLS-তে ৰাখিব লাগিব।

## ফাইল গঠন

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` আৰু `KtlsState`। কাৰ্য অনুসৰি ইয়াক `connector.rs` (ক্লায়েণ্ট আৰু ছাৰ্ভাৰ ইন্ট্ৰি পইণ্ট), `state.rs` (স্টেট মেচিন আৰু ৰেকৰ্ড ৱিণ্ড’), `record/` (ৰেকৰ্ড এনক্ৰিপচন-ডিক্ৰিপচন: `mod.rs`-এ ডিছপেচ, `decrypt.rs`-এ ডিক্ৰিপ্ট, `encrypt.rs`-এ এনক্ৰিপ্ট কৰে), `drive.rs` (প্ৰেৰণ ড্ৰাইভাৰ), `rw.rs` (পঢ়া-লিখা প্ৰেৰণ), `handshake.rs` (হেণ্ডশেক, ৰিফ্ৰেশ আৰু বন্ধ), `split.rs` (`TlsSplit` আৰু পঢ়া-লিখাৰ আধা অংশ), `sni.rs` (ইনক্ৰিমেণ্টেল ClientHello SNI স্নিফিং আৰু স্লাইচ পাৰছাৰ), `ktls.rs` (কাৰ্নেল অফলোড), আৰু `idle.rs` (`TlsState` আৰু সংযোজন-বিয়োগ ইন্ট্ৰি পইণ্ট) হিচাপে বিভক্ত কৰা হৈছে।
- `src/ktls.rs`: ট্ৰেফিক কীৰ পৰা `KtlsKey`-লৈ শুদ্ধ Rust ৰূপান্তৰ; অফলোড পৰীক্ষা আৰু ছকেট ইনষ্টলেচন `AsKtlsFd` প্ৰেৰণ চুক্তিৰ অন্তৰ্গত, আৰু এই ক্ৰেটে প্লেটফৰ্ম পেকেজৰ নাম নিদিয়ে।
- `src/error.rs`: `TlsError` আৰু `io::Error`-লৈ মেপিং; `Io` ভেৰিয়েণ্টে `hio_trait::IoError`-ক যেনে-তেনে সংৰক্ষণ কৰে।
- `examples/tls_echo.rs`: হেণ্ডশেক, ইক’ আৰু বন্ধৰ সম্পূৰ্ণ প্ৰদৰ্শন; `examples/sni_resolver.rs`: SNI পাৰছিং কলবেকৰে প্ৰদান কৰা কনফিগাৰেচনৰ সৈতে হেণ্ডশেকৰ প্ৰদৰ্শন।

## ব্যৱহাৰ আৰু ইণ্টাৰফেচ

ক্লায়েণ্টে `TlsConnector::connect` আৰু ছাৰ্ভাৰে `TlsAcceptor::accept` ব্যৱহাৰ কৰে। দুয়োটাই যিকোনো `TlsIo` বাস্তৱায়ন কৰা স্ট্ৰীম গ্ৰহণ কৰে আৰু ক্লোন কৰিব পাৰে; নিৰ্মাণ সময়ত প্ৰদান কৰা `Rc<BufPool>`-এ প্ৰতিটো স্ট্ৰীমৰ ৱিণ্ড’ প্ৰদান কৰে আৰু মূল বাফাৰৰ সৈতে একেটা 1 Hz পুনৰুদ্ধাৰ ব্যৱস্থা ভাগ কৰে।

সাধাৰণ বিল্ডত `TlsIo` ৰ অৰ্থ `AsyncReadRentVec + AsyncWriteRentVec`; Linux-ত `ktls` সক্ৰিয় থাকিলে `AsKtlsFd`-ও প্ৰয়োজন। `TlsStream::get_ref`-এ অন্তৰ্নিহিত প্ৰেৰণক ব’ৰ’ কৰে।

SNI অনুসৰি সনদ সলনি হ'লে `TlsAcceptor::accept_with_resolver` ব্যৱহাৰ কৰা হয়। ই প্ৰথমটো ClientHello পুলিং ব্লকত পঢ়ি লৈ, ক্লায়েণ্টে দিয়া হোষ্টনামেৰে ৰেজ'লভাৰ কলবেকৰ অপেক্ষা কৰে, তাৰ পিছত একেটো ব্লকটো হেণ্ডশেকলৈ দি, ফলত চিফাৰটেক্সট পুনৰ পঢ়া নহয়। কলবেকে `None` ঘূৰাই দিলে `TlsError::NoCertificate`-ৰে সংযোগ সমাপ্ত কৰা হয়।

তলৰ উদাহৰণটো `examples/sni_resolver.rs`-ৰ সৈতে মিলে:

```rust
//! এটা অনুকৃত TLS সংযোগৰ SNI-ৰ পৰা ছাৰ্ভাৰ কনফিগাৰেচন ৰেজ'লভ কৰা।
//!
//! সনদ প্ৰক্ৰিয়াৰ ভিতৰতে সৃষ্টি কৰা হয়, ৰেজ'লভাৰ কলবেকে ক্লায়েণ্টে দিয়া হোষ্টনাম দেখিব পাৰে, ছাৰ্ভাৰে এটা পেলোড পঢ়ি
//! সংযোগ বন্ধ কৰে। সমগ্ৰ প্ৰক্ৰিয়াটো নিৰ্ধাৰিত মেমৰি বেকএণ্ডত চলি থাকে।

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

/// স্ব-হস্তাক্ষৰিত সনদত থকা ছাৰ্ভাৰৰ নাম।
const SERVER_NAME: &str = "tenant.example.com";

/// ক্লায়েণ্টে পঠোৱা বাইট।
const PAYLOAD: &[u8] = b"ping";

/// একেটাই স্ব-হস্তাক্ষৰিত সনদৰ বাবে ক্লায়েণ্ট আৰু ছাৰ্ভাৰ কনফিগাৰেচন নিৰ্মাণ কৰা।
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

`parse_client_hello_sni`-এ একেটা ছ্লাইচৰ ৰেজ'লভাৰ উন্মুক্ত কৰে, QUIC-ৰ `CRYPTO` ষ্ট্ৰীমে পুনৰ ব্যৱহাৰ কৰিব পাৰে: ClientHello-ৰ হেণ্ডশেক বডি (এক বাইটৰ টাইপ আৰু তিনি বাইটৰ দৈৰ্ঘ্য বাদ দি) প্ৰেৰণ কৰিলে প্ৰথমটো DNS নাম পঢ়ি পোৱা যায়।

কেচিং নীতিৰ দায়িত্ব কলাৰ কৰ্তৃপক্ষৰ ওপৰত ন্যস্ত; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)-এ এই হুকৰ ওপৰত একক-কোৰ সনদ কেচ প্ৰদান কৰে।

Kernel offload enable কৰিবলৈ, প্ৰথমে key extraction খুলক, পিছত Linux build-ত `ktls` feature enable কৰক:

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

## কাৰ্নেল আফলাড অৱস্থা

`TlsStream::ktls_state()`-এ এই সংযোগটো কোন পৰ্যায়লৈ আগবাঢ়িছে সেয়া জানিব পৰা যায়; `is_ktls_offloaded()` হৈছে `ktls_state() == KtlsState::Offloaded`-ৰ সমতুল্য:

- `Unsupported`: বৰ্তমানো ইউজাৰ-মড TLS—নিৰ্মাণত `ktls` নাই, ট্ৰান্সফাৰে নগ্ন ডেস্ক্ৰিপ্টৰ পোৱা নাই, কাৰ্নেলত `tls` মডিউল নাই, অথবা ইউজাৰ-মড ষ্টেট মেচিনে এতিয়াও খালী নোহোৱা ৰেকৰ্ড ধৰি ৰাখিছে;
- `CipherUnsupported`: আলোচনা কৰি নিৰ্ধাৰিত চিফাৰ সুটৰ কাৰ্নেল ৰেকৰ্ড ফৰ্মেট নাই; কাৰ্নেলে আন চিফাৰ সুট আফলাড কৰিব পাৰিলেও ই ইউজাৰ-মডতেই থাকে;
- `Offloaded`: কাৰ্নেলে ৰেকৰ্ড সুৰক্ষাৰ দায়িত্ব লৈছে, ইউজাৰ-মড ষ্টেট মেচিন ইতিমধ্যে মুক্ত হৈছে;
- `Failed`: কী হস্তান্তৰে ইউজাৰ-মড ষ্টেট মেচিন লৈ লৈছিল, কিন্তু ইনষ্টলেশ্যন বিফল হৈছে; তাৰ পিছত সংযোগটো `ConnectionAborted` ত্ৰুটি হিচাপে প্ৰতিবেদিত হয়।

`hio_trait::Cap::ktls`-এ "কম্পাইল-টাইম আৰু ডিটেক্সন-টাইমত উপলব্ধ" বুলি কয়, `KtlsState`-এ "এই ষ্ট্ৰীমটো বাস্তৱত কোন পৰ্যায়লৈ আগবাঢ়িছে" বুলি কয়; দুয়োটা মিশ্ৰিতভাৱে ব্যৱহাৰ নকৰিব। `USER_TLS_SIZE` হৈছে এটা ইউজাৰ-মড সংযোগ ষ্টেট মেচিনৰ বাইটৰ সৰ্বোচ্চ সীমা; `user_tls_size`-এ ষ্ট্ৰীমটোৰ বৰ্তমান ব্যৱহাৰ ঘূৰাই দিয়ে, আফলাড হোৱাৰ পিছত ই 0 হয়।

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` আৰু `ktls_key_of_raw`-এ rustls সংস্কৰণ, চিফাৰ সুট আৰু ট্ৰেফিক কীৰ kTLS প্ৰতিৰূপলৈ হোৱা ৰূপান্তৰ উন্মুক্ত কৰে; এইবোৰ কেৱল ড্ৰাইভাৰ-পক্ষৰ ইনষ্টলেশ্যন পেৰামিটাৰ নিৰ্মাণৰ সময়ত ব্যৱহাৰ কৰা হয়।

rustls config-ত `alpn_protocols` set কৰাৰ পিছত, handshake শেষ হ'লে negotiation result query কৰিব পাৰে:

```rust
let proto = tls.alpn_protocol();
```

## Read/write split

Handshake শেষ হ'লে `TlsStream`-ক দুটা অংশত split কৰিব পাৰি, read আৰু write প্ৰতিটো self-এ আগবাঢ়ক:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with`-এ মাতোমাতো একটা `FnOnce(S) -> (R, W)` গ্ৰহণ কৰে, সেয়ে TLS layer-এ কোনো specific socket type-ৰ ওপৰত dependent নহয়, যিকোনো closure যিয়ে transport split কৰিব পাৰে সি ব্যৱহাৰ কৰিব পাৰি।

দুয়ো অংশে TLS state আৰু দুয়ো direction-ৰ single-core gate share কৰে: ciphertext read-ৰে read gate use কৰে, record send-ৰে write gate use কৰে, এক অংশে network অপেকা কৰি থাকিলে আনটো অংশে send কৰিব পাৰে। প্ৰতি অংশ-তেই `is_ktls_offloaded`, `user_tls_size` আৰু `alpn_protocol` উপলব্ধ। Split-ৰ পিছৰ ALPN-এ এক-কৰণ cache-ৰে উত্তৰ দিয়ে, `h2`, `http/1.1` ৰ বাহিৰা protocol-বোৰ split-ৰ আগতেই `TlsStream`-এ report কৰে।

তলৰ complete runnable example-টো `examples/tls_echo.rs`-ৰ সৈতে মিলে:

```rust
//! TLS লিচনাৰ আৰু TLS ক্লায়েণ্টৰ জৰিয়তে এটা পেলোড পুনৰ প্ৰতিফলিত কৰা।
//!
//! প্ৰগ্ৰামটো নিৰ্ধাৰিত মেমৰি বেকএণ্ডত চলে: সনদ প্ৰক্ৰিয়াৰ ভিতৰতে সৃষ্টি কৰা হয়, দুয়োপক্ষৰ হেণ্ডশেক একক-কোৰ এক্সিকিউটেৰে
//! প'লিং কৰি আগবঢ়ায়; ফলত মুদ্ৰিত পেলোডৰ দৈৰ্ঘ্য সকলো প্লেটফৰ্মত একে হয়।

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

/// স্ব-হস্তাক্ষৰিত সনদত থকা ছাৰ্ভাৰৰ নাম।
const SERVER_NAME: &str = "localhost";

/// ক্লায়েণ্টে পঠোৱা আৰু পুনৰ পোৱাৰ আশা কৰা বাইটৰ সংখ্যা।
const PAYLOAD_LEN: usize = 64 * 1024;

/// একেটাই স্ব-হস্তাক্ষৰিত সনদৰ বাবে ক্লায়েণ্ট আৰু ছাৰ্ভাৰ কনফিগাৰেচন নিৰ্মাণ কৰা।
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
    // ছাৰ্ভাৰে এটা সংযোগ গ্ৰহণ কৰে, এটা পেলোড পঢ়ি তাক একদৰে পুনৰ প্ৰতিফলিত কৰে।
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ক্লায়েণ্টে প্ৰথমে সংযোগ বন্ধ কৰে; তাৰ আগতে প্ৰতিফলিত ডেটা এতিয়াও পঢ়িব পাৰি।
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

    // ক্লায়েণ্টৰ বন্ধ-সূচনাই ছাৰ্ভাৰৰ পঢ়া সমাপ্ত কৰে, ছাৰ্ভাৰে ট্ৰান্সফাৰ বন্ধ হোৱাৰ আগতে
    // নিজৰ বন্ধ-সূচনা পঠিয়ায়।
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## কাৰ্যক্ষমতা মূল্যায়নৰ বিৱৰণী

${ ./bench/detail.md }
