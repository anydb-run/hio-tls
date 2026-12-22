[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![중국어(간체)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

동적 인증서 캐시와 하위 스토리지 간의 인증서 로드 계약입니다.

이 crate는 캐시가 스토리지에 무엇을 요청하고, 인증서 기록이 만료된 후 무엇을 반환하는지 정의합니다. 표준 라이브러리에만 의존하므로 데이터베이스, Redis, S3 또는 ACME 어댑터는 TLS 스택이나 hio 런타임을 도입하지 않고도 이 계약을 구현할 수 있습니다.

## 타입

- `CertBundle`은 인코딩된 인증서 체인과 개인 키를 포함하며, PEM 텍스트 또는 항목당 하나의 DER 인증서로 구성할 수 있습니다. `with_scope`는 인증서가 적용되는 호스트 이름을 선언합니다.
- `CertScope`의 `Exact`는 요청된 정확한 호스트를, `Wildcard`는 요청에서 파생된 와일드카드 도메인 아래 모든 1단계 하위 도메인을, `Default`는 SNI를 보내지 않은 클라이언트를 포함하여 임의의 호스트를 나타냅니다.
- `ExpiredCert`는 만료된 인증서의 로드 호스트, `not_after` 시점, 리프 인증서 DER의 SHA-256 해시를 반환합니다. 스토리지는 이를 기반으로 조건부 삭제를 수행할 수 있어, 다른 코어가 갱신한 새 인증서를 실수로 삭제하는 일이 없습니다.
- `CertLoader`는 선택적 호스트에 따라 인증서를 로드하고 만료된 인증서를 삭제합니다. 두 메서드 모두 `Send` 제약이 없는 네이티브 future를 반환하며, 스레드당 코어 런타임과 일치합니다.

빈 결과는 명확한 부정 답변으로 간주되어 잠시 캐시됩니다. 오류는 일시적 실패로 간주되어 더 빠르게 재시도됩니다.

## 사용법

아래 예시는 `examples/file_loader.rs`에 해당합니다.

```rust
//! 호스트 이름으로 명명된 디렉터리에서 인증서와 개인 키를 로드합니다.
//!
//! 어댑터는 스토리지가 구현해야 하는 두 가지 호출을 보여줍니다. 캐시 미스 시 `<host>.crt`와
//! `<host>.key`를 읽고, 캐시된 인증서가 만료되면 이 두 파일을 삭제합니다. 여기의 future는 런타임 없이도
//! 완료될 수 있으며, 예시에서는 최소한의 폴링 루프로 이를 실행합니다.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// 호스트 이름을 키로 하는 디렉터리 인증서 스토리지.
struct FileLoader {
  /// PEM 파일을 저장하는 루트 디렉터리.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`을 인증서 루트 디렉터리로 사용합니다.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// 호스트 `host`와 확장자에 해당하는 파일 경로.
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
    // 파일이 이미 존재하지 않으면 삭제가 완료된 것으로 간주하며, 다른 오류는 캐시에서 처리합니다.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// 파일이 이미 존재하지 않으면 삭제가 완료된 것으로 간주합니다.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// 즉시 준비된 future가 완료될 때까지 실행합니다.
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
  // 디렉터리에 해당 호스트가 없으면 로드는 `Ok(None)`을 반환합니다.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // 만료 시에는 해당 호스트를 위해 캐시에 로드된 인증서와 개인 키를 삭제합니다.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
