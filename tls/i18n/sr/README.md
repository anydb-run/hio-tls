# hio_tls

TLS sloj biblioteke hio. Direktno pokreće bezbafernou mašinu stanja biblioteke [rustls](https://docs.rs/rustls), radi na bilo kom toku koji realizuje `AsyncReadRentVec + AsyncWriteRentVec` i više ne zaдржава stalnih 16 KB prima/slaba bafera po vezi.

Šifrtекst se čita u blok buferskog bazena i na licu mesta se preda rustls-u za obradu; dešifrovani običan tekst se direktno upisuje u bufer pozivaoca; čim se blok iscrpi, odmah se vraća u bazen. Praza keep-alive veza ne zauzima nijedan blok bufera; mašina stanja u korisničkom prostoru iznosi oko 1,2 KB.

Funkcija nije podrazumevano uključena. Nakon uključivanja `ktls`-a na Linux-u, čim se rukovanje završi, primni i slanje kљuči se predate jezgru: zaštita zapisa prelazi u soket, TLS memorija u korisničkom režimu pada na 0, a predavači bez kopiranja poput `send_file` mogu direktno da rade na već šifrovanoj vezi. `ktls_compiled()` u vreme kompilovanja prijavljuje da li trenutna izgradnja poseduje tu mogućnost, bez ispitivanja jezgra.

## Procena performansi

${ ./bench.md }

## Osnovne karakteristike

- Nebuferisana mašina stanja: veza zadržava samo stanje i tabelu ključeva rustls-a, bez rastaćeg dvostrukog bufera zapisa.
- Nula zauzimanja u praznom hodu: prozor šifrtекsta (`rx_buf`) i privremeni običan tekst (`PlainBuf`) su dva nezavisna bloka koji se dodeljuju po potrebi; kada se isprazne ili budu slobodni, odmah se vraćaju u `BufPool`, a `live_block_cnt` se vraća na 0; prozor šifrtекsta raste po potrebi od 4 KB.
- Струјно читање и писање на нивоу записа: при сваком читању обрађује се по један запис; при писању великог бафера подаци се аутоматски деле на више записа и у оквиру једног позива пакетно шаљу у величини до 64 KB; пакетовани шифровани текст се као један блок из пула испише једним позивом `write_all`, док се преостали нешифровани подаци из малог бафера привремено чувају до следећег читања; када се и прозор за привремено чување напуни, већ дешифровани записи у rustls-у такође остају за следеће читање и не чекају на преношење.
- Čisto polu-zatvaranje: `shutdown` u korisničkom prostoru prvo šalje `close_notify`, zatim zatvara donji sloj u smeru pisanja; nakon što strana zatvori, čitanje vraća 0, a prekid vraća `UnexpectedEof`。
- Prebacivanje na jezgro: kada je funkcija `ktls` uključena, prenosni `AsKtlsFd` prijavljuje `ktls_supported()` i sirov deskrriptor; kad se rukovanje završi i nema preostalih podataka, kљučevi se predaću drajverskoj funkciji `install_ktls`, koja instalira kTLS. Ako prenos ili jezgro ne podržavaju, rad se neprimetno nastavlja u korisničkom režimu. Ovaj crate ne zavisi direktno od `hio_linux_sys`.
- Transparentno prolaženje i nula spregnutosti: `TlsStream` prosleđuje `AsDriverSock`, pa se `hio_fs::send_file` može direktno koristiti za pisanje na TLS tok; ovaj crate nije direktno spregnut sa funkcijom neaktivnog grupnog slušanя, pa pozivalac u neaktivnosti može putem `into_parts` / `from_parts` da preuzme osnovni `TcpStream` i `TlsState` i prepusti ih upravljanju `hio_tcp::idle::IdleTcpSet`.
- ALPN pregovaranje: `alpn_protocol` vraća aplikacioni protokol izabran u rukovanju; u kompaktnom skladištu od 16 bajtova inline se čuvaju uobičajeni i sopstveni protokoli dužine do 14 bajtova, preduge protokole automatski vraća u štedljivu kutiju, a `TlsStream`, `TlsSplit` i `TlsState` ostaju u potpunosti sačuvani i nakon prebacivanja na jezgro.
- Očuvanje tačnosti grešaka: `TlsError::Io` direktno nosi `hio_trait::IoError`; vrsta greške i originalni kod sa nižeg sloja ne gube se pri mapiranju na `io::Error`, a konverzija ne alocira.
- Pun duplex rasklop: `into_split_with` prema zatvaraču koji zadaje pozivalac razdvaja vezu na `TlsReadHalf` i `TlsWriteHalf`; oba se de-referenciraju na `TlsSplit<R, W>`, dele isti TLS status, svaki pravac ima jednu brvu za jedno jezgro, čitanje i pisanje mogu istovremeno da napreduju. `TlsSplit` pruža `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`.

## Semantika nakon prenosa na jezgro

Nakon što se zaštita zapisa preda jezgru, korisnički prostor ne dekoduje nijedan TLS zapis, zbog čega nastaju tri razlike:

- Linux kTLS putanja prepoznaje i troši TLS `close_notify` alarm od 2 bajta, uredno konverguje `EIO` nastao normalnim zatvaranjem na drugom kraju u EOF `Ok(0)` i zadržava ostale stvarne `EIO`; ostale neobrađene kontrolne zapise (npr. TLS 1.3 `NewSessionTicket`) i dalje izlaže putem `EIO`; server nakon prebacivanja na jezgro, ako drugi kraj čita običnim `recv`/`read`, treba da podesi `send_tls13_tickets = 0`.
- Jezgro ne može aktivno da pošalje `close_notify`; `shutdown` nakon prenosa radi samo TCP polu-zatvaranje.
- KeyUpdate i keš sесиjskih kartica oslobađaju se zajedno sa mašinom stanja u korisničkom režimu. Jezgro dešifruje zapise, `KeyUpdate` i `NewSessionTicket` se ne vraćaju u korisnički režim, a kTLS nema interfejs za instaliranje novih kљučeva, pa veza nakon prebacivanja na jezgro ne prati `KeyUpdate` niti granicu poverljivosti šifrarnog sklopa; dugotrajne veze moraju same da se ponovo izgrade pre dostizanja granice ili da ostanu u TLS-u u korisničkom režimu.

## Raspored datoteka

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` i `KtlsState`. Po odgovornosti podeljeno na `connector.rs` (ulazne tačke za klijenta i server), `state.rs` (mašina stanja i prozor zapisa), `record/` (šifrovanje i dešifrovanje zapisa: `mod.rs` raspoređuje, `decrypt.rs` dešifruje, `encrypt.rs` šifrira), `drive.rs` (pokretanje prenosa), `rw.rs` (prenos čitanja i pisanja), `handshake.rs` (rukovanje, osvežavanje i zatvaranje), `split.rs` (`TlsSplit` i polovine za čitanje/pisanje), `sni.rs` (inkrementalno otkrivanje ClientHello SNI i rešera za sečenje), `ktls.rs` (prebacivanje na jezgro), `idle.rs` (`TlsState` i tačke za rastavljanje/sastavljanje).
- `src/ktls.rs`: čisto Rust pretvaranje kљučeva saobraćajnih u `KtlsKey`; otkrivanje prebacivanja i instaliranje na soket pripadaju ugovoru o prenosu `AsKtlsFd`, ovaj crate ne imenuje platformsku pakete.
- `src/error.rs`: `TlsError` i mapiranje na `io::Error`; varijanta `Io` u celini čuva `hio_trait::IoError`.
- `examples/tls_echo.rs`: potpuna demonstracija rukovanja, eha i zatvaranja; `examples/sni_resolver.rs` demonstrira rukovanje čiju konfiguraciju obezbeđuje pozivni povratnik za rešavanje SNI.

## Upotreba i interfejsi

Klijent koristi `TlsConnector::connect`, server koristi `TlsAcceptor::accept`. Oba primaju bilo koji tok koji realizuje `TlsIo`, oba se mogu klonirati; `Rc<BufPool>` predan pri konstruisanju obezbeđuje prozor za svaki tok i deli isti set reciklaže na 1 Hz sa centralnim baferima.

`TlsIo` u standardnoj izgradnji ekvivalentan je `AsyncReadRentVec + AsyncWriteRentVec`; na Linux-u, kada je `ktls` uključen, zahteva i `AsKtlsFd`. `TlsStream::get_ref` pozajmljuje pristup osnovnom prenosnom sloju.

Када се сертификат мења у зависности од SNI-ја, користи се `TlsAcceptor::accept_with_resolver`. Он чита први ClientHello у пул блок, чека повратни позив за резолуцију коришћењем имена домаћина које је доставио клијент, а затим исти блок предаје руковању, тако да се шифровани подаци не читају поново. Када повратни позив врати `None`, веза се прекида грешком `TlsError::NoCertificate`.

Следећи пример одговара датотеци `examples/sni_resolver.rs`:

```rust
//! Резолуција серверске конфигурације из SNI-ја једне симулиране TLS везе.
//!
//! Сертификати се генеришу унутар процеса, а резолуционарни повратни позив може да види име домаћина које је доставио клијент; након што сервер прочита један терет,
//! веза се затвара. Цео процес се одвија на детерминистичком меморијском позадинском систему.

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

/// Име сервера које носи самопотписани сертификат.
const SERVER_NAME: &str = "tenant.example.com";

/// Бајтови које шаље клијент.
const PAYLOAD: &[u8] = b"ping";

/// Конфигурације клијента и сервера за изградњу истог самопотписаног сертификата.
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

`parse_client_hello_sni` излаже исти парсер на бази сечења за поновну употребу у `CRYPTO` току QUIC-а: прима тело руковања ClientHello-а (без једнобајтног типа и тробајтне дужине) и чита прво DNS име.

Стратегија кеширања лежи на одговорности позивалаца; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) на основу овог хука обезбеђује кеширање сертификата за једно језгро.

Da bi se uključio prenos na jezgro, prvo uključite ekstrakciju ključeva, zatim u Linux build-u uključite `ktls` karakteristiku:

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

## Стање искључења у језгру

`TlsStream::ktls_state()` показује до које фазе је стигла ова веза; `is_ktls_offloaded()` је еквивалентно изразу `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: и даље се користи TLS у корисничком режиму — у изградњи нема `ktls`, пренос не може да добије сирови дескриптор, језгро нема модул `tls`, или корисничка стајна машина још увек држи неискоришћене записе;
- `CipherUnsupported`: за договорени шифарни пакет не постоји формат записа у језгру, па се остаје у корисничком режиму чак и ако језгро може да искључи друге пакете;
- `Offloaded`: језгро је преузело заштиту записа, а корисничка стајна машина је ослобођена;
- `Failed`: предаја кључева је већ преузела корисничку стајну машину, али инсталација није успела; веза се од тада пријављује као `ConnectionAborted`.

`hio_trait::Cap::ktls` описује „доступност у фази компилације и детекције", док `KtlsState` описује „до које фазе је овај ток заправо стигао"; не мешајте их. `USER_TLS_SIZE` представља горњу границу у бајтовима за стајну машину корисничке везе, а `user_tls_size` враћа тренутну заузетост тог тока; након искључења износи 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` и `ktls_key_of_raw` излаже претварање верзије rustls-а, шифарног пакета и кључева саобраћаја у kTLS представљање; користе се само приликом конструисања параметара за инсталацију на страни погонског механизма.

Nakon postavljanja `alpn_protocols` u rustls konfiguraciji, nakon handshakа možete upitati rezultat pregovora:

```rust
let proto = tls.alpn_protocol();
```

## Podela čitanja/pisanja

Nakon završavanja handshakа, `TlsStream` se može podeliti na dve polovine, da čitanje i pisanje napreduju svako zasebno:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` prihvata samo jedan `FnOnce(S) -> (R, W)`, pa TLS sloj ne zavisi od konkretnog tipa soketa – bilo koji closure koji može podeliti transport funkcioniše.

Dve polovine dele TLS stanje i jednobrojne brave po oba smera: čitanje šifrtекsta zauzima samo čitalačku bravu, slanje zapisa zauzima samo pisačku bravu, pa dok jedna strana čeka mrežu, druga može i dalje da šalje. Svaka polovina pruža `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`. ALPN nakon podelе se odgovara iz jednojbajtne keš memorije; protokoli osim `h2` i `http/1.1` izveštavaju se samo pre podelе, putem `TlsStream`.

Sledeći kompletan pokretni primer odgovara `examples/tls_echo.rs`:

```rust
//! Одражавање једног терета преко TLS слушалице и TLS клијента.
//!
//! Програм се покреће на детерминистичком меморијском позадинском систему: сертификати се генеришу унутар процеса, а руковање на оба краја покреће једнојезгарни извршилац
//! путем упитивања, па је исписана дужина терета иста на свакој платформи.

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

/// Име сервера које носи самопотписани сертификат.
const SERVER_NAME: &str = "localhost";

/// Број бајтова које клијент шаље и очекује да добије назад.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Конфигурација клијента и сервера за изградњу истог самопотписаног сертификата.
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
    // Сервер прихвата везу, чита терет и враћа га непромењено.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клијент се затвара први; пре тога ехо подаци су и даље читљиви.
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

    // Клијентово обавештење о затварању окончава читање на серверу; сервер пре затварања преноса
    // шаље сопствено обавештење о затварању.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Детаљи мерења перформанси

${ ./bench/detail.md }
