# hio_tls

Camada TLS do hio. Ela controla diretamente a máquina de estados sem buffer do [rustls](https://docs.rs/rustls), operando sobre qualquer fluxo `AsyncReadRentVec + AsyncWriteRentVec`, sem mais manter buffers de envio e recebimento de 16 KB por conexão.

O texto cifrado é lido em um bloco do pool de buffers e processado ali mesmo pelo rustls; o texto simples descriptografado é gravado diretamente no buffer do chamador. Assim que é esgotado, o bloco é devolvido imediatamente ao pool. Conexões ociosas com keep-alive não ocupam nenhum bloco de buffer, e a máquina de estados em espaço de usuário tem cerca de 1,2 KB.

O recurso não é habilitado por padrão. No Linux, após ativar o `ktls`, assim que o handshake é concluído, as chaves de envio e recebimento são entregues ao kernel: a proteção de registros é movida para o socket, a memória TLS no espaço do usuário cai para 0, e remetentes de cópia zero como `send_file` podem atuar diretamente sobre a conexão já criptografada. `ktls_compiled()` informa em tempo de compilação se a build atual possui essa capacidade, sem sondar o kernel.

## Avaliação de desempenho

${ ./bench.md }

## Principais características

- Máquina de estados sem buffers: a conexão retém apenas o estado e as tabelas de chaves do rustls, sem buffers duplos de registros que possam crescer.
- Ocupação zero em inatividade: a janela de texto cifrado (`rx_buf`) e o armazenamento temporário de texto simples (`PlainBuf`) são dois blocos independentes, alocados sob demanda; cada bloco é devolvido imediatamente ao `BufPool` assim que é esvaziado ou fica ocioso, e `live_block_cnt` volta a 0; a janela de texto cifrado começa com 4 KB e cresce conforme necessário.
- Leitura e escrita em fluxo no nível de registro: cada leitura processa um registro por vez; escritas com grandes buffers são automaticamente divididas em múltiplos registros e enviadas em lote dentro de uma única chamada, com até 64 KB. O texto cifrado resultante do lote é escrito como um único bloco de pool por meio de uma única chamada a `write_all`. O texto simples remanescente de pequenos buffers é armazenado temporariamente para a próxima leitura; quando a janela de armazenamento temporário também se enche, os registros já descriptografados internamente pelo rustls permanecem aguardando a próxima leitura, sem passar a aguardar a transmissão.
- Fechamento parcial limpo: no caminho de execução em espaço de usuário, `shutdown` envia primeiro `close_notify` e depois fecha a direção de gravação subjacente; após o fechamento pelo par, a leitura retorna 0 e, em caso de truncamento, é retornado `UnexpectedEof`.
- Descarga para o kernel: com o recurso `ktls`, o `AsKtlsFd` de transporte informa `ktls_supported()` e o descritor bruto; quando o handshake é concluído e não há dados remanescentes, as chaves são entregues a `install_ktls` do driver, que instala o kTLS. Se o transporte ou o kernel não suportarem, o sistema permanece transparentemente no espaço do usuário. Este crate não depende diretamente de `hio_linux_sys`.
- Transparente e sem acoplamento: o `TlsStream` encaminha `AsDriverSock`, e `hio_fs::send_file` pode escrever diretamente no fluxo TLS; este crate não se acopla diretamente ao recurso de escuta em lote ocioso. O chamador pode, durante o ocioso, recuperar o `TcpStream` subjacente e o `TlsState` por meio de `into_parts` / `from_parts` e entregá-los ao `hio_tcp::idle::IdleTcpSet` para gerenciamento.
- Negociação ALPN: `alpn_protocol` retorna o protocolo de aplicação selecionado no handshake; protocolos comuns e personalizados com até 14 bytes são armazenados inline em 16 bytes, enquanto protocolos excessivamente longos retornam automaticamente para armazenamento externo. Após a descarga para o kernel, o `TlsStream`, o `TlsSplit` e o `TlsState` permanecem intactos.
- Fidelidade de erros: `TlsError::Io` carrega diretamente `hio_trait::IoError`; os tipos de erro subjacentes e seus códigos originais não se perdem ao serem mapeados para `io::Error`, e a conversão não aloca memória.
- Divisão full-duplex: `into_split_with` divide a conexão em `TlsReadHalf` e `TlsWriteHalf` conforme uma closure fornecida pelo chamador; ambos se desreferenciam para `TlsSplit<R, W>`, compartilhando o mesmo estado TLS, com um portão de núcleo único para cada direção, permitindo que leitura e escrita avancem simultaneamente. O `TlsSplit` oferece `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`.

## Semântica após o offload para o kernel

Depois que a proteção dos registros é transferida para o kernel, o espaço de usuário deixa de analisar qualquer registro TLS, o que gera três diferenças:

- O caminho Linux kTLS reconhece e consome o alerta TLS de 2 bytes `close_notify`, convergindo limpa e completamente o `EIO` gerado pelo fechamento normal do par em EOF `Ok(0)`, mas preservando os demais `EIO` reais. Outros registros de controle não processados (como `NewSessionTicket` do TLS 1.3) continuam sendo expostos por meio de `EIO`. Em um servidor com descarga, se o par ler com `recv`/`read` comuns, deve-se definir `send_tls13_tickets = 0`.
- O kernel não consegue enviar `close_notify` por iniciativa própria, portanto o `shutdown` após o offload realiza apenas um fechamento parcial de TCP.
- O `KeyUpdate` e o cache de tickets de sessão são liberados juntamente com a máquina de estados do espaço do usuário. O kernel descriptografa os registros; `KeyUpdate` e `NewSessionTicket` não retornam ao espaço do usuário, e o kTLS não possui interface para instalar novas chaves. Por isso, após a descarga, a conexão não acompanha `KeyUpdate` nem rastreia o limite de confidencialidade do conjunto de cifras. Conexões de longa duração devem se reconstruir antes de atingir esse limite ou permanecer no TLS do espaço do usuário.

## Estrutura de arquivos

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` e `KtlsState`. Divididos por responsabilidade em `connector.rs` (pontos de entrada para cliente e servidor), `state.rs` (máquina de estados e janela de registros), `record/` (criptografia e descriptografia de registros: `mod.rs` distribui, `decrypt.rs` descriptografa, `encrypt.rs` criptografa), `drive.rs` (driver de transporte), `rw.rs` (transporte de leitura e escrita), `handshake.rs` (handshake, atualização e fechamento), `split.rs` (`TlsSplit` e metades de leitura/escrita), `sni.rs` (inspeção incremental de SNI no ClientHello e analisador de fatiamento), `ktls.rs` (descarga para o kernel) e `idle.rs` (pontos de entrada para `TlsState` e montagem/desmontagem).
- `src/ktls.rs`: conversão em Rust puro da chave de tráfego para `KtlsKey`; a detecção de descarga e a instalação no socket pertencem ao contrato de transporte `AsKtlsFd`, e este crate não nomeia pacotes de plataforma.
- `src/error.rs`: `TlsError` e seu mapeamento para `io::Error`; a variante `Io` preserva integralmente `hio_trait::IoError`.
- `examples/tls_echo.rs`: demonstração completa de handshake, eco e fechamento; `examples/sni_resolver.rs`: demonstração de handshake cuja configuração é fornecida por um callback de resolução de SNI.

## Uso e interfaces

O cliente usa `TlsConnector::connect`, e o servidor usa `TlsAcceptor::accept`. Ambos aceitam qualquer fluxo que implemente `TlsIo` e podem ser clonados; o `Rc<BufPool>` passado na construção fornece a janela para cada fluxo, compartilhando com o buffer principal o mesmo conjunto de reciclagem de 1 Hz.

Em builds comuns, `TlsIo` equivale a `AsyncReadRentVec + AsyncWriteRentVec`; no Linux, com `ktls` habilitado, também exige `AsKtlsFd`. `TlsStream::get_ref` empresta o transporte subjacente.

Quando o certificado varia com o SNI, use `TlsAcceptor::accept_with_resolver`. Ele lê o primeiro ClientHello em um bloco do pool, aguarda a conclusão da resolução usando o nome de host fornecido pelo cliente e, em seguida, entrega o mesmo bloco ao handshake, evitando assim a leitura duplicada de dados criptografados. Se a callback retornar `None`, a conexão é encerrada com `TlsError::NoCertificate`.

O exemplo a seguir corresponde a `examples/sni_resolver.rs`:

```rust
//! Resolve a configuração do servidor a partir do SNI de uma conexão TLS simulada.
//!
//! O certificado é gerado dentro do processo; a callback de resolução tem acesso ao nome de host fornecido pelo cliente, o servidor lê uma carga útil e, em seguida,
//! encerra a conexão. Todo o processo é executado em um backend de memória determinístico.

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

/// Nome do servidor contido no certificado autoassinado.
const SERVER_NAME: &str = "tenant.example.com";

/// Bytes enviados pelo cliente.
const PAYLOAD: &[u8] = b"ping";

/// Configurações do cliente e do servidor que utilizam o mesmo certificado autoassinado.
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

`parse_client_hello_sni` expõe o mesmo analisador de fatias para reutilização pelo fluxo `CRYPTO` do QUIC: recebe o corpo do handshake do ClientHello (sem o byte de tipo nem os três bytes de comprimento) e lê o primeiro nome DNS.

A política de cache é responsabilidade do chamador; o [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) oferece um cache de certificados de núcleo único sobre este gancho.

Para ativar o offload para o kernel, primeiro habilite a extração de chaves e depois ative o recurso `ktls` na compilação para Linux:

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

## Estados de descarregamento do kernel

`TlsStream::ktls_state()` indica em que etapa a conexão se encontra; `is_ktls_offloaded()` equivale a `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: ainda se trata de TLS em modo de usuário — a compilação não inclui `ktls`, o transporte não fornece um descritor bruto, o kernel não possui o módulo `tls` ou a máquina de estados em modo de usuário ainda possui registros não esvaziados;
- `CipherUnsupported`: o conjunto de cifras negociado não possui formato de registro no kernel; mesmo que o kernel consiga descarregar outros conjuntos, a conexão permanece em modo de usuário;
- `Offloaded`: o kernel assumiu a proteção dos registros e a máquina de estados em modo de usuário já foi liberada;
- `Failed`: a troca de chaves já retirou a máquina de estados em modo de usuário, mas a instalação falhou; a partir daí, a conexão gera um erro `ConnectionAborted`.

`hio_trait::Cap::ktls` descreve o que está "disponível em tempo de compilação e detecção"; `KtlsState` descreve "em que etapa este fluxo efetivamente chegou"; não confunda os dois. `USER_TLS_SIZE` define o limite máximo de bytes para a máquina de estados de uma conexão em modo de usuário; `user_tls_size` retorna o uso atual do fluxo, que se torna 0 após o descarregamento.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` e `ktls_key_of_raw` expõem a conversão entre a versão do rustls, o conjunto de cifras e as chaves de tráfego e a representação do kTLS; eles são usados apenas na construção dos parâmetros de instalação do lado do driver.

Depois de definir `alpn_protocols` na configuração do rustls, o resultado da negociação pode ser consultado assim que o handshake terminar:

```rust
let proto = tls.alpn_protocol();
```

## Divisão de leitura e gravação

Após a conclusão do handshake, o `TlsStream` pode ser dividido em duas metades, permitindo que leitura e gravação avancem de forma independente:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` aceita apenas um `FnOnce(S) -> (R, W)`, de modo que a camada TLS não depende de um tipo específico de soquete; qualquer closure capaz de dividir o transporte pode ser usada.

As duas metades compartilham o estado TLS e dois gates de núcleo único, um por direção: a leitura do texto cifrado ocupa apenas o gate de leitura, e o envio de registros ocupa apenas o gate de gravação; quando uma ponta aguarda a rede, a outra ainda pode enviar. Cada metade oferece `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`. Depois da divisão, as consultas de ALPN são respondidas por um cache de um byte; protocolos diferentes de `h2` e `http/1.1` só são relatados pelo `TlsStream` antes da divisão.

O exemplo completo e executável a seguir corresponde a `examples/tls_echo.rs`:

```rust
//! Ecoa uma carga útil por meio de um listener TLS e um cliente TLS.
//!
//! O programa é executado em um backend de memória determinístico: o certificado é gerado dentro do processo e o handshake em ambas as extremidades é avançado por um executor de núcleo único
//! por polling, de modo que o comprimento da carga útil impresso seja o mesmo em qualquer plataforma.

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

/// Nome do servidor contido no certificado autoassinado.
const SERVER_NAME: &str = "localhost";

/// Número de bytes que o cliente envia e espera receber de volta.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Configurações do cliente e do servidor que utilizam o mesmo certificado autoassinado.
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
    // O servidor aceita uma conexão, lê uma carga útil e a ecoa de volta.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // O cliente encerra primeiro; antes disso, os dados ecoados ainda podem ser lidos.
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

    // A notificação de encerramento do cliente finaliza a leitura do servidor; antes de encerrar a transmissão,
    // o servidor envia sua própria notificação de encerramento.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
