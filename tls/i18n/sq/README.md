# hio_tls

Shtresa TLS e hio-s. Ajo drejton drejtpërdrejt makinën e gjendjes pa tampon të [rustls](https://docs.rs/rustls), duke punuar mbi çdo rrjedhë `AsyncReadRentVec + AsyncWriteRentVec`, pa ruajtur më tamponë të përhershëm prej 16 KB për çdo lidhje.

Teksti i koduar lexohet në një bllok të pjatës së buferit dhe i dorëzohet në vend për t'u përpunuar nga rustls; teksti i zbuluar shkruhet direkt në buferin e thirrësit; blloku kthehet menjëherë në pjatë sapo të mbarohet. Lidhjet e papërdorura me ruajtje aktiviteti nuk zënë asnjë bllok buferi; makina e gjendjes në hapësirën e përdoruesit është rreth 1.2 KB.

Tipari nuk aktivizohet si parazgjedhje. Në Linux, pasi aktivizohet `ktls`, sapo përfundon dorëzimi, çelësat e dërgimit dhe marrjes i dorëzohen bërthamës: mbrojtja e regjistrave zhvendoset në soket, memoria TLS në nivelin e përdoruesit ulet në 0, dhe mekanizmat e dërgimit pa kopjim si `send_file` mund të veprojnë drejtpërdrejt mbi lidhjen e kriptuar. `ktls_compiled()` raporton gjatë kompilimit nëse konfigurimi aktual e mbështet këtë aftësi, pa bërë zbulim në bërthamë.

## Vlerësimi i performancës

${ ./bench.md }

## Veçoritë kryesore

- Makinë gjendjeje pa buferim: lidhja ruan vetëm gjendjen dhe tabelën e çelësave të rustls, pa bufer dyfish të rritshëm të regjistrimeve.
- Zënie zerë kur është bosh: dritarja e koduar (`rx_buf`) dhe teksti i zbuluar në përkohje (`PlainBuf`) janë dy blloqe të pavarura të kërkuara sipas nevojes, secili kthehet menjëherë në `BufPool` sapo të zbrazet ose të jetë bosh, `live_block_cnt` rikthehet në 0; dritarja e koduar rritet sipas nevojes nga 4 KB.
- Lexim/shkrim rrjedhës në nivel rekordi: çdo lexim përpunon një rekord; shkrimi me tampon të madh ndahet automatikisht në disa rekorde dhe dërgohet në grup brenda një thirrjeje të vetme, deri në 64 KB; teksti i cifruar i grupuar shkruhet si një bllok i vetëm i rezervuari përmes një thirrjeje të vetme `write_all`, ndërsa pjesa e mbetur e tekstit të pashifruar nga tamponi i vogël ruhet përkohësisht për leximin e ardhshëm; kur edhe dritarja e ruajtjes përkohëse mbushet, rekordet e dekriptuara brenda rustls mbeten gjithashtu për leximin e ardhshëm dhe nuk presin më tej për transmetim.
- Mbyllje e pastër gjysmë: `shutdown` në rrugën e hapësirës së përdoruesit dërgon fillimisht `close_notify` pastaj mbyll drejtimin e shkruar nën; pas mbylljes nga ana tjetër, leximi kthen 0, ndërprerja raporton `UnexpectedEof`.
- Çlirimi në bërthamë: me tiparin `ktls`, `AsKtlsFd`-i i përcjelljes raporton `ktls_supported()` dhe përshkruesin e zhveshur; pasi përfundon dorëzimi dhe nuk ka të dhëna të mbetura, çelësat i dorëzohen `install_ktls`-it të drejtuesit, i cili instalon kTLS-në. Nëse përcjellja ose bërthama nuk e mbështesin, lidhja mbetet pa ndërprerje në nivelin e përdoruesit. Ky crate nuk varet drejtpërdrejt nga `hio_linux_sys`.
- Përparim pa ndërhyrje dhe pa çiftim: `TlsStream` përcjell `AsDriverSock`, dhe `hio_fs::send_file` mund të shkruajë drejtpërdrejt në rrjedhën TLS; ky crate nuk çiftohet drejtpërdrejt me tiparin e monitorimit të grupit në gjendje pushimi. Thirrësi mund të marrë `TcpStream`-in bazë dhe `TlsState`-n përmes `into_parts` / `from_parts` gjatë pushimit, për t'ia dorëzuar atyre `hio_tcp::idle::IdleTcpSet`.
- Negociimi ALPN: `alpn_protocol` kthen protokollin e aplikacionit të zgjedhur gjatë dorëzimit; ruajtja kompakte prej 16 baitësh i përmban brenda saj protokollet e zakonshme dhe ato të përshtatura me deri në 14 baite, ndërsa protokollet më të gjata kalojnë automatikisht në ruajtje të hollë. `TlsStream`, `TlsSplit` dhe `TlsState` ruhen plotësisht edhe pas çlirimit në bërthamë.
- Përputhja e gabimeve: `TlsError::Io` mban drejtpërdrejt `hio_trait::IoError`; llojet e gabimeve bazë dhe kodet origjinale nuk humbasin kur mapohen në `io::Error`, dhe shndërrimi nuk ndan memorie.
- Ndarje plotësisht dypalëshe: `into_split_with` ndan lidhjen në `TlsReadHalf` dhe `TlsWriteHalf` sipas funksionit të mbyllur që ofron thirrësi; të dyja i referohen `TlsSplit<R, W>`, ndajnë të njëjtën gjendje TLS, me nga një portë për një bërthamë për çdo drejtim, kështu që leximi dhe shkrimi mund të avancojnë njëkohësisht. `TlsSplit` ofron `is_ktls_offloaded`, `user_tls_size` dhe `alpn_protocol`.

## Sematike pas zgjidhjes në kernel

Pas dorëzimit të mbrojtjes së regjistrimeve te kernel-i, hapësira e përdoruesit nuk përpson më asnjë regjistrim TLS, nga e cila lindin tre dallime:

- Cështja e kTLS në Linux e njeh dhe konsumon paralajmërimin TLS `close_notify` prej 2 baitësh; `EIO`-n e prodhur nga mbyllja e zakonshme e palës tjetër e ndjek pa probleme deri në EOF `Ok(0)`, duke ruajtur `EIO`-të e tjera të vërteta. Regjistrat e tjerë kontrollues të papërpunuar (si `NewSessionTicket` i TLS 1.3) vazhdojnë të shfaqen përmes `EIO`. Nëse shërbimi pas çlirimit ka palë tjetër që lexon me `recv`/`read` të zakonshëm, duhet të vendoset `send_tls13_tickets = 0`.
- Kernel-i nuk mund të dërgojë në mënyrë të vetëdijshme `close_notify`, `shutdown` pas zgjidhjes bën vetëm mbyllje gjysmë TCP.
- `KeyUpdate`-të dhe memoria e përkohshme e bileteve të seancës çlirohen së bashku me makinën e gjendjes në nivelin e përdoruesit. Bërthama i dekripton regjistrat; `KeyUpdate`-të dhe `NewSessionTicket`-et nuk kthehen në nivelin e përdoruesit, ndërsa kTLS nuk ka as ndërfaqe për instalimin e çelësave të rinj. Prandaj, lidhjet e çliruara nuk ndjekin `KeyUpdate`-të dhe nuk mbajnë gjurmë të kufirit të fshehtësisë së paketave kriptografike; lidhjet afatgjata duhet të rindërtohen vetë përpara se të arrihet ky kufi, ose të mbahen në TLS-në e nivelit të përdoruesit.

## Organizimi i skedarëve

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` dhe `KtlsState`. Sipas përgjegjësive, janë ndarë në `connector.rs` (pikat hyrëse për klientin dhe shërbimin), `state.rs` (mashina e gjendjes dhe dritarja e regjistrave), `record/` (dekriptimi dhe enkriptimi i regjistrave: `mod.rs` bën shpërndarjen, `decrypt.rs` dekripton, `encrypt.rs` enkripton), `drive.rs` (drejtuesi i përcjelljes), `rw.rs` (përcjellja e leximit dhe shkrimit), `handshake.rs` (dorëzimi, rifreskimi dhe mbyllja), `split.rs` (`TlsSplit` dhe gjysmat e leximit/shkrimit), `sni.rs` (zbulimi incremental i SNI-së në ClientHello dhe analizuesi i feta), `ktls.rs` (çlirimi në bërthamë), `idle.rs` (`TlsState` dhe pikat hyrëse për ndarjen/ribashkimin).
- `src/ktls.rs`: shndërrimi i pastër në Rust i çelësave të trafikut në `KtlsKey`; zbulimi i çlirimit dhe instalimi në soket i përket kontraktit të përcjelljes `AsKtlsFd`, ndërsa ky crate nuk emëron paketa platforme.
- `src/error.rs`: `TlsError` dhe mapimi në `io::Error`; varianti `Io` e ruan siç është `hio_trait::IoError`.
- `examples/tls_echo.rs`: demonstrim i plotë i dorëzimit, përsëritjes dhe mbylljes; `examples/sni_resolver.rs` demonstron dorëzim me konfigurim të ofruar nga një funksion kthimi për analizimin e SNI-së.

## Përdorimi dhe ndërfaqet

Klienti përdor `TlsConnector::connect`, ndërsa shërbimi përdor `TlsAcceptor::accept`. Të dyja pranojnë çdo rrjedhë që implementon `TlsIo` dhe mund të klonohen; `Rc<BufPool>`-i i kaluar gjatë ndërtimit siguron dritaren për çdo rrjedhë, duke ndarë me rezervën qendrore të njëjtën mekanikë rikuperimi 1 Hz.

Në konfigurimet e zakonshme, `TlsIo` është e barabartë me `AsyncReadRentVec + AsyncWriteRentVec`; në Linux, kur `ktls` është aktivizuar, kërkohet gjithashtu `AsKtlsFd`. `TlsStream::get_ref` huazon përcjellësin bazë.

Kur certifikata ndryshon sipas SNI-së, përdorni `TlsAcceptor::accept_with_resolver`. Ai lexon ClientHello-n e parë në një bllok të përbashkët, pret përgjigjen e rezolucionit duke përdorur emrin e pritësit të dhënë nga klienti dhe pastaj ia dorëzon të njëjtin bllok procesit të dorëzimit, pa lexuar përsëri të dhënat e enkriptuara. Kur kthimi i përgjigjes kthen `None`, lidhja përfundon me `TlsError::NoCertificate`.

Shembulli më poshtë përkon me `examples/sni_resolver.rs`:

```rust
//! Rezolvo konfigurimin e serverit nga SNI-ja e një lidhjeje TLS të simuluar.
//!
//! Certifikata gjenerohet brenda procesit; kthimi i rezolucionit mund ta shohë emrin e pritësit të dhënë nga klienti, ndërsa serveri lexon një ngarkesë dhe
//! e mbyll lidhjen. I gjithë procesi ekzekutohet mbi një backend deterministik memorie.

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

/// Emri i serverit i shoqëruar nga certifikata e nënshkruar vetë.
const SERVER_NAME: &str = "tenant.example.com";

/// Bajtët e dërguar nga klienti.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurimet e klientit dhe serverit për të ndërtuar të njëjtën certifikatë të nënshkruar vetë.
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

`parse_client_hello_sni` zbulon të njëjtin analizues të shiritave, që mund të ripërdoret nga rrjedha `CRYPTO` e QUIC: ai merr trupin e dorëzimit të ClientHello (pa bajtin e tipit dhe tri bajtët e gjatësisë) dhe lexon emrin e parë DNS.

Politika e keshëzimit mbetet përgjegjësi e thirrësit; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ofron mbi këtë kthim një keshë certifikatash me një bërthamë.

Për të aktivizuar zgjidhjen në kernel, më parë hapni ekstraktimin e çelësave, pastaj aktivizojeni veçorinë `ktls` në ndërtimin Linux:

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

## Gjendja e shkarkimit në kernel

`TlsStream::ktls_state()` tregon se në cilin hap ka arritur kjo lidhje; `is_ktls_offloaded()` është e baravlershme me `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: përdoret ende TLS në nivelin e përdoruesit—në ndërtim mungon `ktls`, transmetimi nuk arrin të marrë një deskriptor të pastër, kerneli nuk e ka modulimin `tls`, ose makina shtetërore në nivelin e përdoruesit ende mban regjistra të papërpunuar;
- `CipherUnsupported`: kombinimi i cifrimit i negociuar nuk ka format për regjistrat në kernel; edhe nëse kerneli mund të shkarkojë kombinime të tjera, lidhja mbetet në nivelin e përdoruesit;
- `Offloaded`: kerneli ka marrë mbrojtjen e regjistrave dhe makina shtetërore në nivelin e përdoruesit është çliruar;
- `Failed`: transferimi i çelësave e ka marrë tashmë makinën shtetërore në nivelin e përdoruesit, por instalimi ka dështuar; nga ky çast, lidhja raportohet si `ConnectionAborted`.

`hio_trait::Cap::ktls` përshkruan "çfarë është i disponueshëm gjatë kompilimit dhe zbulimit", ndërsa `KtlsState` përshkruan "në cilin hap ka arritur aktualisht kjo rrjedhë"; mos i ngatërroni të dyja. `USER_TLS_SIZE` është kufiri maksimal në bajte i makinës shtetërore të një lidhjeje në nivelin e përdoruesit; `user_tls_size` kthen përdorimin aktual të rrjedhës, i cili bëhet 0 pas shkarkimit.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` dhe `ktls_key_of_raw` zbulojnë shndërrimin e versionit të rustls, kombinimit të cifrimit dhe çelësve të trafikut në përfaqësimin kTLS; ato përdoren vetëm gjatë ndërtimit të parametrave të instalimit në anën e drejtuesit.

Pas caktimit të `alpn_protocols` në konfigurimin e rustls, mund të kërkojeni rezultatit e negociimit pas dorëzimit:

```rust
let proto = tls.alpn_protocol();
```

## Ndarje leximi/shkrimi

Pas dorëzimit, `TlsStream` mund të ndahet në dy gjysma, duke lejuar leximin dhe shkrimin të avancojnë çdo të vetmi:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` pranon vetëm një `FnOnce(S) -> (R, W)`, prandaj shtresa TLS nuk varet nga llojet e skokave konkrete, çdo funksion që mund të ndajë transportin është i mjaftueshëm.

Të dy gjysmat ndajnë gjendjen TLS dhe portët një-bërës në të dy drejtimet: leximi i koduar zënë vetëm portën e leximit, dërgimi i regjistrimeve zënë vetëm portën e shkruar, kur një fund pret rrjetin fundi tjetër mund ende të dërgojë. Çdo gjysmë ofron `is_ktls_offloaded`, `user_tls_size` dhe `alpn_protocol`. ALPN-i pas ndarjes përgjigjet nga një kach një bajtesh, protokole të tjera veq `h2` dhe `http/1.1` raportohen vetëm nga `TlsStream` para ndarjes.

Shembulli i plotë ekzekues që më poshtë korrespondon me `examples/tls_echo.rs`:

```rust
//! Përdorni një dëgjues TLS dhe një klient TLS për të reflektuar një ngarkesë.
//!
//! Programi ekzekutohet mbi një backend deterministik memorie: certifikata gjenerohet brenda procesit dhe dorëzimet në të dyja anët përparohen nga një ekzekutues me një bërthamë
//! me anë të polling-ut, prandaj gjatësia e ngarkesës e printuar është e njëjtë në çdo platformë.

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

/// Emri i serverit i shoqëruar nga certifikata e nënshkruar vetë.
const SERVER_NAME: &str = "localhost";

/// Numri i bajtëve që klienti dërgon dhe pret të reflektohen.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurimet e klientit dhe serverit për të ndërtuar të njëjtën certifikatë të nënshkruar vetë.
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
    // Serveri pranon një lidhje, lexon një ngarkesë dhe e reflekton të pandryshuar.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klienti mbyllet i pari; para kësaj, të dhënat e reflektuara mbeten të lexueshme.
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

    // Njoftimi i mbylljes nga klienti i jep fund leximit të serverit; serveri, para mbylljes së transmetimit,
    // dërgon edhe vetë njoftimin e mbylljes.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }
