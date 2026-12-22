[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Chinês Simplificado](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Contrato de carregamento de certificados entre a cache dinâmica de certificados e o armazenamento subjacente.

Este crate define o que a cache solicita ao armazenamento e o que é retornado após a expiração dos registros de certificado. Ele depende apenas da biblioteca padrão; adaptadores de banco de dados, Redis, S3 ou ACME podem implementar este contrato sem precisar introduzir uma pilha TLS ou o runtime hio.

## Tipos

- `CertBundle` carrega a cadeia de certificados codificada e a chave privada, podendo ser construído com texto PEM ou com um certificado DER por item; `with_scope` declara o nome de host coberto pelo certificado.
- Em `CertScope`, `Exact` indica o host exato solicitado, `Wildcard` indica todos os subdomínios de nível único sob o domínio genérico derivado da solicitação, e `Default` indica qualquer host, incluindo clientes que não enviam SNI.
- `ExpiredCert` retorna o host de carregamento do certificado expirado, o momento `not_after` e o resumo SHA-256 do certificado folha em DER; com base nesses dados, o armazenamento pode realizar a exclusão condicional, sem apagar acidentalmente um novo certificado recém-renovado por outro núcleo.
- `CertLoader` carrega certificados por host opcional e exclui certificados expirados; ambos os métodos retornam futures nativos sem a restrição `Send`, compatíveis com o runtime por thread e por núcleo.

Um resultado vazio é uma resposta negativa explícita e será armazenado em cache por um curto período; erros são falhas transitórias e serão reexperimentados mais cedo.

## Uso

O exemplo a seguir corresponde a `examples/file_loader.rs`.

```rust
//! Carrega um certificado e uma chave privada a partir de um diretório nomeado pelo host.
//!
//! O adaptador demonstra as duas chamadas que o armazenamento precisa implementar: em caso de não acerto na cache, lê `<host>.crt` e
//! `<host>.key`; quando o certificado em cache expira, exclui esses dois arquivos. Os futures aqui não necessitam de um runtime para
//! serem concluídos; o exemplo os executa por meio de um ciclo de polling mínimo.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Armazenamento de certificados em diretório com chave por nome de host.
struct FileLoader {
  /// Diretório raiz onde os arquivos PEM são armazenados.
  dir: PathBuf,
}

impl FileLoader {
  /// Usa `dir` como diretório raiz dos certificados.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Caminho do arquivo correspondente ao host `host` e à extensão.
  fn path_of(&self, host: &str, ext: &str) -> PathBuf {
    self.dir.join(format!("{host}.{ext}"))
  }
}

impl CertLoader for FileLoader {
  type Err = io::Error;

  fn load(
    &self,
    host: Option<&str>,
  ) -> impl Future<Output = Result<Option<CertBundle>, io::Error>> {
    let Some(host) = host else {
      return ready(Ok(None));
    };
    let chain = fs::read_to_string(self.path_of(host, "crt"));
    let key = fs::read_to_string(self.path_of(host, "key"));
    ready(match (chain, key) {
      (Ok(chain), Ok(key)) => Ok(Some(CertBundle::pem(chain, key))),
      (Err(err), _) | (_, Err(err)) if err.kind() == io::ErrorKind::NotFound => Ok(None),
      (Err(err), _) | (_, Err(err)) => Err(err),
    })
  }

  fn remove(&self, cert: &ExpiredCert<'_>) -> impl Future<Output = Result<(), io::Error>> {
    let Some(host) = cert.host else {
      return ready(Ok(()));
    };
    // Se o arquivo já não existir, a exclusão é considerada concluída; outros erros são delegados à cache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Se o arquivo já não existir, a exclusão é considerada concluída.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Executa um future imediatamente pronto até a conclusão.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

fn main() -> io::Result<()> {
  let loader = FileLoader::new("certs");
  // Quando o host não existe no diretório, o carregamento retorna `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // A notificação de expiração exclui o certificado e a chave privada carregados em cache para esse host.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
