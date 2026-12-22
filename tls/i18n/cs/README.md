# hio_tls

TLS vrstva pro hio. Přímo pohání bezbufferový stavový automat [rustls](https://docs.rs/rustls) a běží na libovolném toku `AsyncReadRentVec + AsyncWriteRentVec`, takže pro každé spojení již neudržuje residentní 16 KB přijímacího a odesílacího bufferu.

Šifrované údaje se přečtou do bloku z bufrového poolu a zpracují se rustls in place; dešifrovaný plain text se zapisuje přímo do bufru volajícího. Jakmile je blok spotřebován, vrací se okamžitě do poolu. Nečinné keepalive připojení nezabírají žádné bufrové bloky; uživatelská strojina zabírá přibližně 1,2 kB.

Funkce není ve výchozím nastavení povolená. Po zapnutí `ktls` v Linuxu se po dokončení handshake okamžitě předají klíče pro příjem i odesílání jádru: ochrana záznamů se přesune do socketu, paměť TLS v uživatelském prostoru klesne na 0 a odesílače s nulovým kopírováním, jako `send_file`, mohou přímo pracovat se šifrovaným spojením. `ktls_compiled()` v době kompilace hlásí, zda daná sestava tuto možnost podporuje, aniž by detekoval jádro.

## Testy výkonu

${ ./bench.md }

## Klíčové vlastnosti

- Bezbufrová strojina: připojení uchovává pouze stav rustls a klíčovou tabulku, bez expandovatelného dvojbuferu záznamů.
- Nulová obsluha při nečinnosti: šifrované okno (`rx_buf`) a dočasné plain text (`PlainBuf`) jsou dva nezávislé bloky alokované na vyžádání; jakmile se vyprázdní nebo se stávají nečinnými, vrací se okamžitě do `BufPool` a `live_block_cnt` klesne na 0. Šifrované okno roste od 4 kB na vyžádání.
- Záznamové streamové čtení a zápis: Jedno čtení zpracuje vždy jeden záznam. Při zápisu s velkým vyrovnávacím prostorem se data automaticky rozdělí na více záznamů a v rámci jediného volání odešlou hromadně až do velikosti 64 KB. Sbalený šifrovaný text se jako jeden blok z pulu zapiše jediným voláním `write_all`; nezašifrované zbytky z malého vyrovnávacího prostoru se dočasně uloží pro následující čtení. Když se i dočasné úložiště zaplní, již dešifrované záznamy v rustls se rovněž ponechají pro další čtení a systém nebude čekat na jejich odeslání.
- Čisté polozavření: `shutdown` v uživatelské cestě nejprve pošle `close_notify` a teprve poté uzavře zápisový směr na nižší úrovni; po uzavření druhou stranou čtení vrátí 0, u oříznutí vrhá `UnexpectedEof`.
- Odlehčení jádru: při funkci `ktls` hlásí přenosový `AsKtlsFd` hodnoty `ktls_supported()` i holý popisovač; po dokončení handshake bez zbytkových dat se klíče předají ovladači prostřednictvím `install_ktls` a ten nainstaluje kTLS. Pokud přenos nebo jádro tuto možnost nepodporují, vše plynule zůstane v uživatelském prostoru. Tento crate přímo nezávisí na `hio_linux_sys`.
- Transparentní přenos a nulová vazba: `TlsStream` předává `AsDriverSock` a `hio_fs::send_file` lze používat přímo na toku TLS. Tento crate není přímo vázán na funkci hromadného monitorování nečinnosti; při nečinnosti může volající prostřednictvím `into_parts` / `from_parts` získat podřízený `TcpStream` a `TlsState` a předat je správě `hio_tcp::idle::IdleTcpSet`.
- Dohoda ALPN: `alpn_protocol` vrací aplikační protokol zvolený během handshake. Běžné i vlastní protokoly do 14 znaků se inline ukládají do kompaktní 16byteové struktury; příliš dlouhé protokoly se automaticky přesouvají do úsporného úložiště. `TlsStream`, `TlsSplit` i `TlsState` po odlehčení jádru zůstávají zachovány v plném rozsahu.
- Věrnost chyb: `TlsError::Io` přímo nese `hio_trait::IoError`. Druh chyby na nižší úrovni i její původní kód se při převodu na `io::Error` neztratí a převod nevyžaduje alokaci.
- Plně duplexní rozdělení: `into_split_with` pomocí uzavírky poskytnuté volajícím rozdělí spojení na `TlsReadHalf` a `TlsWriteHalf`. Oba dereferencují na `TlsSplit<R, W>`, sdílejí stejný stav TLS a každý směr má vlastní jednjádrovou bránu, takže čtení a zápis mohou probíhat současně. `TlsSplit` poskytuje `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`.

## Semantika po offloadu do jádra

Po přenesení ochrany záznamů do jádra uživatelský prostor nepřekládá žádné TLS záznamy; z toho plynou tři rozdíly:

- Cesta Linux kTLS rozpoznává a zpracovává 2bytevé varování TLS `close_notify`. `EIO` vyvolané normálním uzavřením protistrany se čistě převede na EOF `Ok(0)`, zatímco ostatní skutečné `EIO` se zachová. Ostatní nezpracované řídicí záznamy (např. `NewSessionTicket` v TLS 1.3) se nadále odhalují prostřednictvím `EIO`; u odlehčeného serveru, pokud protistrana čte pomocí běžných `recv`/`read`, měl by být nastaven `send_tls13_tickets = 0`.
- Jádro nemůže aktivně odeslat `close_notify`; `shutdown` po offloadu provede pouze TCP polozavření.
- KeyUpdate i mezipaměť relačních lístků se uvolní společně se stavovým automatem v uživatelském prostoru. Jádro dešifruje záznamy, takže `KeyUpdate` i `NewSessionTicket` se do uživatelského prostoru nevrátí; kTLS navíc nemá rozhraní pro instalaci nových klíčů. Odlehčené spojení proto KeyUpdate nesleduje ani nehlídá meze důvěrnosti šifrovacích sad. Dlouhodobá spojení je třeba před dosažením těchto mezí samostatně obnovit, nebo ponechat v TLS v uživatelském prostoru.

## Rozložení souborů

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` a `KtlsState`. Podle odpovědnosti rozděleno do `connector.rs` (vstupní body klienta a serveru), `state.rs` (stavový automat a okna záznamů), `record/` (šifrování a dešifrování záznamů: `mod.rs` směrování, `decrypt.rs` dešifrování, `encrypt.rs` šifrování), `drive.rs` (přenosový ovladač), `rw.rs` (přenos čtení a zápisu), `handshake.rs` (handshake, obnovování a zavírání), `split.rs` (`TlsSplit` a obě poloviny toku), `sni.rs` (inkrementální snímání ClientHello SNI a analyzátor řetězců), `ktls.rs` (odlehčení jádru) a `idle.rs` (`TlsState` a body pro rozdělení a opětovné složení).
- `src/ktls.rs`: čistě rustovský převod tokových klíčů na `KtlsKey`; detekce odlehčení a instalace do socketu patří do přenosové smlouvy `AsKtlsFd`, tento crate však žádné platformní balíčky nejmenuje.
- `src/error.rs`: `TlsError` a jeho převod na `io::Error`; varianta `Io` beze změny zachovává `hio_trait::IoError`.
- `examples/tls_echo.rs`: kompletní ukázka handshake, echo provozu a zavírání; `examples/sni_resolver.rs` ukazuje handshake, jehož konfiguraci poskytuje zpětné volání při rozlišování SNI.

## Použití a rozhraní

Klient používá `TlsConnector::connect`, server `TlsAcceptor::accept`. Oba přijímají libovolný tok implementující `TlsIo` a oba lze duplikovat; `Rc<BufPool>` předaný při konstrukci poskytuje okno pro každý tok a sdílí se stejným 1 Hz cyklem uvolňování jako hlavní buffer.

`TlsIo` je při běžné kompilaci ekvivalentní `AsyncReadRentVec + AsyncWriteRentVec`; v Linuxu se zapnutou funkcí `ktls` navíc vyžaduje `AsKtlsFd`. `TlsStream::get_ref` půjčuje podřízený přenosový tok.

Pokud se certifikát mění podle SNI, použijte `TlsAcceptor::accept_with_resolver`. Ten přečte první ClientHello do blokované paměti, počká na zpětné volání rozboru s hostitelským jménem zadaným klientem a stejný blok pak předá rukování, takže šifrovaná data nebudou čtena dvakrát. Pokud zpětné volání vrátí `None`, spojení se ukončí chybou `TlsError::NoCertificate`.

Následující příklad odpovídá souboru `examples/sni_resolver.rs`:

```rust
//! Rozbore SNI simulovaného TLS spojení a získejte serverovou konfiguraci.
//!
//! Certifikát se generuje uvnitř procesu, zpětné volání rozboru má k dispozici hostitelské jméno zadané klientem, server po přečtení jedné zátěže
//! uzavře spojení. Celý proces probíhá na deterministickém paměťovém backendu.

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

/// Název serveru obsažený ve vlastnoručně podepsaném certifikátu.
const SERVER_NAME: &str = "tenant.example.com";

/// Bajty odeslané klientem.
const PAYLOAD: &[u8] = b"ping";

/// Konfigurace klienta a serveru pro stejný vlastnoručně podepsaný certifikát.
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

`parse_client_hello_sni` zpřístupňuje ten samý analyzátor řezů pro opětovné využití QUICovými toky `CRYPTO`: jako vstup se předává tělo rukování ClientHello (bez jednobytkového typu a tříbytkové délky), přečte se první DNS název.

Za strategii mezipaměti odpovídá volající kód; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) na tomto háku nabízí jednovláknou mezipaměť certifikátů.

Pro offload do jádra nejprve povolte extrakci klíčů, poté aktivujte funkcionalitu `ktls` v Linux buildu:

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

## Stavy odlehčení do jádra

`TlsStream::ktls_state()` udává, do jakého stádo dané spojení pokročilo; `is_ktls_offloaded()` je ekvivalentní výrazu `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: stále se používá TLS v uživatelském režimu – sestavení neobsahuje `ktls`, přenos nedokže získat holý deskriptor, jádro nemá modul `tls` nebo stavový stroj v uživatelském režimu stále obsahuje nevyprázdněné záznamy;
- `CipherUnsupported`: dohodnutá sada šifrovacích algoritmů nemá formát záznamu v jádře, takže i kdyby jádro dokázalo odlehčit jiné sady, spojení zůstává v uživatelském režimu;
- `Offloaded`: jádro převzalo ochranu záznamů a stavový stroj v uživatelském režimu byl uvolněn;
- `Failed`: předání klíčů už odebralo stavový stroj v uživatelském režimu, ale instalace selhala; spojení pak hlásí chybu `ConnectionAborted`.

`hio_trait::Cap::ktls` popisuje, co je dostupné v době kompilace a detekce, zatímco `KtlsState` popisuje, do jakého stádo daný tok skutečně pokročil – oba pojmy nelze zaměňovat. `USER_TLS_SIZE` udává horní mez velikosti stavového stroje TLS v uživatelském režimu v bytech; `user_tls_size` vrací aktuální využití daného toku, po odlehčení je hodnota 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` a `ktls_key_of_raw` zpřístupňují převody verze rustls, sady šifrovacích algoritmů a provozních klíčů do podoby kTLS; používají se pouze při sestavování instalačních parametrů na straně ovladače.

Po nastavení `alpn_protocols` v konfiguraci rustls lze po dokončení handshaku nahlásit vyjednaný výsledek:

```rust
let proto = tls.alpn_protocol();
```

## Rozdělení čtení a zápisu

Po dokončení handshaku lze `TlsStream` rozdělit na dvě poloviny, aby čtení a zápis pokročily samostatně:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` přijímá pouze `FnOnce(S) -> (R, W)`, takže TLS vrstva nezávisí na konkrétním typu soketu; použit lze libovolný closure, který umí rozdělit transport.

Obě poloviny sdílí TLS stav a jednojádrový zámek pro obě směry: čtení šifrovaných dat obsahuje pouze čtený zámek, odesílání záznamů pouze zápisový zámek, takže i když jedna strana čeká na síť, druhá může stále odesílat. Každá polovina poskytuje `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`. Po rozdělení ALPN odpovídá jednobajtová cache; protokoly jiné než `h2` a `http/1.1` se hlásí pouze před rozdělením prostřednictvím `TlsStream`.

Následující kompletní spustitelný příklad odpovídá `examples/tls_echo.rs`:

```rust
//! Přes TLS posluchač a TLS klienta se echuje jedna zátěž.
//!
//! Program běží na deterministickém paměťovém backendu: certifikát se generuje uvnitř procesu, rukování na obou stranách postupně řídí
//! jednovlákný spouštěč, takže vypsaná délka zátěže je na všech platformách shodná.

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

/// Název serveru obsažený ve vlastnoručně podepsaném certifikátu.
const SERVER_NAME: &str = "localhost";

/// Počet bajtů odeslaných klientem, které se očekává zpět.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Konfigurace klienta a serveru pro stejný vlastnoručně podepsaný certifikát.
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
    // Server přijme spojení, přečte zátěž a vrátí ji beze změn.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Klient se uzavře jako první; předtím jsou zpětně poslaná data stále čitelná.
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

    // Oznámení o uzavření od klienta ukončí čtení na serveru; server před uzavřením přenosu
    // odešle vlastní oznámení o uzavření.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Podrobnosti hodnocení výkonu

${ ./bench/detail.md }
