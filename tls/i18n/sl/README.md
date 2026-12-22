# hio_tls

TLS sloj knjižnice hio. Neposredno poganja nemitratno stanjsko stroko [rustls](https://docs.rs/rustls), ki deluje na poljubnem toku `AsyncReadRentVec + AsyncWriteRentVec` in za vsako povezavo več ne drži stalnih 16 KB oddajno-prejemnih pomnilniških blokov.

Šifrirani podatki se preberejo v blok predpomnilniškega skladišča in se na licu mesta predajo rustls za obdelavo; razkodirani nesifrirani podatki se neposredno zapišejo v predpomnilnik klicatelja; blok se takoj vrne v skladišče, ko se izčrpa. Neaktivne ohranjajoče povezave ne uporabljajo nobenega bloka predpomnilnika, upraviteljsko stanje pa znaša približno 1,2 KB.

Privzeto izklopljen. Ko se na Linuxu omogoči `ktls`, se oddajni in prejemni ključi takoj po zaključenem roku prevrnejo jedru: zaščita zapisov se prenese v razključevalnik, uporabniški TLS pomnilniški blok pade na 0, oddajalci brez kopiranja (npr. `send_file`) pa lahko delujejo neposredno na šifrirani povezavi. `ktls_compiled()` ob konjuciji poroča, ali zgradba to zmožnost podpira, ne preiskuje jedra.

## Meritve zmogljivosti

${ ./bench.md }

## Ključne lastnosti

- Stanje brez buferja: povezava ohranja samo stanje in tablo ključev rustls, brez rastočega dvojnega zapiskovskega buferja.
- Ničelna poraba v mirovanju: šifrirano okno (`rx_buf`) in začasni nesifrirani podatki (`PlainBuf`) sta dva neodvisna bloka, pridobljena po potrebi; ko se vsako izprazni ali je v mirovanju, se takoj vrne v `BufPool`, `live_block_cnt` pa se povrne na 0; šifrirano okno raste po potrebi od 4 KB navzgor.
- Zapisni in bralni pretok na ravni posameznih zapisov: ob vsakem branju se obdela en zapis; pri velikih predpomnilnikih se zapis samodejno razdeli na več zapisov in v enem klicu pošlje v skupini do največ 64 KB, pri čemer se zgoščeni šifrirani podatki kot ena sama bloka v bazenu zapišejo z enim klicem `write_all`, preostanek nešifriranih podatkov iz majhnega predpomnilnika pa se začasno shrani za naslednje branje; ko se tudi začasno okno napolni, se že dešifrirani zapisi v rustlsu prav tako ohranijo za naslednje branje in se namesto tega ne čakajo na prenos.
- Čisto polovično zaprtje: `shutdown` v upraviteljski poti najprej pošlje `close_notify`, nato zapre spodnjo oddajno smer; po zaprtju na drugi strani branje vrne 0, prekinjen pa poroči `UnexpectedEof`.
- Jedrno odtovarjanje: v značilnosti `ktls` prenos prek `AsKtlsFd` poroča `ktls_supported()` in goli opisnik; ko rok ni dokončan in ni preostalih podatkov, se ključi prevrnejo v gonilnik prek `install_ktls`, ki namesti kTLS. Če prenos ali jedro ne podpirata, se prozorno ostane v uporabniškem prostoru. Ta knjižnica se ne nanaša neposredno na `hio_linux_sys`.
- Prozoren prenos in ničelna povezava: `TlsStream` nadaljuje `AsDriverSock`, `hio_fs::send_file` pa lahko neposredno piše na TLS tok; ta knjižnica se ne nanaša neposredno na značilnost praznega množičnega poslušanja, klicev pa lahko med praznim časom prek `into_parts` / `from_parts` pridobijo spodnji `TcpStream` in `TlsState` ter ju predložijo `hio_tcp::idle::IdleTcpSet` za upravljanje.
- ALPN pogajanje: `alpn_protocol` vrne izbrano aplikacijsko protokolo med rokom; 16-bajtno kompaktno shranjevanje vgrajeno navadi protokole in prilagojene protokole s krajino do 14 bajtov, daljši protokoli pa se samodejno umaknejo v shranjevanje v tanem okviru; `TlsStream`, `TlsSplit` in `TlsState` po jedrnem odtovarjanju ostanejo v celoti ohranjeni.
- Verodostojnost napak: `TlsError::Io` neposredno nosi `hio_trait::IoError`, vrsta spodnje napake in izvirni kod pri preslikavi v `io::Error` se ne izgubita, pretvorba ne razdeli pomnilnika.
- Polni dvolosni razcepanje: `into_split_with` po zaprtju, ki ga ponudi klicatelj, razcepi povezavo na `TlsReadHalf` in `TlsWriteHalf`; oboje se skliceta na `TlsSplit<R, W>`, delita isto TLS stanje, vsaka smer ima enoredno vratilo, branje in pisanje pa lahko napredata hkrati. `TlsSplit` ponuja `is_ktls_offloaded`, `user_tls_size` in `alpn_protocol`.

## Semantika po prenosu na jedro

Po predaji zaščite zapiskov jedru upraviteljski način ne razlaga več nobenega TLS zapiska, kar povzroča tri razlike:

- Pote Linux kTLS prepozna in porabi 2-bajtni TLS `close_notify` alarm, `EIO`, ki nastane pri normalnem zaprtju od odpreme, se čisto konvergira v EOF `Ok(0)`, ostali resnični `EIO` pa se ohranijo; ostali nepredelani krmilni zapisi (npr. TLS 1.3 `NewSessionTicket`) še vedno izstopajo prek `EIO`, odovorjeni strežnik, kjer odprema ber z navadnim `recv`/`read`, naj nastavi `send_tls13_tickets = 0`.
- Jedro ne more samostojno izдати `close_notify`; `shutdown` po prenosu opravi samo polovično zaprtje TCP.
- `KeyUpdate` in keš sejnih vozovnic se s uporabniško stanjsko stroko skupaj sprostita. Jedro razšifriruje zapise, `KeyUpdate` in `NewSessionTicket` se ne vrneta v uporabniški prostor, kTLS pa nima vmesnika za namestitev novih ključev, zato odovorjene povezave ne sledijo `KeyUpdate` in ne ujemajo z zgornjo mejo skrivnostnosti kriptografskega nabora; dolgoročne povezave morajo pred dosegom meje ponovno ustvariti ali pa ostati v uporabniškem TLS.

## Postavitev datotek

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` in `KtlsState`. Po dolžnostih razdeljen v `connector.rs` (vhoda za stransko in strežniško stran), `state.rs` (stanjska stroka in zapisno okno), `record/` (kriptografska obdelava zapisov: `mod.rs` razdeljevanje, `decrypt.rs` razšifriranje, `encrypt.rs` šifriranje), `drive.rs` (prevozni gonilnik), `rw.rs` (branje in pisanje prevoza), `handshake.rs` (rok, osvežitev in zaprtje), `split.rs` (`TlsSplit` in prejemni/oddajni polovi), `sni.rs` (inkrementalno snuffanje SNI v ClientHello in razlaga rezin), `ktls.rs` (jedrno odtovarjanje), `idle.rs` (`TlsState` in vhoda za razstavljanje/skladnjanje).
- `src/ktls.rs`: čisto Rust pretvorba prometnih ključev v `KtlsKey`; preiskovanje odtovarjanja in namestitev razključevalnika spadajo v pogodbo prevoza `AsKtlsFd`, ta knjižnica ne poimenuje platformnih paketov.
- `src/error.rs`: `TlsError` in preslikava v `io::Error`; varianta `Io` nespremenljivo hrani `hio_trait::IoError`.
- `examples/tls_echo.rs`: celotna ponazoritev roka, ponavljanja in zaprtja; `examples/sni_resolver.rs` ponazoruje rok, kjer konfiguracijo ponudi povratni klic za reševanje SNI.

## Uporaba in vmesniki

Stranska stran uporablja `TlsConnector::connect`, strežniška stran pa `TlsAcceptor::accept`. Oba sprejeta poljubni tok, ki ustreza `TlsIo`, in se lahko kopirata; pri gradnji podan `Rc<BufPool>` zagotavlja okno za vsak tok in deli isti mehanizem 1 Hz povrnitve s središčno pomnilniškim blokom.

`TlsIo` v navadni zgradbi ustreza `AsyncReadRentVec + AsyncWriteRentVec`; na Linuxu z omogočenim `ktls` zahteva tudi `AsKtlsFd`. `TlsStream::get_ref` izposodi spodnji prevoz.

Ko se potrdilo spreminja glede na SNI, uporabite `TlsAcceptor::accept_with_resolver`. Ta funkcija prebere prvi ClientHello v blok iz skladišča, z gostim imenom, ki ga je posredoval odjemalec, čaka na povratni klic razreševanja, nato pa isti blok preda ročajanju, zato šifriranih podatkov ne prebere ponovno. Če povratni klic vrne `None`, se povezava prekine z `TlsError::NoCertificate`.

Naslednji primer ustreza datoteki `examples/sni_resolver.rs`:

```rust
//! Iz SNI-ja simulirane TLS povezave razreši konfiguracijo strežnika.
//!
//! Potrdilo se ustvari znotraj procesa, povratni klic razreševanja pa lahko vidi gostoto ime, ki ga je posredoval odjemalec; strežnik nato prebere eno samo koristno obremenitev
//! in zapre povezavo. Celoten potek poteka na determinističnem pomnilniškem zaledju.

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

/// Ime strežnika, ki ga vsebuje samopodpisano potrdilo.
const SERVER_NAME: &str = "tenant.example.com";

/// Baite, ki jih pošlje odjemalec.
const PAYLOAD: &[u8] = b"ping";

/// Konfiguraciji odjemalca in strežnika za izdelavo istega samopodpisanega potrdila.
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

`parse_client_hello_sni` izpostavlja isti razčlenjevalnik rezin, ki ga lahko ponovno uporabi tok `CRYPTO` v protokolu QUIC: sprejme ročajno telo ClientHello (brez enobajtnega tipa in trobajtne dolžine) in iz njega prebere prvo ime DNS.

Za strategijo predpomnjenja je odgovoren klicatelj; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) na podlagi te vtičnice zagotavlja predpomnjenje potrdil za eno jedro.

Za omogočitev prenosu na jedro najprej omogočite izvoz ključev, nato pa v Linux gradnji omogočite funkcijo `ktls`:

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

## Stanje razbremenitve jedra

`TlsStream::ktls_state()` pokaže, do katere faze je prišla ta povezava; `is_ktls_offloaded()` je enakovreden izrazu `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: trenutno se še vedno uporablja TLS v uporabniškem načinu — v gradnji ni `ktls`, prenos ne more pridobiti surovega deskriptorja, jedro nima modula `tls` ali pa uporabniški stroj stanj še vedno hrani neposlane zapise;
- `CipherUnsupported`: izbrani šifrirni komplet nima oblike zapisa za jedro, zato se povezava kljub temu, da bi jedro lahko razbremenilo druge komplete, ohrani v uporabniškem načinu;
- `Offloaded`: jedro prevzame zaščito zapisov, uporabniški stroj stanj pa je že sproščen;
- `Failed`: prenos ključev je že odvzel uporabniški stroj stanj, vendar namestitev ni uspela, zato se povezava od zdaj naprej konča z napako `ConnectionAborted`.

`hio_trait::Cap::ktls` opisuje »razpoložljivost med kompilacijo in zaznavanjem«, `KtlsState` pa »fazo, do katere je ta tok dejansko prišel«; obojega ne smete mešati. `USER_TLS_SIZE` je zgornja meja v bajtih za stanje uporabniškega TLS stroja, `user_tls_size` pa vrača trenutno porabo tega toka; po razbremenitvi je vrednost 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` in `ktls_key_of_raw` izpostavljajo pretvorbe različice rustls, šifirnega kompleta in ključev prometa v predstavo kTLS; uporabljajo se samo pri izdelavi parametrov namestitve na strani gonilnika.

Po nastavitvi `alpn_protocols` v konfiguraciji rustls lahko ob koncu izmenjave roke povprašate po rezultatu dogovarjanja:

```rust
let proto = tls.alpn_protocol();
```

## Razdelitev branja in pisanja

Po zaključku izmenjave roke lahko `TlsStream` razdelimo na polovici, da branje in pisanje napredujeta samostojno:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` sprejme le eno `FnOnce(S) -> (R, W)`, zato TLS plast ni odvisna od specifične vrste vtiča; ustreza katera koli zaprta funkcija, ki razdeli prenos.

Obe polovici delita TLS stanje in jedrska zaklepa za obe smeri: branje šifriranih podatkov zasede le bralni zaklep, oddajanje zapiskov le pisalni zaklep, zato lahko, ko ena konca čaka na omrežje, druga še vedno oddaja. Vsaka polovica ponuja `is_ktls_offloaded`, `user_tls_size` in `alpn_protocol`. ALPN po razdelitvi odgovori enobajtanski predpomnilnik; protokoli, ki niso `h2` ali `http/1.1`, se pred razdelitvijo poročajo le prek `TlsStream`.

Spodaj je celotna izvedljiva ponazoritev, ki ustreza `examples/tls_echo.rs`:

```rust
//! Z TLS-slušalko in TLS-odjemalcem odmeva eno koristno obremenitev.
//!
//! Program deluje na determinističnem pomnilniškem zaledju: potrdilo se ustvari znotraj procesa, ročanje na obeh straneh pa izvaja enojedrski izvrševalnik
//! ki ga periodično napreduje, zato je dolžina odmevanih podatkov na vseh platformah enaka.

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

/// Ime strežnika, ki ga vsebuje samopodpisano potrdilo.
const SERVER_NAME: &str = "localhost";

/// Število bajtov, ki jih odjemalec pošlje in jih pričakuje nazaj.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfiguraciji odjemalca in strežnika za izdelavo istega samopodpisanega potrdila.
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
    // Strežnik sprejme povezavo, prebere eno koristno obremenitev in jo v nespremenjeni obliki vrne.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Odjemalec se zapre prvi; do takrat so odmevni podatki še vedno berljivi.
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

    // Odjemalecovo obvestilo o zaprtju konča branje na strani strežnika; strežnik pa pred koncem prenosa
    // pošlje lastno obvestilo o zaprtju.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Podrobnosti ocenjevanja zmogljivosti

${ ./bench/detail.md }
