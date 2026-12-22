# hio_tls

La capa TLS de hio. Impulsa directamente la máquina de estados sin búfer de [rustls](https://docs.rs/rustls) y se ejecuta sobre cualquier flujo que implemente `AsyncReadRentVec + AsyncWriteRentVec`, eliminando la necesidad de mantener búferes de envío y recepción de 16 KB por conexión.

Después de leer el texto cifrado en un bloque del pool de búferes, se entrega in situ a rustls para su procesamiento; el texto claro descifrado se escribe directamente en el búfer del llamante. Cuando el bloque se agota, se devuelve de inmediato al pool. Las conexiones de keepalive en estado inactivo no ocupan ningún bloque de búfer, y la máquina de estados en el espacio de usuario ocupa aproximadamente 1,2 KB.

La característica no está habilitada por defecto. En Linux, al activar `ktls`, una vez completado el handshake se entregan las claves de envío y recepción al kernel: la protección de registros se traslada al socket, la memoria TLS en espacio de usuario se reduce a 0 y los transmisores sin copia como `send_file` pueden operar directamente sobre la conexión ya cifrada. `ktls_compiled()` informa en tiempo de compilación si la construcción actual admite esta capacidad, sin sondear el kernel.

## Evaluación de rendimiento

${ ./bench.md }

## Características principales

- Máquina de estados sin búfer: la conexión solo conserva el estado y la tabla de claves de rustls, sin búfer doble de registros que pueda crecer.
- Consumo cero en estado inactivo: la ventana de texto cifrado (`rx_buf`) y el búfer temporal de texto claro (`PlainBuf`) son dos bloques independientes que se solicitan según necesidad; cada uno, al vaciarse o quedar inactivo, se devuelve de inmediato a `BufPool`, y `live_block_cnt` vuelve a 0. La ventana de texto cifrado crece según necesidad desde 4 KB.
- Lectura y escritura por flujos a nivel de registro: cada lectura procesa un solo registro; las escrituras con búferes grandes se dividen automáticamente en varios registros y se envían en lote dentro de una única llamada, hasta un máximo de 64 KB. El texto cifrado resultante del lote se escribe como un único bloque de búfer mediante una sola llamada a `write_all`. El texto plano restante de los búferes pequeños se almacena temporalmente hasta la siguiente lectura; cuando la ventana de almacenamiento temporal también se llena, los registros ya descifrados internamente por rustls se mantienen igualmente para la siguiente lectura, sin pasar a esperar a que se completen las transmisiones.
- Cierre parcial limpio: `shutdown` en la ruta del espacio de usuario envía primero `close_notify` y luego cierra la dirección de escritura subyacente; después de que el otro extremo cierra, la lectura devuelve 0, y si hay truncamiento, se reporta `UnexpectedEof`.
- Descarga al kernel: con la característica `ktls`, el `AsKtlsFd` del transporte informa de `ktls_supported()` y del descriptor sin envolver; cuando el handshake se completa y no quedan datos pendientes, las claves se entregan a `install_ktls` del controlador, que instala kTLS. Si el transporte o el kernel no lo admiten, se permanece transparentemente en espacio de usuario. Este crate no depende directamente de `hio_linux_sys`.
- Transparencia y desacoplamiento: `TlsStream` reenvía `AsDriverSock` y `hio_fs::send_file` puede escribir directamente sobre el flujo TLS. Este crate no se acopla directamente a la característica de escucha por lotes en inactividad; el llamador puede, al estar inactivo, recuperar el `TcpStream` subyacente y el `TlsState` mediante `into_parts` / `from_parts` y delegar su gestión a `hio_tcp::idle::IdleTcpSet`.
- Negociación ALPN: `alpn_protocol` devuelve el protocolo de aplicación seleccionado durante el handshake. El almacenamiento compacto de 16 bytes admite de forma inline protocolos habituales y personalizados de hasta 14 bytes; los protocolos más largos recurren automáticamente a un almacenamiento de caja delgada. Tras la descarga al kernel, `TlsStream`, `TlsSplit` y `TlsState` se conservan intactos.
- Fidelidad de errores: `TlsError::Io` transporta directamente `hio_trait::IoError`; el tipo de error subyacente y su código original no se pierden al mapearse a `io::Error`, y la conversión no realiza asignaciones.
- División full-duplex: `into_split_with` divide la conexión en `TlsReadHalf` y `TlsWriteHalf` mediante un closure proporcionado por el llamador. Ambas se desreferencian a `TlsSplit<R, W>`, comparten el mismo estado TLS y disponen de una puerta de un solo núcleo por dirección, de modo que la lectura y la escritura pueden avanzar simultáneamente. `TlsSplit` ofrece `is_ktls_offloaded`, `user_tls_size` y `alpn_protocol`.

## Semántica después del desplazamiento al kernel

Después de transferir la protección de registros al kernel, el espacio de usuario ya no analiza ningún registro TLS, lo que produce tres diferencias:

- La ruta Linux kTLS reconoce y consume la alerta TLS `close_notify` de 2 bytes, convirtiendo limpiamente el `EIO` generado por un cierre normal del par en un EOF `Ok(0)`, pero conservando los demás `EIO` reales. Los demás registros de control no procesados (como `NewSessionTicket` de TLS 1.3) siguen exponiéndose mediante `EIO`. Si un servidor descargado tiene como par un extremo que lee con `recv`/`read` ordinarios, debe establecer `send_tls13_tickets = 0`.
- El kernel no puede emitir `close_notify` de forma activa; `shutdown` después del desplazamiento al kernel solo realiza un cierre parcial TCP.
- KeyUpdate y el caché de tickets de sesión se liberan junto con la máquina de estados en espacio de usuario. El kernel descifra los registros; `KeyUpdate` y `NewSessionTicket` no regresan al espacio de usuario, y kTLS tampoco dispone de una interfaz para instalar nuevas claves. Por tanto, tras la descarga, la conexión no sigue los `KeyUpdate` ni rastrea el límite de confidencialidad de los suites criptográficos. Las conexiones de larga duración deben reconstruirse antes de alcanzar dicho límite o permanecer en TLS en espacio de usuario.

## Estructura de archivos

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` y `KtlsState`. Se divide por responsabilidades en `connector.rs` (puntos de entrada de cliente y servidor), `state.rs` (máquina de estados y ventana de registros), `record/` (cifrado y descifrado de registros: `mod.rs` distribuye, `decrypt.rs` descifra, `encrypt.rs` cifra), `drive.rs` (controlador de transporte), `rw.rs` (lectura y escritura de transporte), `handshake.rs` (handshake, actualización y cierre), `split.rs` (`TlsSplit` y mitades de lectura/escritura), `sni.rs` (exploración incremental de SNI en ClientHello y analizador por fragmentos), `ktls.rs` (descarga al kernel) e `idle.rs` (puntos de entrada para `TlsState` y su desmontaje).
- `src/ktls.rs`: conversión en Rust puro de las claves de tráfico a `KtlsKey`. La detección de descarga y la instalación en el socket pertenecen al contrato de transporte `AsKtlsFd`; este crate no nombra paquetes específicos de plataforma.
- `src/error.rs`: `TlsError` y su mapeo a `io::Error`; la variante `Io` conserva íntegramente `hio_trait::IoError`.
- `examples/tls_echo.rs`: demostración completa de handshake, eco y cierre; `examples/sni_resolver.rs`: demostración de un handshake cuya configuración es proporcionada mediante un callback de resolución de SNI.

## Uso e interfaces

El cliente utiliza `TlsConnector::connect` y el servidor, `TlsAcceptor::accept`. Ambos aceptan cualquier flujo que implemente `TlsIo` y pueden clonarse; el `Rc<BufPool>` pasado durante la construcción proporciona la ventana de cada flujo y comparte con el búfer principal el mismo sistema de reciclaje de 1 Hz.

En una construcción normal, `TlsIo` equivale a `AsyncReadRentVec + AsyncWriteRentVec`; en Linux y con `ktls` habilitado, también requiere `AsKtlsFd`. `TlsStream::get_ref` toma prestado el transporte subyacente.

Cuando el certificado varía según el SNI, use `TlsAcceptor::accept_with_resolver`. Lee el primer ClientHello en un bloque de la piscina, espera la devolución de llamada de resolución usando el nombre de host proporcionado por el cliente y luego pasa el mismo bloque al handshake, de modo que no se vuelve a leer el texto cifrado. Si la devolución de llamada devuelve `None`, la conexión se cierra con `TlsError::NoCertificate`.

El siguiente ejemplo corresponde a `examples/sni_resolver.rs`:

```rust
//! Resuelve la configuración del servidor a partir del SNI de una conexión TLS simulada.
//!
//! El certificado se genera dentro del proceso; la devolución de llamada de resolución puede acceder al nombre de host del cliente y el servidor lee una carga útil antes
//! de cerrar la conexión. Todo el proceso se ejecuta sobre un backend de memoria determinista.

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

/// Nombre del servidor incluido en el certificado autofirmado.
const SERVER_NAME: &str = "tenant.example.com";

/// Bytes enviados por el cliente.
const PAYLOAD: &[u8] = b"ping";

/// Configuraciones del cliente y del servidor que comparten el mismo certificado autofirmado.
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

`parse_client_hello_sni` expone el mismo analizador de rebanadas para que lo reutilice el flujo `CRYPTO` de QUIC: recibe el cuerpo del handshake del ClientHello (sin el byte de tipo ni los tres bytes de longitud) y extrae el primer nombre DNS.

La política de caché corre a cargo del llamador; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ofrece, sobre este gancho, una caché de certificados por núcleo.

Para activar el desplazamiento al kernel, primero se activa la extracción de claves y luego se habilita la característica `ktls` en la compilación Linux:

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

## Estados de descarga al kernel

`TlsStream::ktls_state()` indica hasta qué punto ha avanzado esta conexión; `is_ktls_offloaded()` equivale a `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: la conexión sigue en TLS de modo usuario —la compilación no incluye `ktls`, la transmisión no puede obtener un descriptor sin procesar, el kernel carece del módulo `tls` o la máquina de estados de modo usuario aún tiene registros pendientes por vaciar;
- `CipherUnsupported`: el conjunto de cifrado negociado no dispone de un formato de registro para el kernel; aunque el kernel pueda descargar otros conjuntos, la conexión permanece en modo usuario;
- `Offloaded`: el kernel ha asumido la protección de los registros y la máquina de estados de modo usuario ya se ha liberado;
- `Failed`: el intercambio de claves ya retiró la máquina de estados de modo usuario, pero la instalación falló; a partir de ese momento la conexión reporta el error `ConnectionAborted`.

`hio_trait::Cap::ktls` describe lo «disponible en tiempo de compilación y detección», mientras que `KtlsState` describe «hasta qué punto ha avanzado realmente este flujo»; no deben confundirse. `USER_TLS_SIZE` es el límite máximo en bytes para una máquina de estados de conexión en modo usuario; `user_tls_size` devuelve el tamaño actual ocupado por ese flujo y, tras la descarga, devuelve 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` y `ktls_key_of_raw` exponen la conversión de la versión de rustls, el conjunto de cifrado y las claves de tráfico a su representación en kTLS; solo se utilizan al construir los parámetros de instalación del lado del controlador.

Después de configurar `alpn_protocols` en la configuración de rustls, una vez que termina el handshake, se puede consultar el resultado de la negociación:

```rust
let proto = tls.alpn_protocol();
```

## Dividir la lectura y la escritura

Después de que se completa el handshake, se puede dividir `TlsStream` en dos mitades para que la lectura y la escritura avancen por separado:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` solo acepta una `FnOnce(S) -> (R, W)`, por lo que la capa TLS no depende de un tipo de socket concreto; cualquier función cerrada capaz de dividir la transmisión es válida.

Ambas mitades comparten el estado TLS y las puertas de un solo núcleo de ambas direcciones: leer texto cifrado solo ocupa la puerta de lectura, y enviar registros solo ocupa la puerta de escritura, por lo que cuando un extremo espera a la red, el otro aún puede enviar. Cada mitad ofrece `is_ktls_offloaded`, `user_tls_size` y `alpn_protocol`. La ALPN después de la división se responde con una caché de un byte; los protocolos distintos de `h2` y `http/1.1` solo los reporta `TlsStream` antes de la división.

El siguiente ejemplo completo y ejecutable corresponde a `examples/tls_echo.rs`:

```rust
//! Eco de una carga útil mediante un escuchador TLS y un cliente TLS.
//!
//! El programa se ejecuta sobre un backend de memoria determinista: el certificado se genera dentro del proceso y el handshake de ambos extremos es impulsado por un único núcleo
//! mediante sondeo; por lo tanto, la longitud de la carga útil impresa es idéntica en cualquier plataforma.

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

/// Nombre del servidor incluido en el certificado autofirmado.
const SERVER_NAME: &str = "localhost";

/// Número de bytes que el cliente envía y espera recibir de vuelta.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Configuraciones del cliente y del servidor que comparten el mismo certificado autofirmado.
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
    // El servidor acepta una conexión, lee una carga útil y la devuelve tal cual.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // El cliente cierra primero; hasta ese momento, los datos eco siguen siendo legibles.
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

    // La notificación de cierre del cliente finaliza la lectura del servidor; este, antes de cerrar la transmisión,
    // emite su propia notificación de cierre.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detalles de la evaluación de rendimiento

${ ./bench/detail.md }
