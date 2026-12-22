[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inglês](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Chinês Simplificado](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Cache dinâmico de certificados de núcleo único do hio.

O listener TLS ou o endpoint QUIC solicita ao cache a configuração do servidor por nome de host. Um nome de host ainda não carregado aciona o carregamento apenas uma vez, realizado por meio do `CertLoader` de [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); requisições concorrentes para o mesmo nome de host compartilham esse carregamento, e um certificado curinga cobre todos os seus subdomínios de um nível com uma única cópia.

O cache não mantém primitivas entre núcleos: o estado fica em `Rc`, `RefCell` e `Cell`. Apenas a configuração compartilhada exigida pelo construtor do rustls usa `Arc`.

## Principais características

- Carregamento SNI sob demanda: realizado por meio do contrato assíncrono `CertLoader` de `hio_cert_trait`. O certificado é analisado apenas uma vez, a chave privada é associada ao certificado folha pelo provedor graviola, e cada entrada mantém simultaneamente duas configurações de servidor, uma para TCP e outra para QUIC.
- Proteção contra efeito de manada: para um mesmo nome de host, apenas um carregamento é executado entre os misses concorrentes. Cada host possui um `Notify` para despertar todos os aguardantes; a tabela de carregamentos em andamento tem um limite, e ao liberar um slot, todas as solicitações na fila são despertadas. O carregamento individual possui um tempo limite.
- Cache negativo independente: a ausência de certificado e o caso de “já expirado no momento do carregamento” são armazenados por um minuto; erros transitórios do carregador usam um recuo mais curto e nunca chamam `remove`.
- Despejo S3-FIFO por padrão: novas entradas entram na fila pequena, entradas reutilizadas são promovidas para a fila principal, e uma varredura pura não contamina a fila principal; também é possível optar por LRU, com `max_cert_cnt` limitando o número de entradas de host.
- A expiração tem dois caminhos: ao acessar uma entrada já além de `not_after`, ela é removida, o carregador é notificado e o carregamento é repetido uma vez; se o novo carregamento ainda resultar em certificado expirado, o carregador é notificado novamente e a entrada é gravada no cache negativo. Uma corrotina de varredura por núcleo é responsável por remover entradas que expirarão dentro de um dia, notificar sobre certificados já expirados e limpar entradas ociosas e o cache negativo.
- Um certificado curinga cobre todos os subdomínios de um nível, e o domínio de nível superior é resolvido separadamente; um certificado de escopo padrão responde a qualquer host, inclusive clientes que não enviaram SNI.
- `resolve_tcp` e `resolve_quic` compartilham a mesma entrada, mas retornam configurações com suas respectivas listas ALPN; antes que outros núcleos publiquem a renovação do certificado, é possível usar `invalidate` para descartar esse host, sua resposta negativa e a entrada padrão compartilhada. A entrada padrão atende a todos os hosts, de modo que outros hosts que dependem dela também recarregarão na próxima resolução.
- A validade do certificado folha é analisada por um leitor DER puro em Rust, compatível com `UTCTime` e `GeneralizedTime` do RFC 5280; a impressão digital do certificado folha usa o SHA-256 do graviola.
- Lê diretamente, por meio de `ExecClock`, o relógio de parede de granularidade grossa em cache no executor `hio` atual (com fallback para o relógio do sistema em caso de ausência de runtime), evitando chamadas de sistema frequentes nos caminhos de handshake e de varredura.
- Os submódulos públicos `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) e `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) são expostos para reuso a jusante de análise de certificados, configuração de servidor kTLS e validação de confiança do cliente via `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Configuração

Política inicial de `CertStoreCfg::new`:

- Por padrão, usa `EvictPolicy::S3Fifo`.
- Entradas exatas e curingas têm limite de quantidade; por padrão, a vida útil de ociosidade não é ativada.
- Os carregamentos em andamento têm limite de quantidade e cada carregamento tem tempo limite.
- Respostas negativas têm vida útil; falhas transitórias usam uma vida útil mais curta, e ambas têm limites de quantidade próprios.
- Com quanta antecedência da expiração a varredura remove entradas, e o intervalo da varredura em segundo plano.
- As listas ALPN de TCP e QUIC são vazias por padrão e precisam ser definidas explicitamente.

## Uso

O exemplo a seguir corresponde a `examples/static_cert.rs`.

```rust
//! Fornece o mesmo certificado de fixture para TCP e QUIC por meio do cache.
//!
//! O escopo padrão responde tanto a hosts nomeados quanto a clientes que não enviaram SNI,
//! e o cache constrói, com um único carregamento, as configurações de servidor TCP e QUIC com suas respectivas listas ALPN.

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
