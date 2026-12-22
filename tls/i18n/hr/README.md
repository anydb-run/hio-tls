# hio_tls

TLS sloj hio-a. Izravno pokreće automat bez međuspremnika biblioteke [rustls](https://docs.rs/rustls) na bilo kojoj `AsyncReadRentVec + AsyncWriteRentVec` struji, bez stalnih 16 KB primoposlatnih međuspremnika po spoju.

Cifrovani podaci se učitavaju u blok iz bazena bufera, a zatim se in-place predaju rustls-u za obradu; dešifrovani otvoreni tekst se izravno upisuje u bufer pozvajućeg. Blok se čim se potroši odmah vraća u bazen. Neaktivna vezanja za održavanje veze ne zauzimaju ni jedan blok bufera; korisnički automat stanja zauzima oko 1,2 KB.

Funkcija po zadani nije aktivna. Nakon aktiviranja `ktls` na Linuxu, čim se dovrši ručnjak, ključevi za primanje i slanje predaju se jezgri: zaštita zapisa premješta se u soket, TLS memorija u korisničkom prostoru pada na 0, a slalci bez kopiranja poput `send_file` mogu izravno djelovati na enkripani spoj. `ktls_compiled()` u fazi kompilacije javlja postoji li ta sposobnost u trenutnoj izgradnji, ne ispituje jezgru.

## Procjena performansi

${ ./bench.md }

## Glavne značajke

- Neubuferski automat stanja: veza zadržava samo stanje i tablicu ključeva rustls-a, bez rastezljivog dvostrukog zapisa u bufferu.
- Nulta zauzetost u mirovanju: prozor cifrovanog teksta (`rx_buf`) i privremeni otvoreni tekst (`PlainBuf`) su dva nezavisna bloka po zahtjevu; svaki se odmah vraća u `BufPool` kad se isprazni ili kad je neaktivan, `live_block_cnt` se vraća na 0; prozor cifrovanog teksta raste po zahtjevu od 4 KB.
- Stručno čitanje i pisanje u strujanju na razini zapisa: pri svakom čitanju obrađuje se jedan zapis, a pisanje s velikim međuspremnikom automatski se dijeli na više zapisa te se u jednom pozivu grupirano šalje najviše 64 KB. Grupirani šifrirani tekst piše se kao jedan blok iz spremišta jedinim pozivom `write_all`, dok se preostali nešifrirani tekst iz malog međuspremnika privremeno sprema za sljedeće čitanje. Kada se i prozor privremenog spremanja napuni, rustls također ostavlja već dešifrirane zapise za sljedeće čitanje i ne prelazi na čekanje prijenosa.
- Čisto poluzatvaranje: `shutdown` na korisničkoj putanji prvo šalje `close_notify`, zatim zatvara donji sloj za pisanje; nakon što druga strana zatvori, čitanje vraća 0, a presjek rezultira u `UnexpectedEof`.
- Uklonjenje na jezgru: pod funkcijom `ktls` prijevozni `AsKtlsFd` javlja `ktls_supported()` i sirovi deskriptor; kada se ručnjak dovrši i nema preostalih podataka, ključevi se predaju pokretaču `install_ktls` koji instalira kTLS. Ako prijevoz ili jezgra ne podržavaju, beznaštrano ostaje u korisničkom prostoru. Ovaj crate ne izravno ovisuje o `hio_linux_sys`.
- Prozirno proslijeđivanje i nula spregnutosti: `TlsStream` proslijeđuje `AsDriverSock`, `hio_fs::send_file` može izravno pisati na TLS struju; ovaj crate nije izravno spregnut s funkcijom praznog grupnog posmatranja, pozivatelj u praznom stanju može putem `into_parts` / `from_parts` dohvatiti donji `TcpStream` i `TlsState` i prepustiti ih na skrb `hio_tcp::idle::IdleTcpSet`.
- ALPN pregovaranje: `alpn_protocol` vraća aplikacijski protokol odabrani u ručnjaku; 16-bajtno kompaktno pohranište ugrađuje uobičajene i prilagođene protokole od 14 bajta ili manje, predugački protokoli automatski se vraćaju na pohranište tankog okvira; `TlsStream`, `TlsSplit` i `TlsState` u potpunosti se zadržavaju i nakon uklanjanja na jezgru.
- Vjernost pogrešaka: `TlsError::Io` izravno nosi `hio_trait::IoError`; vrsta donje pogreške i izvorni kod ne gube se pri preslikavanju u `io::Error`; preslikavanje ne alocira.
- Rastav potpuno duplosmjernog: `into_split_with` prema zatvaranju koje pruži pozivatelj dijeli spoj u `TlsReadHalf` i `TlsWriteHalf`; obojica se referenciraju na `TlsSplit<R, W>`, dijele isto TLS stanje, svaki smjer ima jednu brave za jednu jezgru, čitanje i pisanje mogu se istovremeno napredovati. `TlsSplit` pruža `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`.

## Semantika nakon prijenosa u jezgru

Nakon što zaštita zapisa prijeđe u jezgru, korisnička razina više ne dekodira nijedan TLS zapis, čime nastaju tri razlike:

- Linux kTLS putanja prepoznaje i troši 2-bajtni TLS `close_notify` alarm; `EIO` nastao normalnim zatvaranjem od suprotnog kraja uredno se konvergira u EOF `Ok(0)`, a ostali stvarni `EIO` se zadržavaju; ostale nepobrađene kontrolne zapise (npr. TLS 1.3 `NewSessionTicket`) i dalje se izlažu putem `EIO`; nakon uklanjanja na jezgru, ako suprotni kraj koristi običan `recv`/`read` za čitanje, treba postaviti `send_tls13_tickets = 0`.
- Jezgra ne može proaktivno emitirati `close_notify`; `shutdown` nakon prijenosa obavlja samo TCP poluzatvaranje.
- `KeyUpdate` i keš kartica sesije otpuštaju se zajedno s automatima korisničkog stanja. Jezgra dešifriruje zapise, `KeyUpdate` i `NewSessionTicket` ne vraćaju se u korisnički prostor, a kTLS nema sučelje za instaliranje novih ključeva, stoga spojevi nakon uklanjanja ne prate `KeyUpdate` ni vrh tajnosti šifrirnog seta; dugotrajni spojevi treba izgraditi ponovno prije nego dosegne vrh ili ih zadržati u korisničkom TLS-u.

## Raspored datoteka

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` i `KtlsState`. Podijeljeno po odgovornosti u `connector.rs` (ulazne točke klijenta i poslužbenika), `state.rs` (automat i prozor zapisa), `record/` (šifriranje i dešifriranje zapisa: `mod.rs` raspodjela, `decrypt.rs` dešifriranje, `encrypt.rs` šifriranje), `drive.rs` (pokretanje prijevoza), `rw.rs` (prijevoz čitanja i pisanja), `handshake.rs` (ručnjak, osvježavanje i zatvaranje), `split.rs` (`TlsSplit` i polovine za čitanje i pisanje), `sni.rs` (inkrementalno čaškanje SNI u `ClientHello` i parser rezova), `ktls.rs` (uklanjanje na jezgru), `idle.rs` (`TlsState` i ulazne točke za rastav i sastav).
- `src/ktls.rs`: čista Rust pretvorba prometnih ključeva u `KtlsKey`; detekcija uklanjanja i instalacija soketa pripadaju ugovoru prijevoza `AsKtlsFd`, ovaj crate ne imenuje platformski paket.
- `src/error.rs`: `TlsError` i preslikavanje u `io::Error`; varijanta `Io` čuva `hio_trait::IoError` nepromijenjen.
- `examples/tls_echo.rs`: potpuna demonstracija ručnjaka, eha i zatvaranja; `examples/sni_resolver.rs` demonstrira ručnjak kod kojeg postavljanje pruža SNI parser putem povratne funkcije.

## Korištenje i sučelje

Klijent koristi `TlsConnector::connect`, poslužbenik `TlsAcceptor::accept`. Obojica primaju bilo koju struju koja implementira `TlsIo`, oba se mogu kopirati; `Rc<BufPool>` proslijeđen pri izgradnji pruža prozor za svaku struju i dijeli isti povratak na 1 Hz s centralnim međuspremnikom.

`TlsIo` u običnoj izgradnji ekvivalentan je `AsyncReadRentVec + AsyncWriteRentVec`; na Linuxu uz aktiviranu funkciju `ktls` dodatno zahtijeva `AsKtlsFd`. `TlsStream::get_ref` posuđuje donji prijevoz.

Kada se certifikat mijenja ovisno o SNI-ju, upotrijebite `TlsAcceptor::accept_with_resolver`. Ona prvi ClientHello čita u blok iz spremišta, čeka povratni poziv za rješavanje s imenom domene koje je klijent naveo, a zatim isti blok proslijeđuje rukovanju, pa se šifrirani podaci ne čitaju ponovno. Ako povratni poziv vrati `None`, veza se prekida s `TlsError::NoCertificate`.

Sljedeći primjer odgovara datoteci `examples/sni_resolver.rs`:

```rust
//! Iz SNI-ja simulirane TLS veze rješava se konfiguracija poslužitelja.
//!
//! Certifikat se generira unutar procesa, a povratni poziv za rješavanje može vidjeti ime domene koje je naveo klijent; nakon što poslužitelj pročita jedan teret,
//! prekida vezu. Cijeli se postupak izvodi na determinističkom memorijskom pozadinskom sustavu.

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

/// Ime poslužitelja koje nosi samopotpisani certifikat.
const SERVER_NAME: &str = "tenant.example.com";

/// Bajtovi koje šalje klijent.
const PAYLOAD: &[u8] = b"ping";

/// Konfiguracije klijenta i poslužitelja za izradu istog samopotpisanog certifikata.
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

`parse_client_hello_sni` izlaže isti parser presjeka koji QUIC-ov tok `CRYPTO` može ponovno upotrijebiti: prima tijelo rukovanja ClientHelloa (bez bajta tipa i triju bajtova duljine) te iz njega čita prvo DNS ime.

O strategiji predmemoriranja odlučuje pozivatelj, a [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) na temelju ove kuke pruža predmemoriju certifikata za jednu jezgru.

Za uključivanje prijenosa u jezgru, prvo omogući izdvajanje ključeva, zatim u Linux izgradnji uključi značajku `ktls`:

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

## Stanje rasteretenja jezgrom

`TlsStream::ktls_state()` pokazuje do koje je faze stigla ova veza, a `is_ktls_offloaded()` ekvivalentan je izrazu `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: trenutačno se još uvijek koristi TLS u korisničkom načinu — u kompilaciji nema `ktls`, prijenos ne može dobiti sirovi deskriptor, jezgro nema modul `tls` ili korisnička stanja još zadržavaju zapise koji se nisu ispražnili;
- `CipherUnsupported`: dogovoreni paket kriptografskih alata nema format zapisa u jezgru, pa se veza ostaje u korisničkom načinu čak i ako jezgro može rasteretiti druge pakete;
- `Offloaded`: jezgro je preuzelo zaštitu zapisa, a korisnička stanja su već oslobođena;
- `Failed`: prijenos ključeva već je preuzeo korisnička stanja, ali je instalacija završila neuspjehom, pa se veza od tada prijavljuje kao `ConnectionAborted`.

`hio_trait::Cap::ktls` opisuje „što je dostupno tijekom kompilacije i otkrivanja", dok `KtlsState` opisuje „do koje je faze ovaj tok stvarno stigao"; ne miješajte ta dva pojma. `USER_TLS_SIZE` predstavlja gornju granicu broja bajtova korisničkog stanja veze, a `user_tls_size` vraća trenutačnu zauzetost tog toka; nakon rasteretenja iznosi 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` i `ktls_key_of_raw` izlažu pretvorbe rustlsove verzije, paketa kriptografskih alata i ključeva prometa u kTLS-ove reprezentacije; koriste se samo pri izradi parametara instalacije na strani upravljača.

Nakon postavljanja `alpn_protocols` u rustls konfiguraciji, nakon završetka rukovanja može se upitati o rezultatima pregovaranja:

```rust
let proto = tls.alpn_protocol();
```

## Razdvajanje čitanja i pisanja

Nakon rukovanja `TlsStream` se može podijeliti na dva dijela, omogućujući da čitanje i pisanje napreduju zasebno:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` prihvaća samo jedan `FnOnce(S) -> (R, W)`, stoga TLS sloj ne ovisi o konkretnom tipu utičnice; bilo koji zatvarač koji može podijeliti prijenos je prihvatljiv.

Oba dijela dijele TLS stanje i jednobrojne kocke za oba smjera: čitanje cifrovanog teksta zauzima samo čitačku kocku, slanje zapisa zauzima samo pisačku kocku; dok jedna strana čeka mrežu, druga može i dalje slati. Svaki dio osigurava `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`. ALPN nakon razdvajanja odgovara jednoznakovni keš; protokoli osim `h2` i `http/1.1` izvijestavaju se isključivo preko `TlsStream` prije razdvajanja.

Sljedeći potpuno pokretan primjerak odgovara `examples/tls_echo.rs`:

```rust
//! Putem TLS poslušnika i TLS klijenta odražava se jedan teret.
//!
//! Program se izvodi na determinističkom memorijskom pozadinskom sustavu: certifikat se generira unutar procesa, a rukovanje na oba kraja provodi izvršavač s jednim jezgrom
//! periodičnim upitima, pa je duljina odraženog tereta na svim platformama jednaka.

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

/// Ime poslužitelja koje nosi samopotpisani certifikat.
const SERVER_NAME: &str = "localhost";

/// Broj bajtova koje klijent šalje i očekuje da mu budu vraćeni.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfiguracije klijenta i poslužitelja za izradu istog samopotpisanog certifikata.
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
    // Poslužitelj prima jednu vezu, čita jedan teret i vraća ga nepromijenjen.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klijent se zatvara prvi; prije toga odraženi podaci i dalje su čitljivi.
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

    // Klijentova obavijest o zatvaranju prekida čitanje na strani poslužitelja, a poslužitelj prije završetka prijenosa
    // šalje vlastitu obavijest o zatvaranju.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detalji procjene performansi

${ ./bench/detail.md }
