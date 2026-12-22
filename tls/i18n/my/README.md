# hio_tls

hio ၏ TLS အလွှာ။ ၎င်းသည် [rustls](https://docs.rs/rustls) ၏ buffer မဲ့ state machine ကို တိုက်ရိုက်မောင်းနှင်ပြီး မည်သည့် `AsyncReadRentVec + AsyncWriteRentVec` stream မဆို ပေါ်တွင် လည်ပတ်ကာ ချိတ်ဆက်မှုတစ်ခုစီအတွက် 16 KB read/write buffer ကို အမြဲတမ်းသိမ်းဆည်းရန် မလိုတော့ပါ။

Ciphertext ကို buffer pool block တစ်ခုတွင်း ဖတ်ပြီးနောက် နေရာဒေသအတိုင်း rustls တွင် process လုပ်သည်။ Decrypt လုပ်ပြီးသော plaintext ကို caller ၏ buffer သို့ တိုက်ရိုက် write လုပ်သည်။ Block သုံးပြီးရုံတစ်ဆည်း pool ထဲသို့ ချက်ချင်း return လုပ်သည်။ Idle keepalive connections သည် buffer block မည်သည့်ခုမျှ မသုံးပါ၊ user-space state machine သည် 1.2 KB ခန့် ဖြစ်သည်။

feature ကို မူလအားဖြင့် မဖွင့်ထားပါ။ Linux တွင် `ktls` ကို ဖွင့်လိုက်သည့်အခါ handshake ပြီးစီးသည်နှင့်တပြိုင်နက် read/write key များကို kernel ထံ လွှဲပြောင်းပေးသည်—record protection ကို socket အတွင်းသို့ ရွှေ့ပြောင်းပြီး user-space TLS memory သည် 0 သို့ လျော့ကျကာ `send_file` ကဲ့သို့သော zero-copy sender များက encrypted ချိတ်ဆက်မှုပေါ်တွင် တိုက်ရိုက်လုပ်ဆောင်နိုင်သည်။ `ktls_compiled()` သည် compile-time တွင် ယခု build တွင် ဤစွမ်းရည်ရှိ၊ မရှိကို ဖော်ပြပြီး kernel ကို မစစ်ဆေးမေးမြန်းပါ။

## စွမ်းဆောင်ရည် အကဲဖြတ်ခြင်း

${ ./bench.md }

## အဓိက ဂုဏ်သတ္တိများ

- Buffer မရှိသော state machine: connection သည် rustls ၏ state နှင့် key table ကိုသာ retain လုပ်ပြီး၊ grow နိုင်သော record dual-buffer မရှိတော့ပါ။
- Idle မျိုးအခါ zero ဝန်ထောက်: Ciphertext window (`rx_buf`) နှင့် temporary plaintext (`PlainBuf`) သည် သီးခြား on-demand allocation blocks နှစ်ခုဖြစ်ပြီး၊ အသားမပါသည့်အခါ သို့မဟုတ် idle ဖြစ်သည့်အခါ `BufPool` သို့ ချက်ချင်း return လုပ်ကာ `live_block_cnt` သည် 0 သို့ ပြန်သွားသည်။ Ciphertext window သည် 4 KB မှ စတင်၍ on-demand grow လုပ်သည်။
- မှတ်တမ်းအဆင့် စထရင်းဖြင့် ဖတ်ရေးခြင်း—တစ်ကြိမ်ဖတ်ရာတွင် မှတ်တမ်းတစ်ခုစီကို ကိုင်တွယ်ပြီး၊ ဘัฟဖာကြီးဖြင့် ရေးသားသည့်အခါ မှတ်တမ်းများအဖြစ် အလိုအလျောက်ခွဲပြီး တစ်ကြိမ်ခေါ်ဆိုမှုအတွင်း အများဆုံး 64 KB အထိ အစုလိုက်ပို့ဆောင်သည်။ အစုလိုက်ပို့ဆောင်ထားသော လျှို့ဝှက်စာသည် ပူးပေါင်းထားသည့် ဒေတာတုံးတစ်ခုအဖြစ် `write_all` တစ်ကြိမ်ဖြင့် ရေးသားထုတ်လွှတ်ပြီး၊ ဘัฟဖာငယ်တွင် ကျန်ရှိနေသော မဖော်ထုတ်သေးသည့် စာသားကို နောက်တစ်ကြိမ်ဖတ်ရာအထိ ယာယီသိမ်းဆည်းထားသည်။ ယာယီသိမ်းဆည်းရာ နေရာလည်း ပြည့်သွားပါက rustls အတွင်း ဖော်ထုတ်ပြီးဖြစ်သော မှတ်တမ်းများကိုပင် နောက်တစ်ကြိမ်ဖတ်ရာအထိ ထားရှိထားပြီး၊ ပို့ဆောင်မှုအတွက် မစောင့်ဆိုင်းတော့ပေ။
- Clean half-close: User-space path ၏ `shutdown` သည် `close_notify` ကိုပထမ ပို့ပြီးနောက် underlying write direction ကို close လုပ်သည်။ Peer close ပြီးသည့်အခါ read သည် 0 ကို return လုပ်ပြီး၊ truncated ဖြစ်ပါက `UnexpectedEof` error ကို report လုပ်သည်။
- kernel offloading—`ktls` feature အောက်တွင် transport ၏ `AsKtlsFd` က `ktls_supported()` နှင့် raw descriptor ကို ဖော်ပြသည်။ handshake ပြီးစီးပြီး ကျန်ရစ်သော data မရှိပါက key များကို driver ၏ `install_ktls` ထံ လွှဲပြောင်းပေးပြီး driver က kTLS ကို တပ်ဆင်သည်။ transport သို့မဟုတ် kernel က မထောက်ပံ့ပါက user-space တွင်ပင် အဆက်မပြတ် ဆက်လက်လည်ပတ်နိုင်သည်။ ဤ crate သည် `hio_linux_sys` ကို တိုက်ရိုက် မမှီခိုပါ။
- pass-through နှင့် coupling မရှိခြင်း—`TlsStream` သည် `AsDriverSock` ကို forwarding လုပ်ပေးသဖြင့် `hio_fs::send_file` ကို TLS stream ပေါ်တွင် တိုက်ရိုက်ရေးသားနိုင်သည်။ ဤ crate သည် idle batch listening feature နှင့် တိုက်ရိုက် coupling မရှိပြီး၊ caller သည် idle အချိန်တွင် `into_parts` / `from_parts` မှတစ်ဆင့် အောက်ခံ `TcpStream` နှင့် `TlsState` ကို ပြန်လည်ရယူကာ `hio_tcp::idle::IdleTcpSet` ထံ စီမံခန့်ခွဲစေနိုင်သည်။
- ALPN ညှိနှိုင်းမှု—`alpn_protocol` က handshake တွင် ရွေးချယ်ခဲ့သော application protocol ကို ပြန်ပေးသည်။ 16 byte compact storage တွင် ရိုးရှင်းသော protocol များနှင့် 14 byte မကျော်သော custom protocol များကို inline သိမ်းဆည်းထားပြီး အရှည်လွန်သော protocol များကို thin-box storage သို့ အလိုအလျောက် ပြန်လည်ပို့ဆောင်ကာ `TlsStream`၊ `TlsSplit` နှင့် `TlsState` တို့သည် kernel offloading ပြီးနောက်ပိုင်းတွင်ပင် ပြည့်စုံစွာ ထိန်းသိမ်းထားနိုင်သည်။
- error fidelity—`TlsError::Io` သည် `hio_trait::IoError` ကို တိုက်ရိုက် ကိုင်တွယ်ပေးသဖြင့် အောက်ခံ error အမျိုးအစားနှင့် မူလ code တို့သည် `io::Error` သို့ mapping လုပ်ရာတွင် မပျောက်ကွယ်ပါ။ conversion တွင် allocation မရှိပါ။
- full-duplex splitting—`into_split_with` သည် caller ပေးသော closure အရ ချိတ်ဆက်မှုကို `TlsReadHalf` နှင့် `TlsWriteHalf` အဖြစ် ခွဲခြမ်းသည်။ နှစ်ခုစလုံးက `TlsSplit<R, W>` သို့ dereference လုပ်ပြီး TLS state တစ်ခုတည်းကို မျှဝေကာ direction တစ်ခုစီတွင် single-core lock တစ်ခုစီရှိသဖြင့် read နှင့် write တို့ကို တစ်ပြိုင်နက် ဆောင်ရွက်နိုင်သည်။ `TlsSplit` သည် `is_ktls_offloaded`၊ `user_tls_size` နှင့် `alpn_protocol` တို့ကို ပံ့ပိုးပေးသည်။

## Kernel offload ဖြစ်ပြီးနောက် ၏ semantics

Record protection ကို kernel သို့ handoff ပြီးနောက်၊ user-space သည် TLS record မည်သည့်ခုမျှ parse မလုပ်တော့သဖြင့် အချက်(၃)ခု ခွဲခြားချက် ဖြစ်ပေါ်လာသည်။

- Linux kTLS path သည် byte 2 ရှိသော TLS `close_notify` alert ကို ခွဲခြားသိရှိပြီး consume လုပ်ကာ အဆုံးသတ်ချက်မှ ပုံမှန်ပိတ်ဆို့မှုကြောင့် ဖြစ်ပေါ်သော `EIO` ကို EOF `Ok(0)` အဖြစ် သန့်စင်စွာ ပြောင်းလဲပေးပြီး အခြား တကယ့် `EIO` များကို ထိန်းသိမ်းထားသည်။ အခြား မကိုင်တွယ်ထားသော control record များ (ဥပမာ TLS 1.3 `NewSessionTicket`) များကိုမူ `EIO` မှတစ်ဆင့် ဆက်လက်ဖော်ပြသည်။ offloading ပြီးနောက် server တွင် အဆုံးသတ်ချက်မှ ပုံမှန် `recv`/`read` ဖြင့် ဖတ်ယူပါက `send_tls13_tickets = 0` ဟု သတ်မှတ်သင့်သည်။
- Kernel သည် `close_notify` ကို proactively send မလုပ်နိုင်ပါ၊ offload ဖြစ်ပြီးနောက် `shutdown` သည် TCP half-close သာ လုပ်သည်။
- KeyUpdate နှင့် session ticket cache များကို user-space state machine နှင့်အတူ ပြန်လည်လွတ်ပေးသည်။ kernel က record များကို decrypt လုပ်သဖြင့် `KeyUpdate`၊ `NewSessionTicket` များသည် user-space သို့ ပြန်မရောက်ဘဲ kTLS တွင်လည်း new key တပ်ဆင်ရန် interface မရှိသောကြောင့် offloading ပြီးသော ချိတ်ဆက်မှုသည် `KeyUpdate` ကို လိုက်နာခြင်းမရှိသကဲ့သို့ cipher suite ၏ confidentiality upper limit ကိုလည်း tracking မပြုပါ။ long-lived ချိတ်ဆက်မှုများသည် limit သို့ မရောက်မီ ကိုယ်တိုင် ပြန်လည်တည်ဆောက်ရန် သို့မဟုတ် user-space TLS တွင်ပင် ဆက်လက်ထားရှိရန် လိုအပ်သည်။

## ဖိုင်ဖွဲ့စည်းပုံ

- `src/stream/`—`TlsConnector`၊ `TlsAcceptor`၊ `TlsStream`၊ `TlsReadHalf`၊ `TlsWriteHalf`၊ `TlsIo`၊ `SecretExtract` နှင့် `KtlsState` တို့ပါဝင်သည်။ တာဝန်အလိုက် `connector.rs` (client နှင့် server entry points)၊ `state.rs` (state machine နှင့် record window)၊ `record/` (record encryption/decryption—`mod.rs` dispatch၊ `decrypt.rs` decryption၊ `encrypt.rs` encryption)၊ `drive.rs` (transport driver)၊ `rw.rs` (read/write transport)၊ `handshake.rs` (handshake၊ refresh နှင့် close)၊ `split.rs` (`TlsSplit` နှင့် read/write halves)၊ `sni.rs` (incremental ClientHello SNI sniffing နှင့် slice parser)၊ `ktls.rs` (kernel offloading) နှင့် `idle.rs` (`TlsState` နှင့် assembly/disassembly entry points) အဖြစ် ခွဲထားသည်။
- `src/ktls.rs`—traffic key များကို `KtlsKey` အဖြစ် ပြောင်းလဲပေးသည့် pure Rust conversion။ offloading detection နှင့် socket installation တို့သည် `AsKtlsFd` transport contract အတွင်း ပါဝင်ပြီး ဤ crate သည် platform package များကို အမည်ပေးထားခြင်းမရှိပါ။
- `src/error.rs`—`TlsError` နှင့် `io::Error` သို့ mapping။ `Io` variant သည် `hio_trait::IoError` ကို မူလအတိုင်း ထိန်းသိမ်းထားသည်။
- `examples/tls_echo.rs`—handshake၊ echo ပြန်ပို့မှုနှင့် close တို့ကို ပြည့်စုံစွာ ဖော်ပြထားသည်။ `examples/sni_resolver.rs` သည် SNI resolution callback မှ configuration ပေးသော handshake ကို ဖော်ပြသည်။

## အသုံးပြုမှုနှင့် interface

client သည် `TlsConnector::connect` ကို အသုံးပြုပြီး server သည် `TlsAcceptor::accept` ကို အသုံးပြုသည်။ နှစ်ခုစလုံးသည် `TlsIo` ကို implement လုပ်ထားသော မည်သည့် stream မဆို လက်ခံနိုင်ပြီး clone လုပ်နိုင်သည်။ construct လုပ်ရာတွင် ပေးထားသော `Rc<BufPool>` သည် stream တစ်ခုစီအတွက် window ကို ပံ့ပိုးပေးပြီး core buffer နှင့် တစ်ခုတည်းသော 1 Hz reclamation ကို မျှဝေသည်။

ပုံမှန် build တွင် `TlsIo` သည် `AsyncReadRentVec + AsyncWriteRentVec` နှင့် တန်းတူဖြစ်သည်။ Linux တွင် `ktls` ကို ဖွင့်ထားပါက `AsKtlsFd` ကိုလည်း လိုအပ်သည်။ `TlsStream::get_ref` သည် အောက်ခံ transport ကို borrow လုပ်ပေးသည်။

SNI နှင့်အတူ လက်မှတ်ပြောင်းလဲသည့်အခါ `TlsAcceptor::accept_with_resolver` ကို အသုံးပြုပါ။ ၎င်းသည် ပထမဆုံး ClientHello ကို pooled block တစ်ခုအတွင်း ဖတ်ယူပြီး၊ ကလိုင်းန့်ပေးထားသော hostname ဖြင့် resolver callback ကို စောင့်ဆိုင်းကာ ထို block ကိုပင် handshake အတွက် ပေးပို့သဖြင့် ciphertext ကို ထပ်တလဲလဲ ဖတ်မည်မဟုတ်ပါ။ Callback မှ `None` ပြန်လာပါက `TlsError::NoCertificate` ဖြင့် ဆက်သွယ်မှုကို ပိတ်ပစ်သည်။

အောက်ပါဥပမာသည် `examples/sni_resolver.rs` နှင့် ကိုက်ညီသည်။

```rust
//! သက်ဆောင်း TLS ဆက်သွယ်မှုတစ်ခု၏ SNI မှ ဆာဗာ config ကို ဖတ်ရှုခြင်း။
//!
//! လက်မှတ်ကို process အတွင်းတွင် ဖန်တီးထားပြီး၊ resolver callback တွင် ကလိုင်းန့်ပေးထားသော hostname ကို မြင်တွေ့နိုင်သည်၊ ဆာဗာသည် payload တစ်စုံကို ဖတ်ပြီးနောက်
//! ဆက်သွယ်မှုကို ပိတ်ပစ်သည်။ လုပ်ငန်းစဉ်အားလုံးသည် deterministic in-memory backend ပေါ်တွင် လည်ပတ်သည်။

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

/// ကိုယ်တိုင်လက်မှတ်ရေးထိုးထားသော လက်မှတ်တွင် ပါဝင်သည့် ဆာဗာနာမည်။
const SERVER_NAME: &str = "tenant.example.com";

/// ကလိုင်းန့်မှ ပို့ဆောင်သော ဘိုက်များ။
const PAYLOAD: &[u8] = b"ping";

/// ကိုယ်တိုင်လက်မှတ်ရေးထိုးထားသော လက်မှတ်တစ်ခုတည်းအတွက် ကလိုင်းန့်နှင့် ဆာဗာ config များကို ဖန်တီးခြင်း။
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

`parse_client_hello_sni` သည် QUIC ၏ `CRYPTO` stream များက အသုံးပြုနိုင်ရန် တစ်ခုတည်းသော slice parser ကို ဖော်ထုတ်ပေးသည်။ ClientHello ၏ handshake body (ဘိုက်တစ်ခုသော type နှင့် ဘိုက်သုံးခုသော length ကို မပါဘဲ) ကို ဝင်ပို့ပြီး ပထမဆုံး DNS နာမည်ကို ဖတ်ရှုသည်။

Cache policy ကို caller က တာဝန်ယူရမည်။ [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) သည် ဤ hook အပေါ်တွင် single-core လက်မှတ် cache ကို ပံ့ပိုးပေးသည်။

Kernel offload ကို enable လုပ်ရန်၊ ပထမ key extraction ကိုဖွင့်ပြီး၊ Linux build တွင် `ktls` feature ကို enable လုပ်ရမည်။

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

## Kernel offload အခြေအနေ

`TlsStream::ktls_state()` သည် ဤဆက်သွယ်မှု ဘယ်အဆင့်အထိ ရောက်ရှိနေပြီကို ဖော်ပြပေးပြီး၊ `is_ktls_offloaded()` သည် `ktls_state() == KtlsState::Offloaded` နှင့် တူညီသည်။

- `Unsupported`: လက်ရှိတွင် user-space TLS ဖြစ်နေဆဲဖြစ်သည်—build တွင် `ktls` မပါဝင်ခြင်း၊ transport မှ raw descriptor မရရှိခြင်း၊ kernel တွင် `tls` module မရှိခြင်း သို့မဟုတ် user-space state machine တွင် မဖြုတ်ချရသေးသော record များ ကျန်ရှိနေခြင်းတို့ကြောင့် ဖြစ်သည်။
- `CipherUnsupported`: ချေဆုံးထားသော cipher suite တွင် kernel record format မရှိသဖြင့်၊ kernel က အခြား cipher suite များကို offload လုပ်နိုင်သော်လည်း user-space တွင်ပင် ဆက်လက်နေရသည်။
- `Offloaded`: kernel က record protection ကို လွှဲယူထားပြီး user-space state machine ကို ဖြစ်ချပြီးဖြစ်သည်။
- `Failed`: key handoff က user-space state machine ကို ယူဆောင်သွားပြီးနောက် installation မအောင်မြင်ခြင်းဖြစ်ပြီး၊ ဤဆက်သွယ်မှုသည် `ConnectionAborted` error ဖြင့် အဆုံးသတ်သည်။

`hio_trait::Cap::ktls` သည် "compile time နှင့် probe time တွင် အသုံးပြုနိုင်မှု" ကို ဖော်ပြပြီး၊ `KtlsState` သည် "ဤ stream သည် လက်တွေ့တွင် ဘယ်အဆင့်အထိ ရောက်ရှိနေပြီ" ကို ဖော်ပြသည်။ နှစ်ခုကို ရောထွေး၍ မသုံးပါ။ `USER_TLS_SIZE` သည် user-space connection state machine တစ်ခု၏ ဘိုက်အများဆုံးအရွယ်အစားဖြစ်ပြီး၊ `user_tls_size` သည် ဤ stream လက်ရှိသုံးစွဲထားသော အရွယ်အစားကို ပြန်ပေးသည်။ Offload ပြီးနောက်တွင် 0 ဖြစ်သည်။

`ktls_version`၊ `ktls_cipher`၊ `ktls_key_of_secret` နှင့် `ktls_key_of_raw` တို့သည် rustls version၊ cipher suite နှင့် traffic key များကို kTLS representation သို့ ပြောင်းလဲမှုကို ဖော်ထုတ်ပေးသည်။ ၎င်းတို့ကို driver-side installation parameter များ ဖန်တီးရာတွင်သာ အသုံးပြုသည်။

rustls configuration တွင် `alpn_protocols` ကို set ပြီးနောက်၊ handshake ပြီးစီးသည့်အခါ negotiation result ကို query လုပ်နိုင်သည်။

```rust
let proto = tls.alpn_protocol();
```

## Read/write split

Handshake ပြီးစီးပြီးနောက် `TlsStream` ကို နှစ်ဘက်ခွဲထုတ်၍ read နှင့် write သီးခြားစီ progress လုပ်စေနိုင်သည်။

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` သည် `FnOnce(S) -> (R, W)` တစ်ခုတည်းကိုသာ accept လုပ်သဖြင့် TLS layer သည် specific socket type မှ မdepend ဖြစ်ပါ၊ transfer ကို split လုပ်နိုင်သော မည်သည့် closure မဆိုသုံးနိုင်သည်။

နှစ်ဘက်လုံးသည် TLS state နှင့် လမ်းကြောင်းတစ်ခုချင်းစီအတွက် lock တစ်ခုတစ်ခုကို share လုပ်သည်။ Ciphertext ကိုဖတ်ရာတွင် read lock သာသုံးပြီး၊ record ပို့ရာတွင် write lock သာသုံးသည်။ တစ်ဘက်က network ကို wait ဆဲဖြစ်ချိန်တွင် ဘက်ဆုံးပင် send လုပ်နိုင်သည်။ ဘက်တစ်ခုတစ်ခုစီသည် `is_ktls_offloaded`, `user_tls_size` နှင့် `alpn_protocol` ကို provide လုပ်သည်။ Split ပြီးနောက် ALPN သည် one-byte cache ဖြင့် အဖြေပေးပြီး၊ `h2`, `http/1.1` အပြင် protocol များသည် split မဖြစ်ခင် `TlsStream` မှသာ report လုပ်သည်။

အောက်ပါ complete runnable example သည် `examples/tls_echo.rs` နှင့် တူညီသည်။

```rust
//! TLS listener နှင့် TLS client များဖြင့် payload တစ်စုံကို echo ပြန်လည်ပို့ဆောင်ခြင်း။
//!
//! ပရိုဂရမ်သည် deterministic in-memory backend ပေါ်တွင် လည်ပတ်သည်—လက်မှတ်များကို process အတွင်းတွင် ဖန်တီးထားပြီး၊ နှစ်ဖက်စလုံး၏ handshake ကို single-core executor တစ်ခုက
//! poll လုပ်ကာ ရှေ့ဆက်တိုးတက်စေသဖြင့်၊ ပုံနှိပ်ထုတ်ပြသသော payload အရွယ်အစားသည် platform မည်သည့်ပေါ်တွင်မဆို တစ်သမတ်တည်း ဖြစ်သည်။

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

/// ကိုယ်တိုင်လက်မှတ်ရေးထိုးထားသော လက်မှတ်တွင် ပါဝင်သည့် ဆာဗာနာမည်။
const SERVER_NAME: &str = "localhost";

/// ကလိုင်းန့်မှ ပို့ဆောင်ပြီး ပြန်လည်ရရှိမည်ဟု မျှော်မှန်းထားသော ဘိုက်အရေအတွက်။
const PAYLOAD_LEN: usize = 64 * 1024;

/// ကိုယ်တိုင်လက်မှတ်ရေးထိုးထားသော လက်မှတ်တစ်ခုတည်းအတွက် ကလိုင်းန့်နှင့် ဆာဗာ config များကို ဖန်တီးခြင်း။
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
    // ဆာဗာသည် ဆက်သွယ်မှုတစ်ခုကို လက်ခံပြီး payload တစ်စုံကို ဖတ်ယူကာ မူလအတိုင်း ပြန်လည်ပို့ဆောင်သည်။
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ကလိုင်းန့်က အရင်ဆုံး ပိတ်ပစ်သည်။ ထိုအချိန်မတိုင်မီ echo data ကို ဆက်လက်ဖတ်ရှုနိုင်သေးသည်။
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

    // ကလိုင်းန့်၏ close notification သည် ဆာဗာ၏ ဖတ်ရှုမှုကို အဆုံးသတ်စေပြီး၊ ဆာဗာသည် transport ပိတ်ပစ်မှုမတိုင်မီ
    // ကိုယ်ပိုင် close notification ကို ပို့ဆောင်သည်။
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## စွမ်းဆောင်ရည် အကဲဖြတ်မှု အသေးစိတ်အချက်အလက်များ

${ ./bench/detail.md }
