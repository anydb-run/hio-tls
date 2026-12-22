# hio_tls

Capa TLS de hio. Impulsa directament la màquina d'estats sense búfer de [rustls](https://docs.rs/rustls), funciona sobre qualsevol flux `AsyncReadRentVec + AsyncWriteRentVec` i ja no manté un búfer permanent de 16 KB per a recepció i enviament en cada connexió.

Un cop la xifra s'ha carregat en un bloc del pool de tamponeigs, es passa a rustls in situ per al seu tractament; el text en clar desxifrat s'escriu directament al tamponeig de l'invocant; el bloc es retorna al pool immediatament un cop agotat. Les connexions de manteniment en oci no ocupen cap bloc de tamponatge, i el màquinari d'estat en espai d'usuari és d'uns 1,2 KB.

La característica no s'activa per defecte. En Linux, un cop s'activa `ktls`, en completar el protocol de mà les claus de recepció i enviament es lliuren al nucli: la protecció de registres es trasllada al sòcol, la memòria TLS en espai d'usuari baixa a 0 i els emissors sense còpia com `send_file` poden actuar directament sobre la connexió xifrada. `ktls_compiled()` informa en temps de compilació si la construcció actual té aquesta capacitat, sense detectar el nucli.

## Avaluació de rendiment

${ ./bench.md }

## Característiques principals

- Màquinari d'estat sense tamponeig: la connexió només conserva l'estat de rustls i la taula de claus, sense doble tamponeig de registres expandible.
- Ocupació zero en oci: la finestra de xifra (`rx_buf`) i el text en clar provisional (`PlainBuf`) són dos blocs independents sol·licitats sota demanda; un cop buidats o en oci, es retornen immediatament a `BufPool` i `live_block_cnt` torna a 0; la finestra de xifra creix sota demanda a partir de 4 KB.
- Lectura i escriptura per flux a nivell de registre: cada operació de lectura processa un únic registre; les escriptures amb búfers grans es divideixen automàticament en diversos registres i s’envien agrupades en una sola crida fins a un màxim de 64 KB. El text xifrat agrupat s’escriu com un únic bloc de piscina mitjançant una única crida a `write_all`, mentre que el text en clar residual dels búfers petits queda emmagatzemat temporalment fins a la lectura següent. Quan la finestra d’emmagatzematge temporal també s’omple, els registres ja desxifrats internament per rustls també queden reservats per a la lectura següent i no passen a esperar la transmissió.
- Tancament a mig camí net: el `shutdown` de la via en espai d'usuari primer envia `close_notify` i després tanca la direcció d'escriptura subjacent; quan la part contrària tanca, la lectura retorna 0, i en cas de truncament es genera `UnexpectedEof`.
- Descàrrega al nucli: amb la característica `ktls`, el transport informa de `ktls_supported()` i del descriptor nu mitjançant `AsKtlsFd`; quan el protocol de mà s'ha completat i no queden dades residuals, les claus es lliuren a `install_ktls` del controlador perquè instal·li kTLS. Si el transport o el nucli no ho admeten, es continua de forma transparent en espai d'usuari. Aquest crate no depèn directament de `hio_linux_sys`.
- Transmissió transparent i sense acoblament: `TlsStream` reenvia `AsDriverSock` i `hio_fs::send_file` pot escriure directament sobre el flux TLS; aquest crate no s'acobla directament a la característica d'escolta per lots en inactivitat, i el cridant pot recuperar el `TcpStream` subjacent i `TlsState` mitjançant `into_parts` / `from_parts` quan no hi ha activitat, per confiar-los a `hio_tcp::idle::IdleTcpSet`.
- Negociació ALPN: `alpn_protocol` retorna el protocol d'aplicació seleccionat durant el protocol de mà; l'emmagatzematge compacte de 16 bytes incorpora en línia els protocols habituals i els personalitzats de fins a 14 bytes, i els protocols més llargs reverteixen automàticament a un emmagatzematge extern. Després de la descàrrega al nucli, `TlsStream`, `TlsSplit` i `TlsState` es mantenen íntegres.
- Fidelitat dels errors: `TlsError::Io` conté directament `hio_trait::IoError`; el tipus d'error subjacent i el codi original no es perden en la correspondència amb `io::Error`, i la conversió no reserva memòria.
- Divisió full-duplex: `into_split_with` divideix la connexió en `TlsReadHalf` i `TlsWriteHalf` segons el tancament que proporciona el cridant; ambdós es desreferencien a `TlsSplit<R, W>`, comparteixen el mateix estat TLS i cadascuna de les dues direccions disposa d'una porta d'un sol nucli, de manera que la lectura i l'escriptura poden avançar simultàniament. `TlsSplit` ofereix `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`.

## Semàntica després del desplaçament al nucli

Un cop la protecció de registres es lliura al nucli, l'espai d'usuari ja no analitza cap registre TLS, cosa que genera tres diferències:

- La ruta Linux kTLS reconeix i consumeix l'alerta TLS `close_notify` de 2 bytes; converteix l'`EIO` produït per un tancament normal de l'altra banda en un EOF `Ok(0)` sense perdre la resta d'`EIO` reals. Els altres registres de control no gestionats (com `NewSessionTicket` de TLS 1.3) continuen exposant-se mitjançant `EIO`; en un servidor amb descàrrega, si l'altra banda llegeix amb `recv` o `read` normals, cal establir `send_tls13_tickets = 0`.
- El nucli no pot emetre proactivament `close_notify`; el `shutdown` desplaçat al nucli només realitza un tancament a mig camí de TCP.
- `KeyUpdate` i la memòria cau de tiquets de sessió s'alliberen juntament amb la màquina d'estats en espai d'usuari. El nucli desxifra els registres, de manera que `KeyUpdate` i `NewSessionTicket` no tornen a l'espai d'usuari; a més, kTLS no disposa d'una interfície per instal·lar claus noves. Per tant, una connexió descarregada no segueix els `KeyUpdate` ni controla el límit de confidencialitat de les suites criptogràfics; les connexions de llarga durada s'han de reconstruir abans d'arribar a aquest límit o bé mantenir-se en TLS d'espai d'usuari.

## Estructura dels fitxers

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` i `KtlsState`. Es divideixen per responsabilitat en `connector.rs` (punts d'entrada de client i servidor), `state.rs` (màquina d'estats i finestres de registres), `record/` (xifratge i desxifratge de registres: `mod.rs` distribueix, `decrypt.rs` desxifra, `encrypt.rs` xifra), `drive.rs` (controlador de transport), `rw.rs` (transport de lectura i escriptura), `handshake.rs` (protocol de mà, actualització i tancament), `split.rs` (`TlsSplit` i les meitats de lectura i escriptura), `sni.rs` (detecció incremental de SNI en ClientHello i analitzador per talls), `ktls.rs` (descàrrega al nucli) i `idle.rs` (punts d'entrada per a `TlsState` i operacions de muntatge i desmuntatge).
- `src/ktls.rs`: conversió en Rust pur de les claus de trànsit a `KtlsKey`; la detecció de descàrrega i la instal·lació al sòcol formen part del contracte de transport d'`AsKtlsFd`, i aquest crate no defineix cap paquet de plataforma.
- `src/error.rs`: `TlsError` i la seva correspondència amb `io::Error`; la variant `Io` conserva íntegrament `hio_trait::IoError`.
- `examples/tls_echo.rs`: demostració completa del protocol de mà, l'eco i el tancament; `examples/sni_resolver.rs` demostra un protocol de mà configurat mitjançant una funció de retrocrida per a la resolució de SNI.

## Ús i interfícies

El client utilitza `TlsConnector::connect` i el servidor, `TlsAcceptor::accept`. Tots dos accepten qualsevol flux que implementi `TlsIo` i es poden clonar; el `Rc<BufPool>` passat durant la construcció proporciona la finestra de cada flux i comparteix amb el búfer central el mateix sistema de recuperació d'1 Hz.

En una construcció normal, `TlsIo` equival a `AsyncReadRentVec + AsyncWriteRentVec`; en Linux amb `ktls` activat, també requereix `AsKtlsFd`. `TlsStream::get_ref` pren en préstec el transport subjacent.

Quan el certificat canvia segons el SNI, utilitzeu `TlsAcceptor::accept_with_resolver`. Llegeix el primer ClientHello en un bloc de la piscina, espera la resposta de la resolució amb el nom d'hoste que proporciona el client i després passa el mateix bloc a l'intercanvi de claus, de manera que no es torna a llegir el xifrat. Si la resposta de la resolució retorna `None`, la connexió es tanca amb `TlsError::NoCertificate`.

L'exemple següent correspon a `examples/sni_resolver.rs`:

```rust
//! Resol la configuració del servidor a partir del SNI d'una connexió TLS simulada.
//!
//! El certificat es genera dins del procés; la resposta de la resolució pot veure el nom d'hoste que proporciona el client, i el servidor llegeix una càrrega útil abans
//! de tancar la connexió. Tot el procés s'executa sobre un backend de memòria determinista.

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

/// Nom del servidor incrustat en el certificat auto-signat.
const SERVER_NAME: &str = "tenant.example.com";

/// Bytes enviats pel client.
const PAYLOAD: &[u8] = b"ping";

/// Configuracions del client i del servidor que generen el mateix certificat auto-signat.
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

`parse_client_hello_sni` exposa el mateix analitzador de trams perquè el flux `CRYPTO` de QUIC el pugui reutilitzar: rep el cos de l'intercanvi de claus del ClientHello (sense el byte de tipus ni els tres bytes de longitud) i n'extreu el primer nom DNS.

La política de memòria cau correspon a qui fa la crida; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ofereix una memòria cau de certificats per nucli sobre aquest punt d'extensió.

Per activar el desplaçament al nucli, primer s'habilita l'extracció de claus i després s'activa el trets `ktls` en la compilació per a Linux:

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

## Estats de descàrrega al nucli

`TlsStream::ktls_state()` indica fins a quin punt ha avançat aquesta connexió; `is_ktls_offloaded()` equival a `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: encara s'utilitza TLS en espai d'usuari; la compilació no inclou `ktls`, la capa de transport no pot obtenir el descripteur nu, el nucli no té el mòdul `tls` o la màquina d'estats en espai d'usuari encara conté registres pendents;
- `CipherUnsupported`: el conjunt de xifratge negociat no té cap format de registre al nucli; encara que el nucli pugui descarregar altres conjunts, la connexió roman en espai d'usuari;
- `Offloaded`: el nucli ha assumit la protecció dels registres i la màquina d'estats en espai d'usuari ja s'ha alliberat;
- `Failed`: el lliurament de claus ja ha pres el control de la màquina d'estats en espai d'usuari, però la instal·lació ha fallat; a partir d'ara, la connexió genera l'error `ConnectionAborted`.

`hio_trait::Cap::ktls` descriu «què és disponible durant la compilació i la detecció», mentre que `KtlsState` descriu «fins a quin punt ha avançat efectivament aquest flux»; no cal confondre'ls. `USER_TLS_SIZE` és el límit màxim en bytes d'una màquina d'estats TLS en espai d'usuari; `user_tls_size` retorna l'espai ocupat actualment per aquest flux i, després de la descàrrega, retorna 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` i `ktls_key_of_raw` exposen la conversió entre la versió de rustls, el conjunt de xifratge i les claus de trànsit i la representació de kTLS; només s'utilitzen per configurar els paràmetres d'instal·lació del costat del controlador.

Un cop establerts els `alpn_protocols` a la configuració de rustls, es pot consultar el resultat de la negociació al final del compliment de mans:

```rust
let proto = tls.alpn_protocol();
```

## Divisió de lectura i escriptura

Un cop completat el compliment de mans, es pot dividir `TlsStream` en dues meitats perquè la lectura i l'escriptura avancin cadascuna per separat:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` només accepta un `FnOnce(S) -> (R, W)`, de manera que la capa TLS no depèn d'un tipus de socket concret; qualsevol tancament que pugui dividir el transport és vàlid.

Les dues meitats comparteixen l'estat TLS i els panys mononuclis de les dues direccions: llegir xifra ocupa només el pany de lectura, emetre un registre ocupa només el pany d'escriptura, i mentre un extrem espera la xarxa, l'altre encara pot emetre. Cada meitat ofereix `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`. L'ALPN després de la divisió es respon amb una memòria cau d'un byte; els protocols diferents de `h2` i `http/1.1` només els informa `TlsStream` abans de la divisió.

El següent exemple complet i executable correspon a `examples/tls_echo.rs`:

```rust
//! Echo una càrrega útil mitjançant un oient TLS i un client TLS.
//!
//! El programa s'executa sobre un backend de memòria determinista: el certificat es genera dins del procés i l'intercanvi de claus de tots dos extrems avança mitjançant sondejos
//! efectuats per un únic executor; per tant, la longitud de la càrrega útil imprimida és la mateixa en qualsevol plataforma.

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

/// Nom del servidor incrustat en el certificat auto-signat.
const SERVER_NAME: &str = "localhost";

/// Nombre de bytes que el client envia i espera rebre de tornada.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Configuracions del client i del servidor que generen el mateix certificat auto-signat.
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
    // El servidor accepta una connexió, llegeix una càrrega útil i la retorna tal com és.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // El client es tanca primer; fins aleshores, les dades echo encara es poden llegir.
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

    // L'avís de tancament del client finalitza la lectura del servidor, que abans de tancar la transmissió
    // envia el seu propi avís de tancament.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detalls de l'avaluació de rendiment

${ ./bench/detail.md }
