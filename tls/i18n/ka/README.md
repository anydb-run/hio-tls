# hio_tls

hio-ის TLS ფენა. ის პირდაპირ აქვს [rustls](https://docs.rs/rustls)-ის უბუფერო მდგომარეობითი ავტომატი და მუშაობს ნებისმიერ `AsyncReadRentVec + AsyncWriteRentVec` ნაკადზე, ამიტომ თითოეული კავშირისთვის აღარ არის საჭირო მუდმივად გამორჩენილი 16 KB მიღებისა და გასწორის ბუფერები.

დაცული ტექსტი, რომელიც ბუფერის ბაზრის ერთ ბლოკში კითხვდება, ადგილზე rustls-ს გადაეცემა დამუშავებისთვის; დისკრიფტდა ღია ტექსტი პირდაპირ ჩაიწერება მწოდანის ბუფერში; ბლოკი, როგორც კი გამოიყენება, მყისიერად ბაზარში ბრუნდება. აზრზე გათავისუფლებული (keep-alive) კავშირები არავითარ ბუფერის ბლოკს არ იკავებს; მომხმარებლის რეჟიმის მდგომარეობის ავტომატი დაახლ. 1.2 KB-ია.

ფუნქციონალითი თავიდან გამორთულია. Linux-ზე `ktls`-ის ჩართვის შემდეგ, როგორც კი ჰენდშეიკი მთვარივდება, მიღებისა და გასწორის გასაღებები ბირთვს გადაეცემა: ჩანაწერების დაცვა სოკეტში გადადის, მომხმარებლის რეჟიმში TLS-ის მეხსიერება 0-მდე მცირდება, ხოლო `send_file`-ის მსგავსი ნულოვანი კოპირების გადაცემები პირდაპრად უკვე დაშიფრულ კავშირზე იქმნება. `ktls_compiled()` კომპილაციის მომენტში აცხადებს, აქვს თუ არა მიმდინარე სრულებას ამ შესაძლებლობა, ბირთვს არ ამოწმებს.

## წარმადობის შეფასება

${ ./bench.md }

## მთავარი მახასიათობები

- ბუფერის გარეშე მდგომარეობის ავტომატი: კავშირი ინარჩუნებს მხოლოდ rustls-ის მდგომარეობას და გასაღებთა სქემას, ზრდილ რეკორდისორის ბუფერის გარეშე.
- აზრზე ნულოვანი დაკავება: დაცული ტექსტის სარდალი (`rx_buf`) და დროებითი ღია ტექსტი (`PlainBuf`) არიან ორი დამოუკიდებელი, საჭიროების მიხედვით გამოყოფილი ბლოკი; თითოეული, როგორც კი გამოიცლება ან აზრზე იქნება, მყისიერად `BufPool`-ში ბრუნდება, `live_block_cnt` 0-ზებრუნდება; დაცული ტექსტის სარდალი 4 KB-დან საჭიროების მიხედვით იზრდება.
- ჩანაწერების დონეზე სტრიმული წაკითხვა-წერა: ერთი წაკითხვისას დამუშავდება ერთი ჩანაწერი; დიდი ბუფერით წერისას მონაცემები ავტომატურად იყოფა მრავალ ჩანაწერად და ერთი გამოძახების ფარგლებში პაკეტურად იგზავნება, მაქსიმუმ 64 KB-მდე. შეკრული დაშიფრული მონაცემები ერთი ბუფერის ბლოკის სახით ერთი `write_all`-ით იწერება, ხოლო პატარა ბუფერში დარჩენილი გაშიფრული მონაცემები შემდეგ წაკითხვამდე ინახება; თუ დამატებითი შენახვის ფანჯარაც სავსეა, rustls-ში უკვე გაშიფრული ჩანაწერებიც შემდეგ წაკითხვამდე რჩება და გადაცემის დასრულებას არ ელოდება.
- სუფთა ნახევრად დახურვა: მომხმარებლის რეჟიმის გზის `shutdown` ჯერ `close_notify`-ს გააგზავნის, შემდეგ ძირითადი წერის მიმართულებას დახურავს; მორწმუნებლის დახურვის შემდეგ წაკითხვა 0-ს დააბრუნებს, გაკვეთილობა კი `UnexpectedEof`-ს შეატყობინებს.
- ბირთვში გადატვირთვა: `ktls` ფუნქციონალის შემთხვევაში გადაცემის `AsKtlsFd` აცხადებს `ktls_supported()`-სა და ცარიელ დესკრიპტორს; ჰენდშეიქის დასრულებისა და დარჩენილი მონაცემების არარსებობის შემთხვევაში გასაღებები დრაივერის `install_ktls`-ს გადაეცემა და დრაივერი kTLS-ს აყენებს. თუ გადაცემა ან ბირთვი ამას არ მხარს უჭერს, სისტემა უფეროდ რჩება მომხმარებლის რეჟიმში. ეს კრეტი პირდაპირ არ არის დამოკიდებული `hio_linux_sys`-ზე.
- მართუთი გადაცემა და ნულოვანი კავშირი: `TlsStream` გადასცემს `AsDriverSock`-ს, `hio_fs::send_file` პირდაპრად წერს TLS ნაკადზე; ეს კრეტი პირდაპრად არ არის დაკავშირებული უმოქმედო ბატეით მეთვალყურების ფუნქციონალთან — მომხმარებელს შეუძლია უმოქმედობისას `into_parts` / `from_parts`-ით აღიღოს ქვედა დონის `TcpStream` და `TlsState` და გადაეცეს `hio_tcp::idle::IdleTcpSet`-ს მართვისთვის.
- ALPN-ის შეთანხმება: `alpn_protocol` აბრუნებს ჰენდშეიქში არჩეულ აპლიკაციურ პროტოკოლს; 16 ბაიტიანი კომპაქტური შენახვაში ინლაინით ინახება გავრცელებული და 14 ბაიტზე ხანმოკლე პირობითი პროტოკოლები, ხანგრძლივი პროტოკოლები ავტომატურად დეგრადაციულდება მცირე ყუთის შენახვამდე, `TlsStream`, `TlsSplit` და `TlsState` ბირთვში გადატვირთვის შემდეგაც სრულად ინახება.
- შეცდომების სიზუსტე: `TlsError::Io` პირდაპირ შეიცავს `hio_trait::IoError`-ს; ქვედა დონის შეცდომის ტიპი და საწყისი კოდი `io::Error`-ში გაგზავნისას არ იკარგება, გარდაქმნა მეხსიერებას არ გამოყოფს.
- მთლიანდუპლექსური დაყოფა: `into_split_with` მომხმარებლის მიერ მიწოდებული ჩაკეტილი ფუნქციის მიხედვით კავშირს ყოფს `TlsReadHalf`-ად და `TlsWriteHalf`-ად; ორივე დერეფერენცირდება `TlsSplit<R, W>`-ზე, იზიარებს ერთსა და იმავე TLS მდგომარეობას, თითოეული მიმართულებისთვის აქვს ერთი მრავალბირთვიანი ჩაკეტილი, წაკითხვა და წერა ერთდროულად წინ წაიწევს. `TlsSplit` გთავაზობს `is_ktls_offloaded`-ს, `user_tls_size`-ს და `alpn_protocol`-ს.

## მნიშვნელობები ბირთვში გადატვირთვის შემდეგ

რეკორდის დაცვის ბირთვს გადაცემის შემდეგ, მომხმარებლის რეჟიმი აღარ ანალიზებს არავითარ TLS რეკორდს, რაც სამ მნიშვნელოვან განსხვავებას ქმნის:

- Linux kTLS-ის გზა ამოიცნობს და იყენებს 2 ბაიტიან TLS `close_notify` გაფრთხილებას; მოპირდაპირის ნორმალური დახურვის შედეგად წარმოქმნილი `EIO` სუფთად გარდაიქმნება EOF `Ok(0)`-ად და დანარჩენი რეალური `EIO` ინახება; დანარჩენი დაუმუშავებელი კონტროლის ჩანაწერები (მაგ. TLS 1.3 `NewSessionTicket`) კვლავ `EIO`-ს მეშვეობით იქნება ხელმისაწვდომი. გადატვირთული სერვერის შემთხვევაში, თუ მოპირდაპირე იყენებს ჩვეულებრივ `recv`/`read`-ს, საჭიროა `send_tls13_tickets = 0`-ის დაყენება.
- ბირთვი `close_notify`-ს აქტიურად ვერ გააგზავნის, გადატვირთული `shutdown` მხოლოდ TCP-ს ნახევრად დახურვას აკეთებს.
- KeyUpdate-ები და სესიის ბილეთების ქეში მომხმარებლის რეჟიმის მდგომარეობით ავტომატთან ერთად თავისუფლდება. ბირთვი ჩანაწერებს აშიფრავს, ამიტომ `KeyUpdate` და `NewSessionTicket` მომხმარებლის რეჟიმში აღარ ბრუნდება, ხოლო kTLS-ს ახალი გასაღების დაყენების ინტერფეისიც არ აქვს; შესაბამისად, გადატვირთული კავშირი `KeyUpdate`-ს აღარ მიჰყვება და კრიპტოპაკეტის გარდაფასვლის ზღვარსაც არ აკონტროლებს. ხანგრძლივი კავშირები ამ ზღვრის მიღწევამდე უნდა აღდგეს თვითონ, ან მომხმარებლის რეჟიმის TLS-ში უნდა დარჩეს.

## ფაილების განლაგება

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` და `KtlsState`. პასუხისმგებლობების მიხედვით დაყოფილია: `connector.rs` (კლიენტისა და სერვერის შესასვლელები), `state.rs` (მდგომარეობითი ავტომატი და ჩანაწერების ფანჯარა), `record/` (ჩანაწერების დაშიფვრა-აშიფრვა: `mod.rs` განაწილებს, `decrypt.rs` აშიფრავს, `encrypt.rs` აშიფრავს), `drive.rs` (გადაცემის დრაივერი), `rw.rs` (წაკითხვა-წერის გადაცემა), `handshake.rs` (ჰენდშეიქი, განახლება და დახურვა), `split.rs` (`TlsSplit` და წაკითხვა-წერის ნახევრები), `sni.rs` (ClientHello SNI-ის ინკრემენტული სნიფინგი და სლაივის პარსერი), `ktls.rs` (ბირთვში გადატვირთვა), `idle.rs` (`TlsState` და დაშლა/შედუღების შესასვლელები).
- `src/ktls.rs`: ტრაფიკის გასაღებების `KtlsKey`-ად სუფთა Rust-ით გარდაქმნა; გადატვირთვის შემოწმება და სოკეტის დაყენება `AsKtlsFd` გადაცემის ხელშეკრულებას მიეკუთვნება, ამიტომ ეს კრეტი პლატფორმულ პაკეტებს სახელს არ აძლევს.
- `src/error.rs`: `TlsError` და მისი `io::Error`-ში გაგზავნა; `Io` ვარიანტი `hio_trait::IoError`-ს უცვლელად ინახავს.
- `examples/tls_echo.rs`: ჰენდშეიქის, ექოსა და დახურვის სრული დემონსტრაცია; `examples/sni_resolver.rs`: დემონსტრირებს ჰენდშეიქს, რომელშიც კონფიგურაცია SNI-ის პარსვის კოლბექით მიიწოდება.

## გამოყენება და ინტერფეისები

კლიენტი იყენებს `TlsConnector::connect`-ს, სერვერი კი `TlsAcceptor::accept`-ს. ორივე იღებს ნებისმიერ ნაკადს, რომელიც ახორციელებს `TlsIo`-ს, და ორივე კლონირებადია; კონსტრუქტორში გადაცემული `Rc<BufPool>` თითოეული ნაკადისთვის ფანჯარას უზრუნველყოფს და ძირითად ბუფერებთან ერთად იყენებს იმავე 1 Hz აღდგენის მექანიზმს.

`TlsIo` ჩვეულებრივ შედგენაში ეკვივალენტურია `AsyncReadRentVec + AsyncWriteRentVec`-ის; Linux-ზე და `ktls`-ის ჩართვის შემთხვევაში ასევე საჭიროა `AsKtlsFd`. `TlsStream::get_ref` ქვედა დონის გადაცემას ვერსხობს.

როდესაც სერტიფიკატი SNI-ის მიხედვით იცვლება, გამოიყენეთ `TlsAcceptor::accept_with_resolver`. ის პირველ ClientHello-ს კითხულობს პულური ბლოკში, კლიენტის მიერ მოწოდებული ჰოსტის სახელით ელოდება რეზოლუციის კოლბექს, შემდეგ კი იმავე ბლოკს გადასცემს ხელშეკრულებას, ამიტომ შიფრულ მონაცემებს არ კითხულობს განმეორებით. როდესაც კოლბექსი `None`-ს აბრუნებს, კავშირი სრულდება `TlsError::NoCertificate`-ით.

შემდეგი მაგალითი შეესაბამება `examples/sni_resolver.rs`-ს:

```rust
//! TLS-ის სიმულაციური კავშირიდან SNI-ის საფუძველზე სერვერის კონფიგურაციის გაშლა.
//!
//! სერტიფიკატი პროცესშივე იქმნება, რეზოლუციის კოლბექს კი ხელმისაწვდომი აქვს კლიენტის მიერ მოწოდებული ჰოსტის სახელი; სერვერი ერთი პელოადის წაკითხვის შემდეგ
//! კავშირს წყვეტს. მთელი პროცესი დეტერმინისტულ მეხსიერების უკანა პლანზე მუშაობს.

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

/// თვითხელმოწერილი სერტიფიკატით გადმოცემული სერვერის სახელი.
const SERVER_NAME: &str = "tenant.example.com";

/// კლიენტის მიერ გაგზავნილი ბაიტები.
const PAYLOAD: &[u8] = b"ping";

/// იმავე თვითხელმოწერილი სერტიფიკატის კლიენტისა და სერვერის კონფიგურაციების შექმნა.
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

`parse_client_hello_sni` ავლენს იმავე სლაისის პარსერს, რათა QUIC-ის `CRYPTO` ნაკადმა შეძლოს მისი ხელახლა გამოყენება: მას გადაეცემა ClientHello-ის ხელშეკრულების სხეული (ერთბაიტიანი ტიპისა და სამბაიტიანი სიგრძის გარეშე) და იგი კითხულობს პირველ DNS სახელს.

კეშირების სტრატეგიის პასუხისმგებლობა მომხმარის მხარესაა; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ამ ჰუკზე ატვირთავს ერთბირთვიან სერტიფიკატების კეშს.

ბირთვში გადატვირთვის ჩასართობისთვის, ჯერ გასაღებთა ამოღება უნდა გაიხსნას, შემდეგ Linux შექმნაში `ktls` ფიჩერი ჩართოთ:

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

## ბირთვის განტვირთვის მდგომარეობა

`TlsStream::ktls_state()` აჩვენებს, რომელ ეტაპზეა მიღწეული ეს კავშირი, ხოლო `is_ktls_offloaded()` ეკვივალენტურია `ktls_state() == KtlsState::Offloaded`-ისა:

- `Unsupported`: ამჟამად კვლავ მომხმარებლის რეჟიმის TLS-ია — შედგენაში `ktls` არ არის, გადაცემისას ნაქენი დესკრიპტორი არ მიიღება, ბირთვში `tls` მოდული არ არის, ან მომხმარებლის რეჟიმის მანქანაზე ჯერ კიდევ გამოუტანი ჩანაწერებია;
- `CipherUnsupported`: შეთანხმებულმა შრიფტის კომპლექტმა ბირთვის ჩანაწერის ფორმატი არ გააჩნია; თუნდაც ბირთვს სხვა კომპლექტების განტვირთვა შეეძლოს, კავშირი მაინც მომხმარებლის რეჟიმში რჩება;
- `Offloaded`: ბირთვი ჩანაწერების დაცვას იკისრებს, მომხმარებლის რეჟიმის მანქანა კი უკვე გათავისუფლდა;
- `Failed`: საკვლევის გადაცემამ მომხმარებლის რეჟიმის მანქანა უკვე წაართვა, მაგრამ დაყენება ჩავარდა; ამის შემდეგ კავშირი მუდმივად `ConnectionAborted`-ის შეცდომას ავლენს.

`hio_trait::Cap::ktls` აღწერს „კომპილაციისა და გამოვლენის ეტაპებზე ხელმისაწვდომობას", ხოლო `KtlsState` — „ამ ნაკადის რეალურად მიღწეულ ეტაპს"; ეს ორი არ უნდა ავცვალოთ ერთმანეთში. `USER_TLS_SIZE` მომხმარებლის რეჟიმის კავშირის მანქანის ბაიტების ზედა ზღვარია, ხოლო `user_tls_size` აბრუნებს ამ ნაკადის მიერ ამჟამად დაკავებულ მოცულობას; განტვირთვის შემდეგ ის 0-ია.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` და `ktls_key_of_raw` ავლენენ rustls-ის ვერსიას, შრიფტის კომპლექტსა და ტრაფიკის საკვლეებს kTLS-ის წარმოდგენაში; ისინი მხოლოდ დრაივერის მხარის დაყენების პარამეტრების შექმნისას გამოიყენება.

rustls კონფიგურაციაში `alpn_protocols` დაყენების შემდეგ, handshake-ის დასრულებით მოლაპარაკების შედეგი შეგიძლიათ გამოიკითხოთ:

```rust
let proto = tls.alpn_protocol();
```

## წაკითხვა-წერის გაყოფა

handshake დასრულების შემდეგ `TlsStream` ორ ნახევარად შეიძლება გაიყოს, რომ წაკითხვაც და წერაც დამოუკიდებლად პროგრესირებდნენ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` მხოლოდ ერთ `FnOnce(S) -> (R, W)`-ს იღებს, ამიტომ TLS ფენა კონკრეტულ სოკეტის ტიპზე არ არის დამოკიდებული, ნებისმიერი ჩაკლო, რომელიც ტრანსპორტს ყოფს, მიღებულია.

ორივე ნახევარი TLS მდგომარეობასა და ორივე მიმართულების ერთი ბირთვის ღიას იგონებს: დაცული ტექსტის წაკითხვა მხოლოდ წაკითხვის ღია იკავებს, რეკორდის გაგზავნა მხოლოდ წერის ღია, ერთი ნაბიჯი ქსელის მოლოდინში იქნება, მეორე მაინც გაგზავნის მქონელია. თითო ნახევარი უზრუნველყოფს `is_ktls_offloaded`, `user_tls_size` და `alpn_protocol`. გაყოფის შემდეგ ALPN ერთი ბაითიანი ბუფერით პასუხობს, `h2`, `http/1.1`-ის გარდა პროტოკოლები მხოლოდ გაყოფამდე `TlsStream` აცხადებს.

ქვემოთ მოცემული სრულად გამოსავალი მაგალითი `examples/tls_echo.rs`-ს შეესაბამება:

```rust
//! TLS-ის მსმენელისა და TLS-ის კლიენტის მეშვეობით პელოადის ექოს მიწოდება.
//!
//! პროგრამა დეტერმინისტულ მეხსიერების უკანა პლანზე მუშაობს: სერტიფიკატი პროცესშივე იქმნება, ხოლო ორივე მხარის ხელშეკრულებას ერთბირთვიანი აღმასრულებელი
//! პოლინგით აწინაურებს, ამიტომ ექოში დაბრუნებული პელოადის სიგრძე ნებისმიერ პლატფორმაზე ერთნაირი იქნება.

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

/// თვითხელმოწერილი სერტიფიკატით გადმოცემული სერვერის სახელი.
const SERVER_NAME: &str = "localhost";

/// კლიენტის მიერ გაგზავნილი და დაბრუნების მოლოდინში მყოფი ბაიტების რაოდენობა.
const PAYLOAD_LEN: usize = 64 * 1024;

/// იმავე თვითხელმოწერილი სერტიფიკატის კლიენტისა და სერვერის კონფიგურაციების შექმნა.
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
    // სერვერი იღებს კავშირს, კითხულობს ერთ პელოადს და იგივე სახით აბრუნებს.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // კლიენტი პირველი წყვეტს კავშირს; მანამდე ექოში დაბრუნებული მონაცემები კვლავ კითხვადია.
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

    // კლიენტის დახურვის შეტყობინება სერვერის წაკითხვას აწყვეტს, ხოლო სერვერი გადაცემის დახურვამდე
    // თავის დახურვის შეტყობინებას აგზავნის.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## წარმადობის შეფასების დეტალები

${ ./bench/detail.md }
