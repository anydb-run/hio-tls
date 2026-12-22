# hio_tls

Die TLS-Schicht von hio. Sie steuert direkt die pufferlose Zustandsmaschine von [rustls](https://docs.rs/rustls) und läuft auf beliebigen `AsyncReadRentVec + AsyncWriteRentVec`-Streams, ohne für jede Verbindung dauerhaft 16 KB an Sende- und Empfangspuffern zu reservieren.

Nachdem Ciphertext in einen Pufferpool-Block eingelesen wurde, wird er am Ort an rustls zur Verarbeitung übergeben; der entschlüsselte Klartext wird direkt in den Puffer des Aufrufenden geschrieben. Ist ein Block erschöpft, wird er sofort an den Pool zurückgegeben. Idle-Keep-Alive-Verbindungen belegen keine Pufferblöcke, die Userland-Zustandsmaschine hat einen Footprint von etwa 1,2 KB.

Das Feature ist standardmäßig deaktiviert. Nach Aktivierung von `ktls` unter Linux werden die Sende- und Empfangsschlüssel unmittelbar nach Abschluss des Handshakes an den Kernel übergeben: Der Datensatzschutz wird in den Socket verlagert, der TLS-Speicher im Benutzermodus sinkt auf 0, und Zero-Copy-Sender wie `send_file` können direkt auf die bereits verschlüsselte Verbindung zugreifen. `ktls_compiled()` meldet zur Kompilierzeit, ob die aktuelle Build-Konfiguration diese Fähigkeit unterstützt; eine Kernel-Erkennung findet nicht statt.

## Leistungsbewertung

${ ./bench.md }

## Kernmerkmale

- Pufferlose Zustandsmaschine: Die Verbindung hält nur den rustls-Zustand und die Key-Tabellen vor, ohne wachstumsfähiges Record-Doppelpuffer.
- Null-Auslastung im Leerlauf: Das Ciphertext-Fenster (`rx_buf`) und der Zwischenklartext-Puffer (`PlainBuf`) sind zwei unabhängige, on-demand angeforderte Blöcke, die bei Entleerung oder Leerlauf sofort an den `BufPool` zurückgegeben werden; `live_block_cnt` fällt auf 0 zurück. Das Ciphertext-Fenster wächst ab 4 KB bei Bedarf.
- Aufzeichnungsebene-Streaming-Lese- und -Schreibvorgang: Bei jedem Lesevorgang wird eine einzelne Aufzeichnung verarbeitet. Große Schreibpuffer werden automatisch in mehrere Aufzeichnungen aufgeteilt und innerhalb eines einzigen Aufrufs gebündelt mit maximal 64 KB gesendet. Die gebündelte Chiffre wird als einzelner Pool-Block mit einem einzigen `write_all` geschrieben; verbleibender Klartext aus kleinen Puffern wird für den nächsten Lesevorgang zwischengespeichert. Ist auch das Zwischenspeicherfenster voll, bleiben bereits entschlüsselte Aufzeichnungen innerhalb von rustls ebenfalls für den nächsten Lesevorgang erhalten, anstatt stattdessen auf die Übertragung zu warten.
- Sauberes Halb-Schließen: `shutdown` im User-Pfad sendet zuerst `close_notify` und schließt anschließend die unterliegende Schreibrichtung; nach dem Schließen durch die Gegenpartei liefert ein Lesevorgang 0, bei Trunkierung wird `UnexpectedEof` gemeldet.
- Kernel-Offloading: Bei aktiviertem `ktls`-Feature melden die transportierenden `AsKtlsFd`-Instanzen `ktls_supported()` sowie den rohen Dateideskriptor. Sobald der Handshake abgeschlossen ist und keine Restdaten mehr vorhanden sind, werden die Schlüssel an `install_ktls` des Treibers übergeben, der kTLS installiert. Unterstützt der Transport oder der Kernel dies nicht, bleibt die Verbindung nahtlos im Benutzermodus. Dieses Crate hat keine direkte Abhängigkeit von `hio_linux_sys`.
- Transparente Weiterleitung und lose Kopplung: `TlsStream` leitet `AsDriverSock` weiter, sodass `hio_fs::send_file` direkt auf den TLS-Stream schreiben kann. Dieses Crate ist nicht direkt an das Feature für inaktive Stapelüberwachung gekoppelt; Aufrufer können im inaktiven Zustand über `into_parts` / `from_parts` den zugrunde liegenden `TcpStream` sowie den `TlsState` zurückgewinnen und an `hio_tcp::idle::IdleTcpSet` zur Verwaltung übergeben.
- ALPN-Aushandlung: `alpn_protocol` gibt das während des Handshakes ausgewählte Anwendungsprotokoll zurück. Gängige Protokolle sowie benutzerdefinierte Protokolle mit bis zu 14 Zeichen werden in einem 16-Byte-Kompaktformat inline gespeichert; bei längeren Protokollen wird automatisch auf eine schlanke externe Speicherung ausgewechselt. `TlsStream`, `TlsSplit` und `TlsState` bleiben auch nach dem Kernel-Offloading vollständig erhalten.
- Fehlererhaltung: `TlsError::Io` übernimmt direkt `hio_trait::IoError`. Fehlerart und ursprünglicher Code der unteren Schicht werden bei der Zuordnung zu `io::Error` nicht verloren; die Umwandlung erfordert keine Speicherzuweisung.
- Vollduplex-Aufteilung: `into_split_with` teilt die Verbindung mithilfe einer vom Aufrufer bereitgestellten Closure in `TlsReadHalf` und `TlsWriteHalf` auf. Beide lassen sich auf `TlsSplit<R, W>` dereferenzieren und teilen sich denselben TLS-Zustand. Jede Richtung verfügt über eine eigene Single-Core-Sperre, sodass Lesen und Schreiben gleichzeitig voranschreiten können. `TlsSplit` stellt `is_ktls_offloaded`, `user_tls_size` und `alpn_protocol` bereit.

## Semantik nach dem Kernel-Offloading

Sobald der Record-Schutz an den Kernel übergeben wurde, analysiert das Userland keine TLS-Records mehr. Daraus ergeben sich drei Unterschiede:

- Der Linux-kTLS-Pfad erkennt und verarbeitet den 2-Byte-TLS-`close_notify`-Alarm. Dadurch wird der durch einen normalen Schließvorgang des Gegenübers ausgelöste `EIO` sauber in ein EOF `Ok(0)` umgewandelt, während andere echte `EIO`-Fehler erhalten bleiben. Nicht verarbeitete Steuerdatensätze (z. B. TLS 1.3 `NewSessionTicket`) werden weiterhin über `EIO` sichtbar gemacht. Falls ein offgeloadeter Server vom Gegenüber mit normalem `recv`/`read` gelesen wird, sollte `send_tls13_tickets = 0` gesetzt werden.
- Der Kernel kann `close_notify` nicht aktiv senden; `shutdown` nach dem Offloading führt lediglich einen TCP-Halb-Schluß durch.
- KeyUpdate und der Cache für Sitzungstickets werden zusammen mit der Benutzermodus-Zustandsmaschine freigegeben. Da der Kernel die Datensätze entschlüsselt, gelangen `KeyUpdate` und `NewSessionTicket` nicht zurück in den Benutzermodus. Zudem bietet kTLS keine Schnittstelle zur Installation neuer Schlüssel. Offgeloadete Verbindungen folgen daher keinem `KeyUpdate` und verfolgen auch nicht die Vertraulichkeitsgrenze der Chiffriersuite. Langlebige Verbindungen müssen vor Erreichen dieser Grenze selbstständig neu aufgebaut oder im Benutzermodus-TLS belassen werden.

## Dateistruktur

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` und `KtlsState`. Nach Aufgabenbereichen aufgeteilt in `connector.rs` (Einstiegspunkte für Client und Server), `state.rs` (Zustandsmaschine und Datensatzfenster), `record/` (Verschlüsselung und Entschlüsselung von Datensätzen: `mod.rs` für die Verteilung, `decrypt.rs` für die Entschlüsselung, `encrypt.rs` für die Verschlüsselung), `drive.rs` (Transporttreiber), `rw.rs` (Lese- und Schreibtransport), `handshake.rs` (Handshake, Aktualisierung und Schließung), `split.rs` (`TlsSplit` sowie Lese- und Schreibhälften), `sni.rs` (inkrementelles SNI-Sniffing für ClientHello und Slice-Parser), `ktls.rs` (Kernel-Offloading), `idle.rs` (Ein- und Ausstieg für `TlsState`).
- `src/ktls.rs`: Reine Rust-Umwandlung von Verkehrsverschlüsselungsschlüsseln in `KtlsKey`. Die Offload-Erkennung und die Socket-Installation gehören zum `AsKtlsFd`-Transportvertrag; dieses Crate benennt keine plattformspezifischen Pakete.
- `src/error.rs`: `TlsError` sowie die Zuordnung zu `io::Error`; die `Io`-Variante bewahrt `hio_trait::IoError` unverändert.
- `examples/tls_echo.rs`: Eine vollständige Demonstration von Handshake, Echo und Schließung; `examples/sni_resolver.rs` zeigt einen Handshake, dessen Konfiguration über einen SNI-Auflösungscallback bereitgestellt wird.

## Verwendung und Schnittstellen

Clients verwenden `TlsConnector::connect`, Server verwenden `TlsAcceptor::accept`. Beide akzeptieren beliebige Streams, die `TlsIo` implementieren, und sind klonbar. Der beim Erstellen übergebene `Rc<BufPool>` stellt für jeden Stream ein Fenster bereit und teilt sich mit dem Kernpuffer denselben 1-Hz-Recyclingmechanismus.

In einer regulären Build-Konfiguration entspricht `TlsIo` `AsyncReadRentVec + AsyncWriteRentVec`. Unter Linux bei aktiviertem `ktls` wird zusätzlich `AsKtlsFd` erfordert. `TlsStream::get_ref` leiht sich den zugrunde liegenden Transport.

Wenn sich das Zertifikat mit dem SNI ändert, ist `TlsAcceptor::accept_with_resolver` zu verwenden. Es liest die erste ClientHello in einen gepoolten Block, wartet unter Angabe des vom Client bereitgestellten Hostnamens auf den Resolver-Callback und übergibt denselben Block anschließend an den Handshake, sodass der verschlüsselte Inhalt nicht erneut eingelesen wird. Gibt der Callback `None` zurück, wird die Verbindung mit `TlsError::NoCertificate` beendet.

Das folgende Beispiel entspricht `examples/sni_resolver.rs`:

```rust
//! Ermittelt anhand des SNI einer simulierten TLS-Verbindung die Serverkonfiguration.
//!
//! Das Zertifikat wird prozessintern generiert; der Resolver-Callback erhält den vom Client angegebenen Hostnamen, der Server liest eine Nutzlast und
//! schließt anschließend die Verbindung. Der gesamte Ablauf erfolgt auf einem deterministischen Memory-Backend.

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

/// Der Servername im selbstsignierten Zertifikat.
const SERVER_NAME: &str = "tenant.example.com";

/// Vom Client gesendete Bytes.
const PAYLOAD: &[u8] = b"ping";

/// Erzeugt Client- und Serverkonfigurationen für dasselbe selbstsignierte Zertifikat.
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

`parse_client_hello_sni` stellt denselben Slice-Parser bereit, der von den `CRYPTO`-Streams von QUIC wiederverwendet werden kann: Es wird der Handshake-Body der ClientHello (ohne das einbyte-Typfeld und das drei-Byte-Längenfeld) übergeben, um den ersten DNS-Namen auszulesen.

Die Caching-Strategie liegt in der Verantwortung des Aufrufers; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) stellt auf dieser Hook-Basis einen ein-Kern-Zertifikatscache bereit.

Um Kernel-Offloading zu aktivieren, zuerst die Key-Extraktion einschalten, dann im Linux-Build das `ktls`-Feature aktivieren:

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

## Kernel-Offload-Status

`TlsStream::ktls_state()` gibt an, welchen Schritt diese Verbindung erreicht hat; `is_ktls_offloaded()` ist äquivalent zu `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: Es wird weiterhin User-Space-TLS verwendet – die Build enthält kein `ktls`, der Transport liefert keinen rohen File-Descriptor, der Kernel verfügt nicht über das `tls`-Modul oder die User-Space-State-Machine hält noch nicht abgearbeitete Records zurück;
- `CipherUnsupported`: Das ausgehandelte Chiffrensuite besitzt kein Kernel-Record-Format. Selbst wenn der Kernel andere Suiten offladen kann, bleibt die Verarbeitung im User-Space;
- `Offloaded`: Der Kernel übernimmt den Record-Schutz, die User-Space-State-Machine wurde freigegeben;
- `Failed`: Der Schlüsselübergang hat die User-Space-State-Machine übernommen, die Installation ist jedoch fehlgeschlagen; die Verbindung wird ab diesem Zeitpunkt mit `ConnectionAborted` als Fehler gemeldet.

`hio_trait::Cap::ktls` beschreibt, was zur Kompilier- und Erkennungszeit verfügbar ist, während `KtlsState` angibt, welchen Schritt dieser Stream tatsächlich erreicht hat – beides darf nicht verwechselt werden. `USER_TLS_SIZE` ist die Byte-Obergrenze für eine User-Space-Verbindung-State-Machine; `user_tls_size` liefert den aktuellen Speicherbedarf des Streams und ist nach dem Offloading 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` und `ktls_key_of_raw` stellen die Umwandlung der rustls-Version, der Chiffrensuite und der Verkehrskeys in die kTLS-Darstellung bereit; sie werden ausschließlich bei der Erstellung der Treiberseitigen Installationsparameter verwendet.

Nachdem `alpn_protocols` in der rustls-Konfiguration gesetzt wurde, kann das Verhandlungsergebnis nach dem Handshake abgefragt werden:

```rust
let proto = tls.alpn_protocol();
```

## Lesen und Schreiben aufteilen

Nach dem Handshake kann `TlsStream` in zwei Hälften aufgeteilt werden, sodass Lesen und Schreiben unabhängig voranschreiten:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` akzeptiert lediglich eine `FnOnce(S) -> (R, W)`-Closure, weshalb die TLS-Schicht nicht von einer konkreten Socket-Typ abhängt – jede Closure, die den Transport aufteilen kann, ist geeignet.

Beide Hälften teilen den TLS-Zustand und die exklusiven Sperren für beide Richtungen: Das Einlesen von Ciphertext belegt nur die Lesesperre, das Senden von Records nur die Schreisperre – wenn eine Seite auf das Netz wartet, kann die andere weiterhin senden. Jede Hälfte stellt `is_ktls_offloaded`, `user_tls_size` und `alpn_protocol` bereit. Nach dem Splitting beantwortet ein ein-Byte-Cache die ALPN-Abfrage; Protokolle außer `h2` und `http/1.1` werden nur vor dem Splitting von `TlsStream` gemeldet.

Das folgende vollständig ausführende Beispiel entspricht `examples/tls_echo.rs`:

```rust
//! Sendet eine Nutzlast über einen TLS-Listener und einen TLS-Client als Echo zurück.
//!
//! Das Programm läuft auf einem deterministischen Memory-Backend: Das Zertifikat wird prozessintern generiert, der Handshake auf beiden Seiten wird von einem Ein-Kern-Executor
//! per Polling vorangetrieben, sodass die ausgegebene Nutzlastlänge auf jeder Plattform identisch ist.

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

/// Der Servername im selbstsignierten Zertifikat.
const SERVER_NAME: &str = "localhost";

/// Anzahl der Bytes, die der Client sendet und als Echo zurückerwartet.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Erzeugt Client- und Serverkonfigurationen für dasselbe selbstsignierte Zertifikat.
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
    // Der Server nimmt eine Verbindung entgegen, liest eine Nutzlast und gibt sie unverändert zurück.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Der Client schließt zuerst; bis dahin sind die Echo-Daten weiterhin lesbar.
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

    // Die Schließbenachrichtigung des Client beendet das Lesen auf der Serverseite; der Server sendet vor dem Schließen des Transports
    // seine eigene Schließbenachrichtigung.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detaillierte Leistungsbewertung

${ ./bench/detail.md }
