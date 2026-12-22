[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Chinés simplificado](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Cache dinámica de certificados dun só nú de hio.

Os listeners TLS ou os puntos extremos QUIC solicitan á cache a configuración de servidor segundo o nome do equipo. Un nome froio só dispara unha carga, que se completa mediante o `CertLoader` de [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); as solicitudes simultáneas do mesmo nome comparten esta carga, e un certificado de dominio xenérico cubre todas as súas subdominios de nivel único con unha soa copia.

A cache non retén primitivas entre nús: o estado colócase en `Rc`, `RefCell` e `Cell`. Só a configuración compartida que exixe o construtor de rustls emprega `Arc`.

## Características principais

- Carga SNI baixo demanda: cargase mediante o contrato asíncrono `CertLoader` de `hio_cert_trait`. Os certificados só se analizan unha vez; a chave privada emparéase co certificado follá polo provedor de graviola, e cada entrada retén tanto a configuración de servidor TCP como a QUIC.
- Protección contra estampida concurrente: os fallos simultáneos de caché para un mesmo nome de host só executan unha única carga. Un `Notify` por host esperta a todos os agardadores; a táboa de cargas en curso ten un límite máximo e, ao liberar un espazo, espértanse todas as solicitudes en cola; cada carga dispón dun tempo de espera.
- Cache negativa independente: os casos sen certificado e os «xa caducados na carga» cachéanse durante un minuto; os erros transitorios do cargador usan un receso máis curto e nunca invocan `remove`.
- Descarte S3-FIFO por defecto: as novas entradas entran na cola pequena, as reutilizadas ascenden á cola principal e un escaneo puro non contamina a cola principal; tamén se pode escoller LRU, e `max_cert_cnt` limita o número de entradas por equipo.
- Hai dous camiños de caducidade: ao atopar unha entrada que superou `not_after`, elimínase, infórmase ao cargador e recárgase unha vez; se a recarga segue sendo un certificado caducado, infórmase de novo e escríbase na cache negativa. Un coroutine de escaneo por nú elimina as entradas que caducarán nun día, informa dos certificados xa caducados e limpa as entradas ociosas e a cache negativa.
- Os certificados de dominio xenérico cubren todos os subdominios de nivel único; o dominio de nivel superior resólvese de xeito independente. O certificado de alcance por defecto responde a calquera equipo, incluíndo os clientes que non envían SNI.
- `resolve_tcp` e `resolve_quic` comparten o mesmo conxunto de entradas, pero devolven configuracións coas súas respectivas listas ALPN; antes de que outros núcleos publiquen certificados renovados, pódese usar `invalidate` para descartar ese host, as súas respostas negativas e a entrada predeterminada compartida. A entrada predeterminada serve a todos os hosts, polo que os demais que dependan dela tamén a recargarán na seguinte resolución.
- O prazo de validade do certificado follá analízase cun lector DER en Rust puro, que admite `UTCTime` e `GeneralizedTime` do RFC 5280; a pegada do certificado follá emprega SHA-256 de graviola.
- Mediante `ExecClock`, lerase directamente o reloxo de parede de granularidade groseira almacenado en caché polo executor `hio` actual (se non hai tempo de execución, recórrese ao reloxo do sistema), evitando chamadas ao sistema frecuentes nas rutas de apertas e escaneo.
- Expóñese o submódulo `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) e o submódulo `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), para que os compoñentes descendentes reutilicen a análise de certificados, a configuración do servidor kTLS e a verificación de confianza do cliente mediante `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Configuración

Estratexia inicial de `CertStoreCfg::new`:

- Úsase `EvictPolicy::S3Fifo` por defecto.
- As entradas exactas e as de dominio xenérico teñen un límite de cantidade; o tempo de vida ociosa non se activa por defecto.
- As cargas en proceso teñen un límite de cantidade e cada carga ten un tempo de espera.
- As respostas negativas teñen un tempo de vida; os fallos transitorios usan un tempo máis curto, e ambas teñen límites de cantidade independentes.
- O anticipamento co que o escaneo elimina entradas antes da caducidade e o intervalo do escaneo en segundo plano.
- As listas ALPN de TCP e QUIC están baleiras por defecto e deben configurarse explícitamente.

## Uso

O seguinte exemplo correspóndese con `examples/static_cert.rs`.

```rust
//! Ofrece o mesmo certificado de peche a TCP e QUIC a través da cache.
//!
//! O alcance por defecto responde tanto a equipos nomeados como a clientes que non envían SNI;
//! a cache constrúe con unha soa carga as configuracións de servidor TCP e QUIC coas súas respectivas listas ALPN.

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
