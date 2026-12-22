[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Chino simplificado](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Caché dinámica de certificados mononúcleo de hio.

El listener TLS o el endpoint QUIC solicita a la caché la configuración del servidor por nombre de host. Un nombre de host frío solo activa una carga, que se completa mediante el `CertLoader` de [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); las solicitudes concurrentes al mismo nombre de host comparten esa carga, y un certificado de dominio genérico cubre todos sus subdominios de un solo nivel con una única copia.

La caché no retiene primitivas entre núcleos: el estado se aloja en `Rc`, `RefCell` y `Cell`. Solo la configuración compartida que exige el constructor de rustls usa `Arc`.

## Características principales

- Carga SNI bajo demanda: a través del contrato asíncrono `CertLoader` de `hio_cert_trait`. El certificado solo se analiza una vez; la clave privada la vincula el proveedor de graviola al certificado hoja, y cada entrada conserva a la vez las configuraciones de servidor para TCP y QUIC.
- Protección contra perforaciones concurrentes: los fallos concurrentes para el mismo nombre de host solo ejecutan una única carga. Cada host tiene un `Notify` que despierta a todos los que esperan; la tabla de cargas en curso tiene un tope y, al liberar una ranura, se despiertan todas las solicitudes en cola; cada carga individual tiene un tiempo de espera.
- Caché negativa independiente: la ausencia de certificado y los que «ya estaban caducados al cargarlos» se almacenan un minuto; los errores transitorios del cargador usan un retroceso más breve, y nunca se llama a `remove`.
- Eliminación S3-FIFO por defecto: las entradas nuevas entran a la cola pequeña, las reutilizadas ascienden a la cola principal y el escaneo puro no contamina la cola principal; también puede elegirse LRU, y `max_cert_cnt` limita el número de entradas por host.
- La caducidad tiene dos vías: al acceder a una entrada cuyo `not_after` ya ha vencido, se elimina, se notifica al cargador y se recarga una vez; si la recarga sigue devolviendo un certificado caducado, se notifica de nuevo y se escribe en la caché negativa. Cada núcleo tiene un task de escaneo que elimina las entradas que caducarán en el día, notifica los certificados ya caducados y limpia las entradas inactivas y la caché negativa.
- Un certificado de dominio genérico cubre todos los subdominios de un solo nivel; el dominio de nivel superior se resuelve por separado. El certificado de ámbito por defecto responde a cualquier host, incluidos los clientes que no envían SNI.
- `resolve_tcp` y `resolve_quic` comparten la misma entrada, pero devuelven las configuraciones con sus listas ALPN respectivas; antes de que otros núcleos publiquen certificados renovados, se puede usar `invalidate` para descartar ese host, su respuesta negativa y la entrada predeterminada compartida. La entrada predeterminada sirve a todos los hosts, por lo que los demás que dependan de ella volverán a cargarla en la siguiente resolución.
- El periodo de validez del certificado hoja lo analiza un lector DER en Rust puro, compatible con `UTCTime` y `GeneralizedTime` de RFC 5280; la huella del certificado hoja usa SHA-256 de graviola.
- Mediante `ExecClock`, lee directamente el reloj de pared de granularidad gruesa en caché del ejecutor `hio` actual (con retroceso al reloj del sistema si no hay entorno de ejecución), evitando llamadas al sistema frecuentes en las rutas de negociación y escaneo.
- Submódulos públicos `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) y `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), para reutilización por los consumidores aguas abajo en el parseo de certificados, la configuración del servidor kTLS y la verificación de confianza del cliente con `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Configuración

Estrategia inicial de `CertStoreCfg::new`:

- Por defecto se usa `EvictPolicy::S3Fifo`.
- Las entradas de dominio exacto y genérico tienen un límite de cantidad; por defecto no se activa la vida útil de inactividad.
- Las cargas en curso tienen un límite de cantidad y cada carga tiene un tiempo de espera.
- Las respuestas negativas tienen una vida útil; los fallos transitorios usan una vida útil más corta, y ambos tienen límites de cantidad independientes.
- Cuánto antes de la caducidad elimina el escaneo una entrada, y el intervalo entre escaneos en segundo plano.
- Las listas ALPN de TCP y QUIC están vacías por defecto

## Uso

El siguiente ejemplo corresponde a `examples/static_cert.rs`.

```rust
//! Proporciona el mismo certificado de fixture para TCP y QUIC a través de la caché.
//!
//! El ámbito predeterminado responde tanto a los hosts con nombre como a los clientes que no envían SNI,
//! La caché construye las configuraciones de servidor TCP y QUIC con sus respectivas listas ALPN a partir de una única carga.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]

use std::error::Error;

use hio::rt::Runtime;
use hio_cert::{CertStore, CertStoreCfg, StaticCert, SystemClock};
use hio_cert_trait::{CertBundle, CertScope};

fn main() -> Result<(), Box<dyn Error>> {
  let bundle = CertBundle::der(
    vec![hio_fixture::LOCALHOST_CERT_DER.to_vec().into_boxed_slice()],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  )
  .with_scope(CertScope::Default);
  let store = CertStore::new(
    StaticCert::new(bundle),
    SystemClock,
    CertStoreCfg::new()
      .with_alpn_tcp(vec![b"h2".to_vec(), b"http/1.1".to_vec()])
      .with_alpn_quic(vec![b"h3".to_vec()]),
  );

  Runtime::new()?.block_on(async {
    let tcp = store
      .resolve_tcp(Some("localhost"))
      .await
      .expect("tcp configuration");
    let quic = store.resolve_quic(None).await.expect("quic configuration");
    println!(
      "tcp ALPN {:?}, quic ALPN {:?}",
      tcp.alpn_protocols, quic.alpn_protocols
    );
  });
  Ok(())
}
```
