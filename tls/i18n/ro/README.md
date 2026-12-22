# hio_tls

Stratul TLS al hio. Acesta controlează direct mașina de stări fără buffer a [rustls](https://docs.rs/rustls), rulând pe orice flux `AsyncReadRentVec + AsyncWriteRentVec`, fără a mai menține permanent 16 KB de bufferi de trimitere și primire pentru fiecare conexiune.

Cifrul citit într-un bloc din piscina de tampon este procesat pe loc de rustls, iar textul în clar decodat este scris direct în tamponul apelantului; blocul este returnat imediat în piscă după ce este epuizat. Conexiunile idle de tip keep-alive nu ocupă niciun bloc de tampon, mașina de stări din spațiul utilizator alocând aproximativ 1,2 KB.

Caracteristica nu este activată implicit. Pe Linux, după activarea `ktls`, cheile de trimitere și primire sunt predate nucleului imediat după finalizarea negocierii: protecția înregistrărilor este mutată în socket, memoria TLS din spațiul utilizatorului scade la 0, iar mecanismele de trimitere fără copiere, precum `send_file`, pot opera direct pe conexiunea deja criptată. `ktls_compiled()` raportează la compilare dacă build-ul curent are această funcționalitate, fără a detecta nucleul.

## Evaluarea performanței

${ ./bench.md }

## Caracteristici principale

- Mașină de stări fără tampon: conexiunea păstrează doar starea și tabela de chei a rustls, fără un dublu tampon de înregistrări extensibil.
- Zero alocare la repaus: fereastra de cifr (`rx_buf`) și textul în clar intermediat (`PlainBuf`) sunt două blocuri alocate pe demand, fiecare fiind returnat în `BufPool` imediat ce este golit sau aflat la repaus, `live_block_cnt` revine la 0; fereastra de cifr crește de la 4 KB pe demand.
- Citire/scriere în flux la nivel de înregistrare: fiecare citire procesează o singură înregistrare; scrierile cu buffer mare sunt împărțite automat în mai multe înregistrări și trimise în lot, într-un singur apel, până la 64 KB. Textul cifrat rezultat din lot este scris ca un singur bloc de pool printr-un singur `write_all`, iar textul clar rămas din bufferul mic este stocat temporar pentru următoarea citire; când și fereastra de stocare temporară se umple, înregistrările deja decriptate intern de rustls rămân tot pentru următoarea citire, nefiind așteptate pentru transmisie.
- Închidere curată a jumătății: `shutdown` pe calea din spațiul utilizator trimite mai întâi `close_notify` și apoi închide direcția de scriere de nivel inferior; după închiderea de partea cealaltă, citirea returnează 0, iar o întrerupere raportează `UnexpectedEof`.
- Delegare către nucleu: sub caracteristica `ktls`, `AsKtlsFd` din transport raportează `ktls_supported()` și descriptorul brut; după finalizarea negocierii și fără date reziduale, cheile sunt predate funcției `install_ktls` a driverului, care instalează kTLS. Dacă transportul sau nucleul nu o suportă, execuția rămâne transparent în spațiul utilizatorului. Acest crate nu depinde direct de `hio_linux_sys`.
- Transparent și decuplat: `TlsStream` redirecționează `AsDriverSock`, iar `hio_fs::send_file` poate scrie direct pe fluxul TLS; acest crate nu este cuplat direct cu caracteristica de ascultare în lot în stare de inactivitate. Apelantul poate extrage, în stare de inactivitate, `TcpStream`-ul subiacent și `TlsState` prin `into_parts` / `from_parts` și le poate preda către `hio_tcp::idle::IdleTcpSet` pentru gestionare.
- Negociere ALPN: `alpn_protocol` returnează protocolul de aplicație selectat în timpul negocierii; protocoalele comune și cele personalizate de până la 14 octeți sunt stocate inline în stocarea compactă de 16 octeți, iar protocoalele mai lungi revin automat la o stocare externă. `TlsStream`, `TlsSplit` și `TlsState` rămân intacte chiar și după delegarea către nucleu.
- Fidelitatea erorilor: `TlsError::Io` poartă direct `hio_trait::IoError`; tipurile de erori de nivel inferior și codurile lor originale nu se pierd la maparea către `io::Error`, iar conversia nu alocă memorie.
- Împărțire full-duplex: `into_split_with` împarte conexiunea în `TlsReadHalf` și `TlsWriteHalf` conform unei funcții închise furnizate de apelant; ambele dereferencează către `TlsSplit<R, W>`, partajând aceeași stare TLS, cu câte o poartă pe un singur nucleu pentru fiecare direcție, permițând citirii și scrierii să progreseze simultan. `TlsSplit` oferă `is_ktls_offloaded`, `user_tls_size` și `alpn_protocol`.

## Semantica după delegarea în nucleu

După ce protecția înregistrărilor este preluată de nucleu, spațiul utilizator nu mai analizează nicio înregistrare TLS, generând trei diferențe:

- Calea Linux kTLS identifică și consumă alerta TLS de 2 octeți `close_notify`, transformând curat `EIO` generat de închiderea normală a partenerului în EOF `Ok(0)`, păstrând în același timp ceilalți `EIO` reali; celelalte înregistrări de control neprocesate (cum ar fi `NewSessionTicket` din TLS 1.3) rămân expuse prin `EIO`. Într-un server cu delegare, dacă partenerul citește prin `recv`/`read` obișnuite, ar trebui setat `send_tls13_tickets = 0`.
- Nucleul nu poate emite proactiv `close_notify`; după delegare, `shutdown` execută doar o închidere parțială TCP.
- KeyUpdate și cache-ul de tichete de sesiune sunt eliberate odată cu mașina de stări din spațiul utilizatorului. Nucleul decriptează înregistrările; `KeyUpdate` și `NewSessionTicket` nu revin în spațiul utilizatorului, iar kTLS nu oferă o interfață pentru instalarea unor noi chei. Prin urmare, conexiunile delegate nu urmăresc `KeyUpdate` și nici nu țin evidența limitelor de confidențialitate ale seturilor de cifre; conexiunile pe termen lung trebuie reconstruite înainte de atingerea limitei sau să rămână în TLS din spațiul utilizatorului.

## Structura fișierelor

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` și `KtlsState`. Fișierele sunt împărțite pe responsabilități: `connector.rs` (punctele de intrare pentru client și server), `state.rs` (mașina de stări și fereastra de înregistrări), `record/` (criptare/decriptare a înregistrărilor: `mod.rs` distribuie, `decrypt.rs` decriptează, `encrypt.rs` criptează), `drive.rs` (driverul de transport), `rw.rs` (transmiterea citirii și scrierii), `handshake.rs` (negociere, reîmprospătare și închidere), `split.rs` (`TlsSplit` și jumătățile de citire/scriere), `sni.rs` (detectare incrementală a SNI din ClientHello și parser de slice-uri), `ktls.rs` (delegare către nucleu), `idle.rs` (puncte de intrare pentru `TlsState` și asamblare/dezasamblare).
- `src/ktls.rs`: conversie pur Rust a cheilor de trafic în `KtlsKey`; detectarea delegării și instalarea în socket fac parte din contractul de transport `AsKtlsFd`, iar acest crate nu denumește pachete specifice platformei.
- `src/error.rs`: `TlsError` și maparea către `io::Error`; varianta `Io` păstrează intact `hio_trait::IoError`.
- `examples/tls_echo.rs`: demonstrație completă a negocierii, ecoului și închiderii; `examples/sni_resolver.rs` demonstrează negocierea cu configurare furnizată printr-un callback de rezoluție SNI.

## Utilizare și interfețe

Clienții folosesc `TlsConnector::connect`, iar serverele `TlsAcceptor::accept`. Ambele acceptă orice flux care implementează `TlsIo` și pot fi clonate; `Rc<BufPool>`-ul transmis la construcție furnizează fereastra pentru fiecare flux, partajând același pool de bufferi central cu reciclare la 1 Hz.

În build-urile obișnuite, `TlsIo` este echivalent cu `AsyncReadRentVec + AsyncWriteRentVec`; pe Linux, cu `ktls` activat, se mai solicită și `AsKtlsFd`. `TlsStream::get_ref` împrumută transportul subiacent.

Când certificatul variază odată cu SNI, utilizați `TlsAcceptor::accept_with_resolver`. Acesta citește primul ClientHello într-un bloc din pool, așteaptă callback-ul de rezoluție folosind numele de gazdă furnizat de client, apoi transmite același bloc procesului de handshake, astfel încât nu se citesc din nou datele cifrate. Dacă callback-ul returnează `None`, conexiunea este închisă cu `TlsError::NoCertificate`.

Exemplul de mai jos corespunde fișierului `examples/sni_resolver.rs`:

```rust
//! Rezolvă configurația de server pe baza SNI dintr-o conexiune TLS simulată.
//!
//! Certificatul este generat în interiorul procesului, callback-ul de rezoluție poate accesa numele de gazdă furnizat de client, iar serverul, după ce citește o încărcătură utilă,
//! închide conexiunea. Întregul proces rulează pe un backend de memorie determinist.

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

/// Numele de server inclus în certificatul autosesat.
const SERVER_NAME: &str = "tenant.example.com";

/// Octeții trimiși de client.
const PAYLOAD: &[u8] = b"ping";

/// Configurează clientul și serverul pentru a utiliza același certificat autosesat.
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

`parse_client_hello_sni` expune același parser de slice, reutilizabil de fluxul `CRYPTO` din QUIC: se primește corpul de handshake al ClientHello (fără octetul de tip și cei trei octeți de lungime) și se extrage primul nume DNS.

Politica de cache este responsabilitatea apelantului; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) oferă un cache de certificate pe un singur nucleu peste acest hook.

Pentru a activa delegarea în nucleu, activați mai întâi extragerea cheilor, apoi activați caracteristica `ktls` în compilarea Linux:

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

## Starea de descărcare în kernel

`TlsStream::ktls_state()` indică în ce etapă a ajuns conexiunea, iar `is_ktls_offloaded()` este echivalent cu `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: TLS-ul este încă în modul utilizator — build-ul nu include `ktls`, transportul nu poate obține un descriptor brut, kernelul nu are modulul `tls` sau mașina de stări din modul utilizator încă are înregistrări neevacuate;
- `CipherUnsupported`: setul de cifre negociat nu are un format de înregistrare în kernel; chiar dacă kernelul poate descărca alte seturi de cifre, conexiunea rămâne în modul utilizator;
- `Offloaded`: kernelul preia protecția înregistrărilor, iar mașina de stări din modul utilizator a fost eliberată;
- `Failed`: transferul cheilor a preluat deja mașina de stări din modul utilizator, dar instalarea a eșuat; de acum înainte, conexiunea va genera o eroare `ConnectionAborted`.

`hio_trait::Cap::ktls` descrie „ce este disponibil la compilare și la detectare", în timp ce `KtlsState` descrie „în ce etapă a ajuns efectiv acest flux"; cele două nu trebuie confundate. `USER_TLS_SIZE` reprezintă limita superioară în octeți a stării mașinii de stări TLS din modul utilizator, iar `user_tls_size` returnează dimensiunea curentă ocupată de flux; după descărcare, valoarea este 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` și `ktls_key_of_raw` expun conversia dintre versiunea rustls, setul de cifre și cheile de trafic către reprezentarea kTLS; acestea sunt utilizate doar la construirea parametrilor de instalare pe partea de driver.

După configurarea `alpn_protocols` în configurația rustls, rezultatul negociării poate fi interogat la finalizarea handshaking-ului:

```rust
let proto = tls.alpn_protocol();
```

## Despărțirea citirii/scrierii

După finalizarea handshaking-ului, `TlsStream` poate fi despărțit în două jumătăți, citirea și scrierea putând avansa independent:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` acceptă doar un `FnOnce(S) -> (R, W)`, astfel stratul TLS nu depinde de tipul specific de soclu, orice closure care poate despărți transportul fiind valid.

Cele două jumătăți partajă starea TLS și lock-urile unice pe ambele direcții: citirea cifrului ocupă doar lock-ul de citire, trimiterea înregistrării ocupă doar lock-ul de scriere, iar când un capăt așteaptă rețeaua, celălalt poate trimite. Fiecare jumătate oferă `is_ktls_offloaded`, `user_tls_size` și `alpn_protocol`. ALPN-ul post-despărțire este răspuns printr-un cache de un octet; protocoalele în afara `h2` și `http/1.1` sunt raportate doar de `TlsStream` înainte de despărțire.

Următorul exemplu complet și executabil corespunde lui `examples/tls_echo.rs`:

```rust
//! Echoează o încărcătură utilă printr-un listener TLS și un client TLS.
//!
//! Programul rulează pe un backend de memorie determinist: certificatul este generat în interiorul procesului, iar handshake-ul de ambele părți este avansat prin polling de un executor pe un singur nucleu,
//! astfel încât lungimea încărcăturii afișate este aceeași pe orice platformă.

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

/// Numele de server inclus în certificatul autosesat.
const SERVER_NAME: &str = "localhost";

/// Numărul de octeți trimiși de client și așteptați înapoi.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Configurează clientul și serverul pentru a utiliza același certificat autosesat.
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
    // Serverul acceptă o conexiune, citește o încărcătură utilă și o returnează intactă.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Clientul se închide primul; până atunci, datele echoate rămân lizibile.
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

    // Notificarea de închidere a clientului încheie citirea pe partea de server; serverul, înainte de închiderea transportului,
    // trimite propria notificare de închidere.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detalii privind evaluarea performanței

${ ./bench/detail.md }
