# hio_tls

TLS vrstva hio. Priamo ovláda bez vyrovnávacej pamäte stavový automat [rustls](https://docs.rs/rustls) a beží na ľubovoľnom toku `AsyncReadRentVec + AsyncWriteRentVec`, čím už neudržiava pre každé pripojenie trvalo pridelené 16 KB vyrovnávacích búferov na odosielanie a prijímanie.

Šifrovaný text sa po načítaní do bloku z fondu vyrovnávacích pamätí odovzdá rustls na spracovanie priamo na mieste a dešifrovaný otvorený text sa zapisuje priamo do vyrovnávacej pamäte volajúceho; blok sa po spotrebovaní okamžite vráti do fondu. Nečinné pripojenia udržiavané pri živosti neobsadzujú žiadne bloky vyrovnávacích pamätí a stavový automat v používateľskom priestore zaberá približne 1,2 kB.

Vlastnosť nie je predvolene povolená. Po zapnutí `ktls` v systéme Linux sa kľúče na odosielanie a prijímanie hneď po dokončení dojednávania odovzdajú jadru: ochrana záznamov sa presunie do soketu, množstvo pamäte TLS v používateľskom režime klesne na 0 a odosielacie mechanizmy s nulovým kopírovaním, ako je `send_file`, môžu priamo pôsobiť na už šifrované pripojenie. `ktls_compiled()` v kompilačnej fáze hlási, či daná zostava túto schopnosť má, pričom jadro nevyšetruje.

## Testovanie výkonu

${ ./bench.md }

## Kľúčové vlastnosti

- Stavový automat bez vyrovnávacích pamätí: pripojenie uchováva iba stav a tabuľky kľúčov rustls, bez zdvojených vyrovnávacích pamätí záznamov, ktoré by mohli rásť.
- Nulové obsadenie pri nečinnosti: okno šifrovaného textu (`rx_buf`) a prechodne uložený otvorený text (`PlainBuf`) sú dva nezávislé bloky prideľované podľa potreby; po vyprázdnení alebo pri nečinnosti sa okamžite vrátia do `BufPool` a `live_block_cnt` sa vráti na 0. Okno šifrovaného textu začína na 4 kB a podľa potreby rastie.
- Záznamové streamové čítanie a zápis: Pri každom čítaní sa spracuje jeden záznam. Pri zápise s veľkým vyrovnávacím bufferom sa dáta automaticky rozdelia na viacero záznamov a v rámci jediného volania sa hromadne odošlú až do veľkosti 64 KB. Zoskupený šifrovaný text sa ako jediný blok z poolu zapíše jediným volaním `write_all`. Zvyšok nešifrovaných dát z malého bufferu sa dočasne uloží do nasledujúceho čítania; keď sa dočasné okno tiež zaplní, už dešifrované záznamy v rustls sa rovnako ponechajú na nasledujúce čítanie a systém nebude čakať na ich odoslanie.
- Korektné polovičné zatvorenie: `shutdown` v používateľskej ceste najprv odošle `close_notify` a potom zatvorí podkladový smer zápisu; po zatvorení druhou stranou vráti čítanie 0 a pri useknutí nahlási `UnexpectedEof`.
- Odľahčenie jadrom: pri vlastnosti `ktls` hlási transportný `AsKtlsFd` hodnoty `ktls_supported()` a holý deskriptor; po dokončení dojednávania a pri absencii zostatkových údajov sa kľúč odovzdá ovládačovmu `install_ktls`, ktorý nainštaluje kTLS. Ak transport alebo jadro nepodporujú, systém plynulo zostane v používateľskom režime. Tento crate nemá priamu závislosť na `hio_linux_sys`.
- Priepustnosť a nulová väzba: `TlsStream` prenáša `AsDriverSock` a `hio_fs::send_file` možno používať priamo na toku TLS; tento crate nie je priamo viazaný na vlastnosť hromadného monitorovania nečinnosti. Volajúci môže počas nečinnosti prostredníctvom `into_parts` / `from_parts` získať podkladový `TcpStream` a `TlsState` a odovzdať ich na správu do `hio_tcp::idle::IdleTcpSet`.
- Dohoda ALPN: `alpn_protocol` vráti aplikačný protokol zvolený počas dojednávania; bežné protokoly aj vlastné s dĺžkou do 14 znakov sa inline ukladajú do kompaktného 16-bajtového úložiska, zatiaľ čo dlhšie protokoly sa automaticky presúvajú do úsporného úložiska. `TlsStream`, `TlsSplit` aj `TlsState` zostanú po odľahčení jadrom plne zachované.
- Presnosť chýb: `TlsError::Io` priamo nesie `hio_trait::IoError`; typy podkladových chýb aj ich pôvodné kódy sa pri mapovaní na `io::Error` nezahodia a konverzia nealokuje pamäť.
- Dvojcestné rozdelenie: `into_split_with` podľa uzávierky poskytnutej volajúcim rozdelí pripojenie na `TlsReadHalf` a `TlsWriteHalf`; obe sa dereferencujú na `TlsSplit<R, W>`, zdieľajú rovnaký stav TLS a každý smer disponuje vlastnou jednjadrovou bránou, takže čítanie a zápis môžu prebiehať súbežne. `TlsSplit` poskytuje `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`.

## Sémantika po presunutí spracovania do jadra

Keď je ochrana záznamov zverená jadru, používateľský priestor už nespracúva žiadne záznamy TLS, čo vedie k trom rozdielom:

- Cesta Linux kTLS rozozná a spotrebuje 2-bajtovú výstražnú záznam `close_notify` TLS, pričom `EIO` vyvolané normálnym ukončením druhej strany sa čistopisne premení na EOF `Ok(0)` a ostatné skutočné `EIO` sa zachovajú; ostatné nespracované riadiace záznamy (napr. `NewSessionTicket` v TLS 1.3) sa naďalej odhaľujú prostredníctvom `EIO`. Ak server po odľahčení a druhá strana číta bežným `recv`/`read`, má nastaviť `send_tls13_tickets = 0`.
- Jadro nemôže samo odoslať `close_notify`, preto `shutdown` po presunutí spracovania do jadra vykoná iba polovičné zatvorenie TCP.
- KeyUpdate a vyrovnávacia pamäť relačných lístkov sa uvoľnia spolu so stavovým automatom v používateľskom režime. Keďže jadro dešifruje záznamy, `KeyUpdate` aj `NewSessionTicket` sa do používateľského režimu nevrátia a kTLS nemá rozhranie na inštaláciu nových kľúčov; pripojenie po odľahčení preto nenasleduje `KeyUpdate` ani nesleduje limit dôvernosti šifrovacích súborov. Dlhodobé pripojenie je nutné pred dosiahnutím tohto limitu samostatne obnoviť, prípadne ponechať v TLS v používateľskom režime.

## Usporiadanie súborov

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` a `KtlsState`. Podľa zodpovednosti rozdelené do `connector.rs` (vstupné body klienta a servera), `state.rs` (stavový automat a okno záznamov), `record/` (šifrovanie a dešifrovanie záznamov: `mod.rs` rozdeľovanie, `decrypt.rs` dešifrovanie, `encrypt.rs` šifrovanie), `drive.rs` (ovládač transportu), `rw.rs` (čítanie a zápis transportu), `handshake.rs` (dojednávanie, obnovovanie a ukončenie), `split.rs` (`TlsSplit` a polovice čítania a zápisu), `sni.rs` (prírastkové odhaľovanie ClientHello SNI a analyzátor rezných prvkov), `ktls.rs` (odľahčenie jadrom), `idle.rs` (`TlsState` a rozbaľovacie/zabaliacie body).
- `src/ktls.rs`: čistá konverzia tokových kľúčov na `KtlsKey` v Ruste; zisťovanie možnosti odľahčenia a inštalácia do soketu patria do transportnej zmluvy `AsKtlsFd`, tento crate nenazýva žiadny platformový balík.
- `src/error.rs`: `TlsError` a jeho mapovanie na `io::Error`; varianta `Io` zachováva `hio_trait::IoError` v pôvodnej podobe.
- `examples/tls_echo.rs`: kompletná ukážka dojednávania, odozvy a ukončenia; `examples/sni_resolver.rs` ukazuje dojednávanie, pri ktorom konfiguráciu poskytuje spätné volanie na základe SNI.

## Používanie a rozhranie

Klient používa `TlsConnector::connect` a server `TlsAcceptor::accept`. Oba prijímajú ľubovoľný tok implementujúci `TlsIo` a oba možno klonovať; `Rc<BufPool>` odovzdaný pri vytvorení poskytuje okno pre každý tok a zdieľa s hlavným vyrovnávacím búferom rovnaký 1 Hz mechanizmus recyklácie.

`TlsIo` je v bežnej zostave ekvivalentný `AsyncReadRentVec + AsyncWriteRentVec`; v systéme Linux s povolenou vlastnosťou `ktls` navyše vyžaduje `AsKtlsFd`. `TlsStream::get_ref` požičiava podkladový transport.

Keď sa certifikát mení spolu so SNI, použite `TlsAcceptor::accept_with_resolver`. Prečíta prvý ClientHello do zoskupenej bloky, počká na spätné volanie s výsledkom analýzy hostiteľa uvedeného klientom a potom rovnakú bloku odovzdá rukoväti, takže šifrovaný text sa neprečíta dvakrát. Ak spätné volanie vráti `None`, spojenie sa ukončí chybou `TlsError::NoCertificate`.

Nasledujúci príklad zodpovedá súboru `examples/sni_resolver.rs`:

```rust
//! Analyzuje konfiguráciu servera zo SNI simulovaného TLS spojenia.
//!
//! Certifikát sa generuje v rámci procesu; spätné volanie analýzy vidí hostiteľa uvedeného klientom, server po prečítaní jednej náložte
//! uzavrie spojenie. Celý proces prebieha na deterministickom pamäťovom backende.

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

/// Názov servera obsiahnutý v samo podpísanom certifikáte.
const SERVER_NAME: &str = "tenant.example.com";

/// Bajty odoslané klientom.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurácie klienta a servera vytvárajúce rovnaký samo podpísaný certifikát.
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

`parse_client_hello_sni` poskytuje rovnaký analyzátor na báze rezu, ktorý môžu zdieľať QUICové toky `CRYPTO`: prijme rukoväť ClientHello (bez jedného bajtu typu a troch bajtov dĺžky) a prečíta z nej prvé meno DNS.

O stratégiu vyrovnávacej pamäte sa stará volajúci; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) na tomto mieste ponúka jednojadrovú vyrovnávaciu pamäť certifikátov.

Ak chcete povoliť presun spracovania do jadra, najprv zapnite extrakciu kľúčov a potom v zostavení pre Linux povoľte funkciu `ktls`:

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

## Stavy odľahčenia jadra

`TlsStream::ktls_state()` udáva, ktorú fázu dané spojenie dosiahlo, pričom `is_ktls_offloaded()` je ekvivalentné `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: stále sa používa TLS v používateľskom režime — zostavenie neobsahuje `ktls`, prenos nedokáže získať surový deskriptor, jadro nemá modul `tls`, alebo používateľský stavový automat ešte nevyprázdnil čakajúce záznamy;
- `CipherUnsupported`: dohodnutý šifrovací súbor nemá v jadre definovaný formát záznamu, takže spojenie zostáva v používateľskom režime, aj keby jadro dokázalo odľahčiť iné súbory;
- `Offloaded`: jadro prevzalo ochranu záznamov a používateľský stavový automat bol uvoľnený;
- `Failed`: prenos kľúčov už prevzal používateľský stavový automat, no inštalácia zlyhala; spojenie sa odtiaľto hlási ako `ConnectionAborted`.

`hio_trait::Cap::ktls` opisuje „dostupnosť počas kompilácie a detekcie", zatiaľ čo `KtlsState` opisuje „ktorú fázu tento tok skutočne dosiahol"; tieto dva pojmy sa nemiešajte. `USER_TLS_SIZE` udáva hornú hranicu počtu bajtov používateľského stavového automatu a `user_tls_size` vracia aktuálne využitie daného toku; po odľahčení je hodnota 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` a `ktls_key_of_raw` poskytujú prepojenie medzi verziou rustls, šifrovacím súborom a kľúčmi prevádzky a ich reprezentáciou v kTLS; používajú sa iba pri vytváraní inštalačných parametrov na strane ovládača.

Po nastavení `alpn_protocols` v konfigurácii rustls možno ihneď po dokončení handshaku zistiť výsledok vyjednávania:

```rust
let proto = tls.alpn_protocol();
```

## Rozdelenie čítania a zápisu

Po dokončení handshaku možno `TlsStream` rozdeliť na dve polovice, aby čítanie a zápis postupovali nezávisle:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` prijíma iba jeden `FnOnce(S) -> (R, W)`, takže vrstva TLS nezávisí od konkrétneho typu socketu a možno použiť ľubovoľný uzáver, ktorý dokáže rozdeliť prenos.

Obe polovice zdieľajú stav TLS a jednojádrové brány pre oba smery: čítanie šifrovaného textu zaberá iba bránu na čítanie a odosielanie záznamov iba bránu na zápis, takže kým jedna strana čaká na sieť, druhá môže stále odosielať. Každá polovica poskytuje `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`. Po rozdelení sa ALPN získava z jednobajtovej medzipamäte; protokoly iné ako `h2` a `http/1.1` hlási pred rozdelením iba `TlsStream`.

Nasledujúci úplný spustiteľný príklad zodpovedá `examples/tls_echo.rs`:

```rust
//! Pomocou TLS listenéra a TLS klienta zrkadlí jednu nálož.
//!
//! Program beží na deterministickom pamäťovom backende: certifikát sa generuje v rámci procesu a rukoväť na oboch koncoch
//! postupuje na základe dotazov jedného jadra, takže dĺžka vytlačenej náložte je na všetkých platformách rovnaká.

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

/// Názov servera obsiahnutý v samo podpísanom certifikáte.
const SERVER_NAME: &str = "localhost";

/// Počet bajtov odoslaných klientom, ktoré očakáva späť.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurácie klienta a servera vytvárajúce rovnaký samo podpísaný certifikát.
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
    // Server prijme spojenie, prečíta jednu nálož a odošle ju nezmenenú späť.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klient sa uzavrie ako prvý; odoslané údaje však zostanú čitateľné.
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

    // Oznámenie o uzavretí klienta ukončí čítanie na strane servera, ktorý pred ukončením prenosu
    // pošle vlastné oznámenie o uzavretí.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }
