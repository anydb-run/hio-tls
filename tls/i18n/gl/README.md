# hio_tls

Capa de TLS de hio. Impre directa a máquina de estados sen buffer de [rustls](https://docs.rs/rustls), que funciona sobre calquera fluxo `AsyncReadRentVec + AsyncWriteRentVec`, sen manter un buffer permanente de envío e recepción de 16 KB por conexión.

Despois de ler o texto cifrado nun bloque do conxunto de búferes, rustls procésao no mesmo lugar; o texto simple descifrado escríbese directamente no búfer do chamador e o bloque devólvese ao conxunto en canto se esgota. As conexións inactivas mantidas abertas non ocupan ningún bloque de búfer e a máquina de estados en espazo de usuario ocupa uns 1,2 KB.

Non se activan as funcións por defecto. En Linux, ao activar `ktls`, en rematar o aperto de mans, as claves de envío e recepción entréganse ao núcleo: a protección de rexistros transpórtase ao socket, a memoria TLS en espazo de usuario redúcese a 0, e emisores sen copia como `send_file` poden actuar directamente sobre a conexión cifrada. `ktls_compiled()` informa en tempo de compilación se a compilación actual posúe esta capacidade, sen sondar o núcleo.

## Avaliación de rendemento

${ ./bench.md }

## Características principais

- Máquina de estados sen búferes: a conexión só conserva o estado de rustls e a táboa de claves, sen búferes duplos de rexistros que poidan crecer.
- Ocupación cero en inactividade: a ventá de texto cifrado (`rx_buf`) e o texto simple temporal (`PlainBuf`) son dous bloques independentes que se solicitan segundo sexa necesario; cada un devólvese inmediatamente a `BufPool` cando se baleira ou queda inactivo e `live_block_cnt` volve a 0; a ventá de texto cifrado medra segundo sexa necesario a partir de 4 KB.
- Lectura e escritura por fluxos a nivel de rexistro: cada lectura procesa un único rexistro; as escritas con búfers grandes divídense automaticamente en varios rexistros e envíanse en lote dentro da mesma chamada, ata un máximo de 64 KB. O texto cifrado resultante do lote escríbese como un único bloque do grupo mediante unha única chamada a `write_all`, mentres que o texto claro remanente dos búferes pequenos almacénase temporalmente para a seguinte lectura. Cando tamén se enche a xanela de almacenamento temporal, os rexistros descifrados internamente por rustls agardan igualmente á seguinte lectura, en lugar de pasar a agardar pola transmisión.
- Semipeche limpo: na ruta en espazo de usuario, `shutdown` envía primeiro `close_notify` e despois pecha a dirección de escritura subxacente; cando o extremo remoto pecha, a lectura devolve 0 e, se hai truncamento, informa de `UnexpectedEof`.
- Descarga ao núcleo: baixo a función `ktls`, o `AsKtlsFd` do transporte informa de `ktls_supported()` e do descriptor nudo; cando o aperto de mans remata sen datos residuais, as claves entréganse ao `install_ktls` do controlador, que instala o kTLS. Se o transporte ou o núcleo non o soportan, permánense sen problemas en espazo de usuario. Este crate non depende directamente de `hio_linux_sys`.
- Pasada transparente e acoplamento cero: `TlsStream` reenvía `AsDriverSock`, e `hio_fs::send_file` pode escribir directamente no fluxo TLS; este crate non acopla directamente a función de escucha por lotes en espera, e o chamador pode recuperar o `TcpStream` e o `TlsState` subxacentes en estado de espera mediante `into_parts` / `from_parts` e entregalo a `hio_tcp::idle::IdleTcpSet`.
- Negociación ALPN: `alpn_protocol` devolve o protocolo de aplicación seleccionado no aperto de mans; o almacenamento compacto de 16 bytes inclúe en liña os protocolos comúns e os personalizados de ata 14 bytes, e os protocolos máis longos devolven automaticamente a un almacenamento de caixa fina; `TlsStream`, `TlsSplit` e `TlsState` consérvanse íntegros despois da descarga ao núcleo.
- Fidelidade de erros: `TlsError::Io` transporte directamente `hio_trait::IoError`; o tipo de erro subxacente e o código orixinal non se perden ao mapear a `io::Error`, e a conversión non realiza asignacións.
- División en dúas direccións: `into_split_with` divide a conexión en `TlsReadHalf` e `TlsWriteHalf` segundo o peche que fornecese o chamador; ambos dereferencian a `TlsSplit<R, W>`, comparten o mesmo estado TLS, cun peche de un só núcleo por dirección, e a lectura e a escritura poden avanzar ao mesmo tempo. `TlsSplit` ofrece `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`.

## Semántica despois da descarga no kernel

Unha vez que a protección dos rexistros pasa ao kernel, o espazo de usuario xa non analiza ningún rexistro TLS, o que produce tres diferenzas:

- A ruta de kTLS en Linux identifica e consome a alerta TLS `close_notify` de 2 bytes, converte limpiamente o `EIO` xerado polo peche normal da contraparte nun EOF `Ok(0)` e conserva os `EIO` reais restantes; outros rexistros de control non procesados (como `NewSessionTicket` de TLS 1.3) expónense aínda mediante `EIO`; nun servidor descargado, se a contraparte le con `recv`/`read` ordinarios, debe establecerse `send_tls13_tickets = 0`.
- O kernel non pode enviar `close_notify` por iniciativa propia, polo que `shutdown` despois da descarga só realiza un semipeche de TCP.
- A caché de `KeyUpdate` e billetes de sesión libérase xunto coa máquina de estados de espazo de usuario. O núcleo descifra os rexistros; `KeyUpdate` e `NewSessionTicket` non volven ao espazo de usuario, e kTLS non ten interface para instalar novas claves, polo que as conexións descargadas non seguen `KeyUpdate` nin seguen o límite de confidencialidade do conxunto de cifrado; as conexións de lonxo prazo deben reconstruírses por elas mesmas antes de alcanzar o límite, ou manterse en TLS de espazo de usuario.

## Disposición de ficheiros

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` e `KtlsState`. Divididos por responsabilidade en `connector.rs` (entradas de cliente e servidor), `state.rs` (máquina de estados e xanela de rexistros), `record/` (cifrado e descifrado de rexistros: `mod.rs` despacha, `decrypt.rs` descifra, `encrypt.rs` cifra), `drive.rs` (control do transporte), `rw.rs` (lectura e escritura de transporte), `handshake.rs` (aperto de mans, refresco e peche), `split.rs` (`TlsSplit` e metades de lectura/escritura), `sni.rs` (snif incremental de SNI en ClientHello e analisador de froixas), `ktls.rs` (descarga ao núcleo), `idle.rs` (`TlsState` e entradas de desmontaxe e montaxe).
- `src/ktls.rs`: conversión en Rust puro das claves de tráfico a `KtlsKey`; a detección de descarga e a instalación do socket pertencen ao contrato de transporte `AsKtlsFd`, e este crate non denomina paquetes de plataforma.
- `src/error.rs`: `TlsError` e o mapeo a `io::Error`; a variante `Io` conserva `hio_trait::IoError` tal cal.
- `examples/tls_echo.rs`: demostración completa do aperto de mans, eco e peche; `examples/sni_resolver.rs` demostra un aperto de mans no que a configuración se fornece mediante a chamada posterior de análise de SNI.

## Uso e interface

O cliente usa `TlsConnector::connect` e o servidor usa `TlsAcceptor::accept`. Ambos aceptan calquera fluxo que implemente `TlsIo` e poden clonarse; o `Rc<BufPool>` pasado na construción proporciona a xanela de cada fluxo e comparte co buffer central o mesmo conxunto de recuperación a 1 Hz.

`TlsIo` é equivalente a `AsyncReadRentVec + AsyncWriteRentVec` nas compilacións ordinarias; en Linux con `ktls` activado, require ademais `AsKtlsFd`. `TlsStream::get_ref` toma por referencia o transporte subxacente.

Cando o certificado cambia segundo o SNI, utilízase `TlsAcceptor::accept_with_resolver`. Este lê o primeiro ClientHello nun bloque de caché, agarda pola devolución de chamada da resolución co nome de host proporcionado polo cliente e, a continuación, pasa o mesmo bloque ao manllevo, polo que non se volve ler o texto cifrado. Se a devolución de chamada retorna `None`, a conexión remata con `TlsError::NoCertificate`.

O seguinte exemplo corresponde a `examples/sni_resolver.rs`:

```rust
//! Resólvese a configuración do servidor a partir do SNI dunha conexión TLS simulada.
//!
//! O certificado xérase dentro do proceso; a devolución de chamada de resolución pode acceder ao nome de host do cliente, e o servidor, tras ler unha carga útil,
//! pecha a conexión. Todo o proceso execútase nun backend de memoria determinista.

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

/// Nome do servidor incluído no certificado autoasinado.
const SERVER_NAME: &str = "tenant.example.com";

/// Bytes enviados polo cliente.
const PAYLOAD: &[u8] = b"ping";

/// Configuracións do cliente e do servidor que comparten o mesmo certificado autoasinado.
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

`parse_client_hello_sni` expón o mesmo analizador de segmentos para que o fluxo `CRYPTO` de QUIC o reutilice: recebe o corpo do manllevo dun ClientHello (sen o byte de tipo nin os tres bytes de lonxitude) e extrae o primeiro nome DNS.

A estratexia de caché corre a cargo do chamador; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ofrece, sobre este gancho, unha caché de certificados dunha soa CPU.

Para activar a descarga no kernel, primeiro hai que activar a extracción de claves e despois habilitar a característica `ktls` na compilación para Linux:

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

## Estado de descarga ao núcleo

`TlsStream::ktls_state()` indica ata que punto avanzou esta conexión; `is_ktls_offloaded()` equivale a `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: aínda se emprega TLS no espazo de usuario: a compilación non inclúe `ktls`, a transmisión non pode obter un descritor bruto, o núcleo non dispón do módulo `tls` ou a máquina de estados do espazo de usuario aínda ten rexistros pendentes por procesar;
- `CipherUnsupported`: o conxunto de cifrado negociado non dispón dun formato de rexistro para o núcleo; aínda que o núcleo poida descargar outros conxuntos, a conexión permanece no espazo de usuario;
- `Offloaded`: o núcleo asumiu a protección dos rexistros e a máquina de estados do espazo de usuario xa foi liberada;
- `Failed`: a transferencia de claves xa retirou a máquina de estados do espazo de usuario, pero a instalación fallou; a partir de entón, a conexión rexistra un erro `ConnectionAborted`.

`hio_trait::Cap::ktls` describe «o que está dispoñible durante a compilación e a detección», mentres que `KtlsState` describe «ata que punto avanzou realmente este fluxo»; non se deben confundir. `USER_TLS_SIZE` é o límite superior en bytes dunha máquina de estados de conexión no espazo de usuario; `user_tls_size` retorna o tamaño que ocupa actualmente o fluxo e, tras a descarga, é 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` e `ktls_key_of_raw` expoñen a versión de rustls, o conxunto de cifrado e as claves de tráfico, así como as súas conversións á representación de kTLS; só se utilizan ao construír os parámetros de instalación do lado do controlador.

Despois de configurar `alpn_protocols` na configuración de rustls, pódese consultar o resultado da negociación en canto esta remata:

```rust
let proto = tls.alpn_protocol();
```

## División da lectura e a escritura

Unha vez rematada a negociación, pódese dividir `TlsStream` en dúas mitades para que a lectura e a escritura avancen de forma independente:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` só acepta un `FnOnce(S) -> (R, W)`, polo que a capa TLS non depende dun tipo de socket concreto e serve calquera closure que poida dividir o transporte.

As dúas mitades comparten o estado TLS e as portas dun só núcleo das dúas direccións: a lectura de texto cifrado só ocupa a porta de lectura e o envío de rexistros só ocupa a de escritura, polo que unha metade pode seguir enviando mentres a outra espera pola rede. Cada metade ofrece `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`. Despois da división, a consulta de ALPN respóndese desde unha caché dun byte; os protocolos distintos de `h2` e `http/1.1` só os informa `TlsStream` antes da división.

O seguinte exemplo completo e executable corresponde a `examples/tls_echo.rs`:

```rust
//! Ecoa unha carga útil mediante un escoitador TLS e un cliente TLS.
//!
//! O programa execútase nun backend de memoria determinista: o certificado xérase dentro do proceso e o manllevo de ambos os extremos é avanzado mediante sondeo por un executor dunha soa CPU,
//! polo que a lonxitude da carga útil impresa é a mesma en todas as plataformas.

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

/// Nome do servidor incluído no certificado autoasinado.
const SERVER_NAME: &str = "localhost";

/// Número de bytes que o cliente envía e agarda recibir de volta.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Configuracións do cliente e do servidor que comparten o mesmo certificado autoasinado.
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
    // O servidor acepta unha conexión, lê unha carga útil e devólvea tal cal.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // O cliente pecha primeiro; ata ese momento, os datos ecoados seguen sendo legibles.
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

    // A notificación de peche do cliente pon fin á lectura do servidor, que, antes de pechar a transmisión,
    // emite a súa propia notificación de peche.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detalles da avaliación de rendemento

${ ./bench/detail.md }
