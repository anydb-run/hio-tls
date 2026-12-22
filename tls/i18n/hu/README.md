# hio_tls

A hio TLS-rétege. Közvetlenül a [rustls](https://docs.rs/rustls) puffer nélküli állapotgépét hajtja meg, bármely `AsyncReadRentVec + AsyncWriteRentVec` áram felett futva, így már nem tart fenn csatlakozásonként 16 KB-os fogadó- és küldőpuffert.

A titkosított adat egy puffertömbbe kerül beolvasva, majd ott helyben továbbítja a rustls feldolgozásra; a kicsomagolt síkszöveg közvetlenül a hívó puffereibe íródik, a tömb pedig azonnal visszaadja a puffertömlőbe. A tétlen tartandó (idle keepalive) kapcsolat nem foglal egyetlen puffertömböt sem, a felhasználói térbeli állapotgép kb. 1,2 KB-os.

A funkció alapértelmezés szerint nem engedélyezett. Linuxon a `ktls` bekapcsolása után a kézfogás befejeztével a fogadó- és küldőkulcsokat átadja a kernelnek: a rekordvédelem a csatlakozóra kerül, a felhasználói területekben lévő TLS-memória 0-ra csökken, a `send_file` és más nullakopásos küldők közvetlenül a már titkosított csatlakozáson működhetnek. A `ktls_compiled()` fordítási időben jelzi, hogy az aktuális kompiláció rendelkezik-e ezzel a képességgel; a kernelt nem vizsgálja meg.

## Teljesítménymérés

${ ./bench.md }

## Fő jellemzők

- Puffertelen állapotgép: a kapcsolat csak a rustls állapotát és a kulcs táblázatát őrzi, nincs bővíthető rekordduplapuffer.
- Tétlen állapotban nulla foglaltság: a titkosított ablak (`rx_buf`) és a síkszöveg ideiglenes tárolója (`PlainBuf`) két független, igény szerinti tömb; mindegyik kiürüléskor vagy tétlen állapotban azonnal visszaadja a `BufPool`-nak, a `live_block_cnt` 0-ra csökken. A titkosított ablak 4 KB-tól igény szerint bővül.
- Feljegyzésszintű folyamatos olvasás és írás: egyszeri olvasás során egy feljegyzés kerül feldolgozásra; nagy méretű írási puffer esetén az adat automatikusan több feljegyzésre bontható, és egyetlen meghíváson belül tömbként, legfeljebb 64 KB-os mennyiségben kerül elküldésre. Az így összevont titkosított adat egyetlen poolblokkként, egyetlen `write_all` hívással kerül kiírásra; a kis méretű pufferben maradt tisztaszöveg átmenetileg a következő olvasásig megmarad. Ha az átmeneti tárolóablak is megtelik, a rustls által már dekódolt feljegyzések szintén a következő olvasásig ott maradnak, és nem kezdenek el várni a továbbításra.
- Tiszta félzár: a felhasználói térbeli útvonal `shutdown`-ja először `close_notify`-t küld, majd bezárja az alréteg írási irányát; a társ zárása után az olvasás 0-át adja vissza, levágódás esetén `UnexpectedEof` hibát jelez.
- Kerneloldali leterhelés: a `ktls` funkció mellett az átvitel `AsKtlsFd`-je jelenti a `ktls_supported()` állapotot és a nyers leírószámot; a kézfogás befejeztével, ha nincs fennmaradt adat, a kulcsokat átadja a meghajtó `install_ktls` függvényének, amely telepíti a kTLS-t. Ha az átvitel vagy a kernel nem támogatja, a rendszer zökkenőmentesen felhasználói területen marad. Ez a crate közvetlenül nem függ a `hio_linux_sys`-től.
- Áttetsző továbbítás és nulla csatolás: a `TlsStream` továbbítja az `AsDriverSock` műveleteit, így a `hio_fs::send_file` közvetlenül írhat a TLS-áramra; ez a crate közvetlenül nem csatolódik az inaktív tömeges figyelési funkcióhoz, a hívó fél inaktív állapotban az `into_parts` / `from_parts` segítségével visszakaphatja az alsó szintű `TcpStream`-et és a `TlsState`-et, majd átadhatja a `hio_tcp::idle::IdleTcpSet` kezelésére.
- ALPN-tárgyalás: az `alpn_protocol` visszaadja a kézfogás során kiválasztott alkalmazási protokollt; a 16 bájtos, tömör tárolásba a gyakori, illetve legfeljebb 14 bájtos egyéni protokollok inline férnek el, a hosszabbak automatikusan a vékony dobozos tárolásba kerülnek; a `TlsStream`, a `TlsSplit` és a `TlsState` a kerneloldali leterhelés után is teljes egészében megmarad.
- Hibahűség: a `TlsError::Io` közvetlenül tartalmazza a `hio_trait::IoError` példányt; az alsó szintű hibakategória és az eredeti hiba azonosítója nem veszik el az `io::Error` típusra történő leképezéskor, a konverzió nem foglal memóriát.
- Teljes duplex szétválasztás: az `into_split_with` a hívó által megadott zárral a csatlakozást `TlsReadHalf` és `TlsWriteHalf` felékre osztja; mindkettő dereferenciálva ugyanahhoz a `TlsSplit<R, W>` példányhoz tartozik, megosztva ugyanazt a TLS-állapotot, minden irányhoz egy egyszálú zárat biztosítva, így az olvasás és az írás egyidejűleg haladhat. A `TlsSplit` elérhetővé teszi az `is_ktls_offloaded`, a `user_tls_size` és az `alpn_protocol` módszereket.

## A magtömbi offload utáni jelentéstartalom

Miután a rekordvédelem a magtömbbe vándorolt, a felhasználói tér többé nem elemzi a TLS-rekordokat, ami három eltérést eredményez:

- A Linux kTLS útvonal felismeri és feldolgozza a 2 bájtos TLS `close_notify` riasztást; a másik fél normális bezárása által kiváltott `EIO` hibát tiszta EOF-ként, `Ok(0)` értékké konvertálja, miközben a többi valódi `EIO` hibát megőrzi. A feldolgozatlan egyéb vezérlőrekordok (pl. TLS 1.3 `NewSessionTicket`) továbbra is `EIO`-ként jelennek meg; a leterhelt kiszolgálón, ha a másik fél hagyományos `recv`/`read` hívással olvas, a `send_tls13_tickets = 0` értéket kell beállítani.
- A magtömb nem küldheti aktívan a `close_notify`-t; az offload utáni `shutdown` csak TCP-félzárát hajt végre.
- A KeyUpdate és az ülésjegyek gyorsítótára a felhasználói területek állapotgéppel együtt felszabadul. Mivel a kernel dekódolja a rekordokat, a KeyUpdate és a NewSessionTicket nem kerül vissza a felhasználói területre, a kTLS pedig nem kínál interfészt új kulcsok telepítésére, ezért a leterhelt csatlakozás nem követi a KeyUpdate műveleteket, és nem figyeli a titkosítási készletek titoktartási határértékét sem. A hosszú távú csatlakozásokat a határérték elérése előtt újra kell hozni, vagy felhasználói területekben lévő TLS-ben kell megtartani.

## Fájlstruktúra

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` és `KtlsState`. A felelősségi körök szerint a következő fájlokra oszlik: `connector.rs` (kliens- és kiszolgálóbeli belépési pontok), `state.rs` (állapotgép és rekordablak), `record/` (rekordok titkosítása és dekódolása: `mod.rs` irányít, `decrypt.rs` dekódol, `encrypt.rs` titkosít), `drive.rs` (átviteli meghajtó), `rw.rs` (olvasási és írásbeli átvitel), `handshake.rs` (kézfogás, frissítés és bezárás), `split.rs` (`TlsSplit` és az olvasási/írási féloldalak), `sni.rs` (ClientHello SNI fokozatos figyelése és szeletelő elemző), `ktls.rs` (kerneloldali leterhelés), `idle.rs` (`TlsState` és a szét- és összekapcsolási belépési pontok).
- `src/ktls.rs`: a forgalmi kulcsok tiszta Rust-kóddal történő átalakítása `KtlsKey` típusúvá; a leterhelés észlelése és a csatlakozó telepítése az `AsKtlsFd` átviteli szerződés része, ezért ez a crate nem nevez platformcsomagot.
- `src/error.rs`: a `TlsError` típus és az `io::Error` típusra történő leképezés; az `Io` változat eredeti formájában megőrzi a `hio_trait::IoError` példányt.
- `examples/tls_echo.rs`: teljes bemutatása a kézfogásnak, a visszajelzésnek és a bezárásnak; `examples/sni_resolver.rs`: bemutató, amelyben egy SNI-alapú feloldási visszahívás biztosít konfigurációt a kézfogáshoz.

## Használat és interfészek

A kliens a `TlsConnector::connect` függvényt, a kiszolgáló pedig a `TlsAcceptor::accept` függvényt használja. Mindkettő bármely, a `TlsIo`-t megvalósító áramot elfogad, és klónozási képességgel rendelkezik; a konstrukciókor átadott `Rc<BufPool>` minden áramhoz biztosít egy ablakot, és ugyanazt az 1 Hz-es visszanyerési ciklust használja, mint a központi puffer.

Normál összeállításban a `TlsIo` egyenértékű az `AsyncReadRentVec + AsyncWriteRentVec` traittel; Linuxon és a `ktls` engedélyezése esetén emellett az `AsKtlsFd`-t is meg kell valósítani. A `TlsStream::get_ref` az alsó szintű átvitel referenciáját adja vissza.

Amikor a tanúsítvány az SNI változásával módosul, használja a `TlsAcceptor::accept_with_resolver` funkciót. Ez beolvassa az első ClientHello-t egy poololt blokkba, a kliens által megadott gazdanévvel várakozik a felbontási visszahívásra, majd ugyanazt a blokkot átadja a kézfogásnak, így nem kell ismételten titkosított adatot beolvasni. Ha a visszahívás `None` értéket ad vissza, a kapcsolat `TlsError::NoCertificate` hibával zárul.

Az alábbi példa az `examples/sni_resolver.rs` fájlhoz tartozik:

```rust
//! Egy szimulált TLS-kapcsolat SNI-jéből leolvassa a szerverkonfigurációt.
//!
//! A tanúsítványt a folyamatban generáljuk; a felbontási visszahívás láthatja a kliens által megadott gazdanevet, a szerver pedig egyetlen terhelés beolvasása után
//! bezárja a kapcsolatot. Az egész folyamat determinisztikus memória-hátoldalon fut.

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

/// Az önaláírt tanúsítvány által hordozott szervernév.
const SERVER_NAME: &str = "tenant.example.com";

/// A kliens által küldött bájtok.
const PAYLOAD: &[u8] = b"ping";

/// Ugyanazt az önaláírt tanúsítványt használó kliens- és szerverkonfiguráció létrehozása.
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

A `parse_client_hello_sni` ugyanazt a szelet-alapú elemzőt teszi elérhetővé a QUIC `CRYPTO` folyamatainak újrahasznosításához: a ClientHello kézfogási testét adja át (az egybájtos típussal és a hárombájtos hossz nélkül), majd leolvassa az első DNS-nevet.

A gyorsítótárazási stratégiáért a hívó fél felel; a [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ezen a horgon felül egyetlen magos tanúsítványgyorsítótárat biztosít.

A magtömbi offload engedélyezéséhez először nyissa meg a kulcskiemelést, majd Linux build-ben kapcsolja be a `ktls` funkciót:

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

## A kerneldelegálás állapota

A `TlsStream::ktls_state()` megmutatja, hogy a kapcsolat melyik szakasznál tart; az `is_ktls_offloaded()` egyenértékű a `ktls_state() == KtlsState::Offloaded` vizsgálattal:

- `Unsupported`: a kapcsolat még felhasználói szintű TLS-t használ – a build nem tartalmaz `ktls` támogatást, a transzport nem jut nyers leíróhoz, a kernelben nincs `tls` modul, vagy a felhasználói szintű állapotgép még ki nem ürített rekordokat tartalmaz;
- `CipherUnsupported`: a megegyezés alapján kiválasztott titkosítási csomaghoz nincs kernelbeli rekordformátum; a kapcsolat felhasználói szinten marad, még akkor is, ha a kernel más csomagok átveretésére alkalmas;
- `Offloaded`: a kernel átvette a rekordvédelmet, a felhasználói szintű állapotgép felszabadult;
- `Failed`: a kulcsátadás már elvette a felhasználói szintű állapotgépet, de a telepítés sikertelen volt; a kapcsolat ettől kezdve `ConnectionAborted` hibával jel.

A `hio_trait::Cap::ktls` azt írja le, hogy „fordításkor és futás közbeni érzékeléskor elérhető", a `KtlsState` pedig azt, hogy „ez a folyamat ténylegesen melyik szakasznál tart"; a kettőt nem szabad összekeverni. A `USER_TLS_SIZE` egy felhasználói szintű kapcsolati állapotgép maximális bájtmérete; a `user_tls_size` a folyamat aktuális használatát adja vissza, átveretés után 0.

A `ktls_version`, a `ktls_cipher`, a `ktls_key_of_secret` és a `ktls_key_of_raw` a rustls verziójának, a titkosítási csomagnak és a forgalmi kulcsnak a kTLS-reprezentációba való átváltását teszi elérhetővé; ezeket kizárólag a meghajtóoldali telepítési paraméterek létrehozásakor használják.

Ha a rustls konfigurációban beállítja a `alpn_protocols`-t, a kezfogás befejezése után lekérdezhető a tárgyalási eredmény:

```rust
let proto = tls.alpn_protocol();
```

## Olvasás-írás felosztása

A kezfogás befejezése után a `TlsStream` kettéosztható, így az olvasás és az írás külön-külön haladhat:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

A `into_split_with` egyetlen `FnOnce(S) -> (R, W)`-t fogad el, ezért a TLS-réteg nem függ konkrét szokettípusoktól; bármelyik bezáró, amely fel tudja osztani az alréteget, megfelelő.

Mindkét fél megosztja a TLS-állapotot és mindkét irány spinlockját: a titkosított adat olvasása csak az olvasási lockot foglalja, a rekordok küldése csak az író lockot; ha az egyik vég a hálózaton vár, a másik továbbra is küldhet. Minden fél biztosítja a `is_ktls_offloaded`-t, a `user_tls_size`-t és a `alpn_protocol`-t. A felosztás utáni ALPN-t egy bájtos cache adja; az `h2` és az `http/1.1`-en kívüli protokollokat csak a felosztás előtt a `TlsStream` jelenti.

Az alábbi teljes, futtatható példa a `examples/tls_echo.rs`-hoz tartozik:

```rust
//! Egy TLS-hallgató és egy TLS-kliens segítségével visszaküld egy terhelést.
//!
//! A program determinisztikus memória-hátoldalon fut: a tanúsítványt a folyamatban generáljuk, mindkét végpont kézfogását pedig egyetlen magos végrehajtó
//! pollolja, ezért a kiírt terhelés hossza minden platformon azonos.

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

/// Az önaláírt tanúsítvány által hordozott szervernév.
const SERVER_NAME: &str = "localhost";

/// A kliens által küldött, majd visszaérkezésre váró bájtok száma.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Ugyanazt az önaláírt tanúsítványt használó kliens- és szerverkonfiguráció létrehozása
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
    // A szerver elfogad egy kapcsolatot, elolvas egy terhelést, majd változatlanul visszaküldi azt.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // A kliens előbb zár; ezelőtt a visszaküldött adatok továbbra is olvashatóak.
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

    // A kliens bezáró értesítése leállítja a szerver olvasását; a szerver a kapcsolat lezárása előtt
    // elküldi saját bezáró értesítését.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Részletes teljesítményteszt

${ ./bench/detail.md }
