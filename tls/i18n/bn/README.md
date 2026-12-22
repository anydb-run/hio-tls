# hio_tls

hio-র TLS স্তর। এটি সরাসরি [rustls](https://docs.rs/rustls)-এর বাফারবিহীন স্টেট মেশিন চালায় এবং যেকোনো `AsyncReadRentVec + AsyncWriteRentVec` স্ট্রিমের ওপর কাজ করে; ফলে প্রতিটি সংযোগের জন্য স্থায়ীভাবে 16 KB ইনপুট-আউটপুট বাফার রাখার প্রয়োজন হয় না।

চিফারটেক্সট একটি বাফার পুল ব্লকে পড়ে তারপরই in-place rustls-এর কাছে দেওয়া হয়; ডিক্রিপ্ট করা প্লেইনটেক্সট কলারের বাফারে সরাসরি লেখা হয়; ব্লক ব্যবহার শেষ হলে তা তৎক্ষণাৎ পুলে ফেরত দেওয়া হয়। আইডল কিপ-অ্যালাইভ কানেকশন কোনো বাফার ব্লক দখল করে না; ইউজার-স্পেস স্টেট মেশিন প্রায় ১.২ KB.

ডিফল্টভাবে এই ফিচারটি সক্ষম নয়। Linux-এ `ktls` সক্ষম করলে হ্যান্ডশেক সম্পন্ন হওয়ার সঙ্গে সঙ্গে ইনপুট-আউটপুট কী কর্নেলের কাছে হস্তান্তর করা হয়: রেকর্ড সুরক্ষা সকেটে স্থানান্তরিত হয়, ইউজার-স্পেস TLS মেমোরি 0-এ নেমে আসে, এবং `send_file`-এর মতো জিরো-কপি প্রেরণকারী সরাসরি এনক্রিপ্টেড সংযোগে কাজ করতে পারে। `ktls_compiled()` কম্পাইলেশনের সময় জানায় বর্তমান বিল্ডে এই সুবিধা রয়েছে কি না; এটি কর্নেল পরীক্ষা করে না।

## কর্মদক্ষতা মূল্যায়ন

${ ./bench.md }

## মূল বৈশিষ্ট্য

- বাফারবিহীন স্টেট মেশিন: কানেকশন শুধু rustls-এর স্টেট ও কী শিডিউল রাখে, কোনো গrowable রেকর্ড ডুইল-বাফার নেই.
- আইডলে শূন্য দখল: চিফারটেক্সট উইন্ডো (`rx_buf`) ও স্টেজড প্লেইনটেক্সট (`PlainBuf`) দুটি স্বাধীন অন-ডিমান্ড অ্যালাকেশন ব্লক; প্রত্যেকটি ড্রেন বা আইডল হলে তৎক্ষণাৎ `BufPool`-এ ফেরত দেওয়া হয়, `live_block_cnt` ০-এ ফিরে আসে; চিফারটেক্সট উইন্ডো ৪ KB থেকে শুরু করে অন-ডিমান্ড গড়ে.
- রেকর্ড-স্তরের স্ট্রিমিং পড়া-লেখা: প্রতিবার একবারে একটি রেকর্ড পড়ে প্রক্রিয়াকরণ করা হয়; বড় বাফারে লেখার সময় স্বয়ংক্রিয়ভাবে একাধিক রেকর্ডে বিভক্ত করে এবং একটি কলের মধ্যে সর্বাধিক 64 KB পর্যন্ত ব্যাচে পাঠানো হয়। ব্যাচ করা সিফারটেক্সটকে একটি পুল ব্লক হিসেবে একবার `write_all` দিয়ে লেখা হয়, আর ছোট বাফারে অবশিষ্ট প্লেইনটেক্সট পরবর্তী পড়ার জন্য সাময়িকভাবে সংরক্ষণ করা হয়; সাময়িক সংরক্ষণ উইন্ডোটিও পূর্ণ হলে rustls-এর মধ্যে ইতিমধ্যে ডিক্রিপ্ট করা রেকর্ডগুলোও পরবর্তী পড়ার জন্য অপেক্ষা করে থাকে, পরিবর্তে স্থানান্তরের অপেক্ষায় থাকে না।
- পরিষ্কার হাফ-ক্লোজ: ইউজার-স্পেস পাথের `shutdown` প্রথমে `close_notify` পাঠায় তারপর আন্ডারলাইিং রাইট ডিরেকশন বন্ধ করে; পেয়ার ক্লোজ করার পর রিড ০ রিটার্ন করে, ট্রাঙ্কেটেড হলে `UnexpectedEof` রিপোর্ট হয়.
- কর্নেল আনলোডিং: `ktls` ফিচারের অধীনে প্রেরণকারী `AsKtlsFd`-এর মাধ্যমে `ktls_supported()` এবং নগন্য ডেসক্রিপ্টর জানানো হয়; হ্যান্ডশেক সম্পন্ন হয়ে কোনো অবশিষ্ট ডেটা না থাকলে কীটি ড্রাইভারের `install_ktls`-এর কাছে হস্তান্তর করা হয় এবং ড্রাইভার kTLS ইনস্টল করে। প্রেরণ বা কর্নেল এটি সমর্থন না করলে সংযোগ নির্বিঘ্নে ইউজার-স্পেসে থাকে। এই ক্রেট `hio_linux_sys`-এর ওপর সরাসরি নির্ভরশীল নয়।
- ট্রান্সপারেন্ট পাস-থ্রু ও শূন্য কাপলিং: `TlsStream` `AsDriverSock` ফরোয়ার্ড করে, ফলে `hio_fs::send_file` সরাসরি TLS স্ট্রিমে লিখতে পারে; এই ক্রেট নিষ্ক্রিয় ব্যাচ লিসেনিং ফিচারের সঙ্গে সরাসরি কাপলড নয়। নিষ্ক্রিয় অবস্থায় কলার `into_parts` / `from_parts` দিয়ে অধঃস্তন `TcpStream` ও `TlsState` ফেরত নিয়ে `hio_tcp::idle::IdleTcpSet`-কে পরিচালনার দায়িত্ব দিতে পারে।
- ALPN নেগোশিয়েশন: `alpn_protocol` হ্যান্ডশেকে নির্বাচিত অ্যাপ্লিকেশন প্রোটোকল ফেরত দেয়; 16 বাইটের কম্প্যাক্ট স্টোরেজে সাধারণ প্রোটোকল এবং সর্বাধিক 14 বাইটের কাস্টম প্রোটোকল ইনলাইন রাখা হয়, আর অতিরিক্ত দীর্ঘ প্রোটোকল স্বয়ংক্রিয়ভাবে থিন-বক্স স্টোরেজে সরে যায়। কর্নেল আনলোডিংয়ের পরেও `TlsStream`, `TlsSplit` এবং `TlsState` পূর্ণাঙ্গভাবে সংরক্ষিত থাকে।
- ত্রুটির নির্ভুলতা: `TlsError::Io` সরাসরি `hio_trait::IoError` বহন করে; `io::Error`-এ ম্যাপ করার সময় অধঃস্তন ত্রুটির ধরন ও মূল কোড হারিয়ে যায় না, এবং রূপান্তরে কোনো অ্যালোকেশন হয় না।
- ফুল-ডুপ্লেক্স বিভাজন: `into_split_with` কলারের প্রদত্ত ক্লোজার অনুযায়ী সংযোগকে `TlsReadHalf` ও `TlsWriteHalf`-এ ভাগ করে; উভয়ই `TlsSplit<R, W>`-এর দিকে ডিরেফারেন্স করে এবং একই TLS স্টেট ভাগ করে নেয়। প্রতিটি দিকে একটি করে সিঙ্গেল-কোর গেট থাকায় পড়া ও লেখা একই সঙ্গে এগিয়ে যেতে পারে। `TlsSplit`-এ `is_ktls_offloaded`, `user_tls_size` এবং `alpn_protocol` রয়েছে।

## কার্নেল অফলোডের পরের সেম্যান্টিক্স

রেকর্ড প্রোটেকশন কার্নেলের কাছে দেওয়ার পর, ইউজার-স্পেস আর কোনো TLS রেকর্ড পার্স করে না, ফলে তিনটি পার্থক্য দেখা দেয়:

- Linux kTLS পাথ 2 বাইটের TLS `close_notify` অ্যালার্ম শনাক্ত করে এবং সেটি ব্যবহার করে; পারশ্বপক্ষের স্বাভাবিক ক্লোজ থেকে উদ্ভূত `EIO`-কে পরিষ্কারভাবে EOF-এর `Ok(0)`-এ রূপান্তর করে, অন্যান্য প্রকৃত `EIO` অবশিষ্ট রাখে। অন্যান্য অসম্পাদিত কন্ট্রোল রেকর্ড (যেমন TLS 1.3-এর `NewSessionTicket`) এখনও `EIO`-র মাধ্যমে প্রকাশিত হয়। আনলোডেড সার্ভারে পারশ্বপক্ষ যদি সাধারণ `recv`/`read` ব্যবহার করে পড়ে, তবে `send_tls13_tickets = 0` সেট করা উচিত।
- কার্নেল স্বয়ংক্রিয়ভাবে `close_notify` পাঠাতে পারে না, অফলোডের পর `shutdown` শুধু TCP হাফ-ক্লোজ করে.
- KeyUpdate ও সেশন টিকেট ক্যাশ ইউজার-স্পেস স্টেট মেশিনের সঙ্গে একসঙ্গে মুক্ত হয়। কর্নেল রেকর্ড ডিক্রিপ্ট করে বলে `KeyUpdate` ও `NewSessionTicket` ইউজার-স্পেসে ফিরে আসে না; আর kTLS-এ নতুন কী ইনস্টল করার কোনো ইন্টারফেসও নেই। তাই আনলোডেড সংযোগ `KeyUpdate` অনুসরণ করে না এবং ক্রিপ্টোগ্রাফিক সুইটের গোপনীয়তা-সীমাও ট্র্যাক করে না। দীর্ঘস্থায়ী সংযোগকে সীমায় পৌঁছানোর আগে নিজেই পুনর্নির্মাণ করতে হবে, অথবা ইউজার-স্পেস TLS-এ রাখতে হবে।

## ফাইল বিন্যাস

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` এবং `KtlsState`। দায়িত্ব অনুযায়ী এগুলোকে `connector.rs` (ক্লায়েন্ট ও সার্ভার এন্ট্রি), `state.rs` (স্টেট মেশিন ও রেকর্ড উইন্ডো), `record/` (রেকর্ড এনক্রিপশন-ডিক্রিপশন: `mod.rs` ডিসপ্যাচ, `decrypt.rs` ডিক্রিপশন, `encrypt.rs` এনক্রিপশন), `drive.rs` (প্রেরণ ড্রাইভার), `rw.rs` (পড়া-লেখা প্রেরণ), `handshake.rs` (হ্যান্ডশেক, রিফ্রেশ ও ক্লোজ), `split.rs` (`TlsSplit` ও পড়া-লেখার অর্ধাংশ), `sni.rs` (ইনক্রিমেন্টাল ClientHello SNI স্নিফিং ও স্লাইস পার্সার), `ktls.rs` (কর্নেল আনলোডিং) এবং `idle.rs` (`TlsState` ও আন-ইনস্টলেশন এন্ট্রি)-তে ভাগ করা হয়েছে।
- `src/ktls.rs`: ট্রাফিক কীকে `KtlsKey`-এ রূপান্তর করার শুধু Rust-ভিত্তিক কোড; আনলোডিং শনাক্তকরণ ও সকেট ইনস্টলেশন `AsKtlsFd` প্রেরণ চুক্তির অংশ, তাই এই ক্রেট কোনো প্ল্যাটফর্ম প্যাকেজের নামকরণ করে না।
- `src/error.rs`: `TlsError` এবং `io::Error`-এর মধ্যে ম্যাপিং; `Io` ভ্যারিয়েন্ট `hio_trait::IoError`-কে যথাস্থিতিতে সংরক্ষণ করে।
- `examples/tls_echo.rs`: হ্যান্ডশেক, ইকো ও ক্লোজের পূর্ণাঙ্গ প্রদর্শনী; `examples/sni_resolver.rs`: SNI পার্সিং কলব্যাকের মাধ্যমে কনফিগারেশন প্রদানকারী হ্যান্ডশেকের প্রদর্শনী।

## ব্যবহার ও ইন্টারফেস

ক্লায়েন্ট `TlsConnector::connect` এবং সার্ভার `TlsAcceptor::accept` ব্যবহার করে। উভয়ই যেকোনো `TlsIo` বাস্তবায়নকারী স্ট্রিম গ্রহণ করে এবং ক্লোন করা যায়; নির্মাণের সময় প্রদত্ত `Rc<BufPool>` প্রতিটি স্ট্রিমের উইন্ডো সরবরাহ করে এবং কোর বাফারের সঙ্গে একই 1 Hz রিসাইক্লিং শেয়ার করে।

সাধারণ বিল্ডে `TlsIo`-এর সমতুল্য `AsyncReadRentVec + AsyncWriteRentVec`; Linux-এ `ktls` সক্ষম থাকলে এটির জন্য `AsKtlsFd`-ও প্রয়োজন। `TlsStream::get_ref` অধঃস্তন প্রেরণকে বোরো করে।

SNI-এর সঙ্গে সনদ পরিবর্তিত হলে `TlsAcceptor::accept_with_resolver` ব্যবহার করুন। এটি প্রথম ClientHello-টি পুলড ব্লকে পড়ে, ক্লায়েন্ট প্রদত্ত হোস্টনাম ব্যবহার করে রেজোলিউশন কলব্যাকের অপেক্ষা করে, তারপর একই ব্লকটি হ্যান্ডশেককে দেয়; ফলে এনক্রিপ্টেড ডেটা পুনরায় পড়া হয় না। কলব্যাকে `None` ফেরত এলে `TlsError::NoCertificate` দিয়ে সংযোগ শেষ করা হয়।

নিম্নলিখিত উদাহরণটি `examples/sni_resolver.rs`-এর সঙ্গে সামঞ্জস্যপূর্ণ:

```rust
//! একটি সিমুলেটেড TLS সংযোগের SNI থেকে সার্ভার কনফিগারেশন পার্স করা।
//!
//! সনদটি প্রসেসের ভেতরেই তৈরি হয়; রেজোলিউশন কলব্যাক ক্লায়েন্ট প্রদত্ত হোস্টনাম দেখতে পায়, আর সার্ভার একবার পেলোড পড়ার পর
//! সংযোগ বন্ধ করে। পুরো প্রক্রিয়াটি ডিটারমিনিস্টিক মেমোরি ব্যাকএন্ডে চলে।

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

/// স্ব-স্বাক্ষরিত সনদে থাকা সার্ভারের নাম।
const SERVER_NAME: &str = "tenant.example.com";

/// ক্লায়েন্ট পাঠানো বাইট।
const PAYLOAD: &[u8] = b"ping";

/// একই স্ব-স্বাক্ষরিত সনদের জন্য ক্লায়েন্ট ও সার্ভার কনফিগারেশন তৈরি করা।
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

`parse_client_hello_sni` একই স্লাইস পার্সারটি প্রকাশ করে, যা QUIC-এর `CRYPTO` স্ট্রিম পুনঃব্যবহার করতে পারে: ClientHello-র হ্যান্ডশেক বডি (এক বাইটের টাইপ ও তিন বাইটের দৈর্ঘ্য বাদে) পাঠালে প্রথম DNS নামটি পড়া হয়।

ক্যাশিং কৌশলের দায়িত্ব কল করা পক্ষের; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) এই হুকের ওপর একক-কোর সনদ ক্যাশ সরবরাহ করে।

কার্নেল অফলোড চালু করতে, প্রথমে কী এক্সট্রাকশন চালু করুন, তারপর Linux বিল্ডে `ktls` ফিচার সক্রিয় করুন:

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

## কর্নেল আনলোডিং অবস্থা

`TlsStream::ktls_state()` দেখায় এই সংযোগটি কোন ধাপে পৌঁছেছে; `is_ktls_offloaded()` হলো `ktls_state() == KtlsState::Offloaded`-এর সমতুল্য:

- `Unsupported`: বর্তমানে এটি এখনও ইউজার-স্পেস TLS—বিল্ডে `ktls` নেই, ট্রান্সপোর্ট নিট ডেস্ক্রিপ্টর পায় না, কর্নেলে `tls` মডিউল নেই, অথবা ইউজার-স্পেস স্টেট মেশিনে এখনও আনফ্লাশ করা হয়নি এমন রেকর্ড রয়েছে;
- `CipherUnsupported`: আলোচনায় নির্ধারিত সাইফার সুটের কর্নেল রেকর্ড ফরম্যাট নেই; কর্নেল অন্য সাইফার সুট আনলোড করতে পারলেও এটি ইউজার-স্পেসেই থাকবে;
- `Offloaded`: কর্নেল রেকর্ড সুরক্ষা নিজের হাতে নিয়েছে, ইউজার-স্পেস স্টেট মেশিনটি ইতিমধ্যেই মুক্ত হয়েছে;
- `Failed`: কী হস্তান্তর ইউজার-স্পেস স্টেট মেশিনটি নিয়ে নিলেও ইনস্টলেশন ব্যর্থ হয়েছে; এরপর সংযোগটি `ConnectionAborted` ত্রুটি দেখাবে।

`hio_trait::Cap::ktls` বোঝায় “কম্পাইল সময় ও ডিটেকশন সময়ে কী উপলব্ধ”, আর `KtlsState` বোঝায় “এই স্ট্রিমটি বাস্তবে কোন ধাপে পৌঁছেছে”—দুটি একসঙ্গে ব্যবহার করবেন না। `USER_TLS_SIZE` হলো একটি ইউজার-স্পেস সংযোগ স্টেট মেশিনের বাইটের সর্বোচ্চ সীমা; `user_tls_size` স্ট্রিমটির বর্তমান ব্যবহৃত আকার ফেরত দেয়, আনলোডের পর এটি 0 হয়।

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ও `ktls_key_of_raw` rustls সংস্করণ, সাইফার সুট এবং ট্র্যাফিক কীকে kTLS-এর উপস্থাপনায় রূপান্তরের তথ্য প্রকাশ করে; এগুলো কেবল কনস্ট্রাকশনের ড্রাইভার-সাইড ইনস্টলেশন প্যারামিটার তৈরির সময় ব্যবহৃত হয়।

rustls কনফিগারেশনে `alpn_protocols` সেট করার পর, হ্যান্ডশে সম্পন্ন হলেই নেগোসিয়েশন ফলাফল জানতে পারা যায়:

```rust
let proto = tls.alpn_protocol();
```

## রিড-রাইট স্প্লিটিং

হ্যান্ডশে সম্পন্ন হলে `TlsStream` দুই অংশে ভাগ করা যায়, যাতে রিড ও রাইট স্বাধীনভাবে এগোতে পারে:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` শুধু একটি `FnOnce(S) -> (R, W)` গ্রহণ করে, তাই TLS লেভেল কোনো নির্দিষ্ট সকেট টাইপের উপর নির্ভরশীল নয়; যেকোনো ক্লোজার যা ট্রান্সপোর্ট স্প্লিট করতে পারে তা কাজ করবে.

দুই অংশ TLS স্টেট ও দুই ডিরেকশনের সিঙ্গেল-কোর গেট শেয়ার করে: চিফারটেক্সট পড়ে শুধু রিড গেট দখল করে, রেকর্ড পাঠিয়ে শুধু রাইট গেট দখল করে, এক প্রান্ত নেটওয়ার্কের জন্য অপেক্ষা করলে অন্য প্রান্ত পাঠাতে পারে। প্রতিটি অংশে `is_ktls_offloaded`, `user_tls_size` ও `alpn_protocol` রয়েছে। স্প্লিটের পর ALPN একটি বাইট ক্যাশে থেকে উত্তর দেয়; `h2`, `http/1.1`-এর বাইরের প্রোটোকল শুধু স্প্লিটের আগে `TlsStream` রিপোর্ট করে.

নিচের সম্পূর্ণ রানযোগ্য উদাহরণ `examples/tls_echo.rs`-এর সাথে মিলে যায়:

```rust
//! TLS লিসেনার ও TLS ক্লায়েন্টের মাধ্যমে একটি পেলোড ইকো করা।
//!
//! প্রোগ্রামটি ডিটারমিনিস্টিক মেমোরি ব্যাকএন্ডে চলে: সনদটি প্রসেসের ভেতরেই তৈরি হয়, আর দুই প্রান্তের হ্যান্ডশেক একক-কোর এক্সিকিউটর দিয়ে
//! পোলিং করে এগিয়ে নেওয়া হয়; তাই মুদ্রিত পেলোডের দৈর্ঘ্য যেকোনো প্ল্যাটফর্মেই একই থাকে।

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

/// স্ব-স্বাক্ষরিত সনদে থাকা সার্ভারের নাম।
const SERVER_NAME: &str = "localhost";

/// ক্লায়েন্ট পাঠানো এবং ইকো হয়ে ফেরত পেতে চাওয়া বাইটের সংখ্যা।
const PAYLOAD_LEN: usize = 64 * 1024;

/// একই স্ব-স্বাক্ষরিত সনদের জন্য ক্লায়েন্ট ও সার্ভার কনফিগারেশন তৈরি করা।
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
    // সার্ভার একটি সংযোগ গ্রহণ করে, একবার পেলোড পড়ে এবং সেটি হুবহু ফেরত পাঠায়।
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ক্লায়েন্ট আগে সংযোগ বন্ধ করে; তার আগে ইকো করা ডেটা এখনও পড়া যায়।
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

    // ক্লায়েন্টের ক্লোজ নোটিফিকেশন সার্ভারের পড়া শেষ করে; সার্ভার ট্রান্সপোর্ট ক্লোজের আগে
    // নিজের ক্লোজ নোটিফিকেশন পাঠায়।
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## কর্মদক্ষতা মূল্যায়নের বিস্তারিত

${ ./bench/detail.md }
