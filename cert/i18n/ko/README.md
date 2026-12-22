[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![중국어 간체](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio의 단일 코어 동적 인증서 캐시.

TLS 리스너 또는 QUIC 엔드포인트는 호스트 이름별로 캐시에서 서버 구성을 요청합니다. 처음 접하는 호스트 이름은 한 번만 로딩을 트리거하며, 로딩은 [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)의 `CertLoader`를 통해 수행됩니다. 동일한 호스트 이름의 동시 요청은 이 로딩을 공유하며, 와일드카드 인증서는 하나의 복사본으로 모든 1단계 하위 도메인을 대체합니다.

캐시는 코어 간 원자적 프리미티브를 보유하지 않습니다: 상태는 `Rc`, `RefCell`, `Cell`에 저장됩니다. rustls 생성자가 요구하는 공유 구성에만 `Arc`가 사용됩니다.

## 핵심 특징

- 필요에 따른 SNI 로딩: `hio_cert_trait`의 비동기 `CertLoader` 계약을 통해 로딩합니다. 인증서는 한 번만 파싱되며, 개인 키는 graviola 제공자를 통해 리프 인증서와 매칭됩니다. 각 항목에는 TCP와 QUIC 서버 구성 두 가지가 동시에 유지됩니다.
- 동시성 관통 방지: 동일한 호스트명에 대한 동시 미스는 로딩을 단 한 번만 실행합니다. 호스트당 `Notify` 하나를 사용하여 모든 대기자를 깨우고, 진행 중인 로딩 테이블에는 상한선이 있으며, 슬롯 해제 시 대기열의 모든 요청을 깨웁니다. 단일 로딩에는 타임아웃이 적용됩니다.
- 독립된 부정 캐시: 인증서 부재와 '로딩 즉시 만료' 항목은 1분간 캐시됩니다. 로더의 일시적 오류는 더 짧은 백오프를 사용하며, `remove`는 절대 호출되지 않습니다.
- 기본 S3-FIFO 교체: 새 항목은 작은 큐에 들어가고, 재사용된 항목은 메인 큐로 승격되며, 순수 스캔은 메인 큐를 오염시키지 않습니다. LRU를 선택할 수도 있으며, `max_cert_cnt`가 호스트 항목 수를 제한합니다.
- 만료 처리에는 두 가지 경로가 있습니다: `not_after`를 지난 항목에 접근하면 해당 항목을 제거하고 로더에 보고한 뒤 한 번 다시 로딩합니다. 재로딩 결과도 만료된 인증서이면 다시 보고하고 부정 캐시에 기록합니다. 각 코어당 하나의 스캔 코루틴이 1일 이내에 만료될 항목을 제거하고, 이미 만료된 인증서를 보고하며, 유휴 항목과 부정 캐시를 정리합니다.
- 와일드카드 인증서는 모든 1단계 하위 도메인을 대체하며, 최상위 도메인은 별도로 파싱합니다. 기본 범위 인증서는 SNI를 보내지 않은 클라이언트를 포함하여 모든 호스트에 응답합니다.
- `resolve_tcp`와 `resolve_quic`는 동일한 항목을 공유하지만 각자의 ALPN 목록 구성을 반환합니다. 다른 코어에서 갱신된 인증서를 게시하기 전에 `invalidate`로 해당 호스트, 그 부정 응답, 그리고 공유 기본 항목을 폐기할 수 있습니다. 기본 항목은 모든 호스트에 서비스를 제공하므로 이를 의존하는 다른 호스트도 다음 조회 시 다시 로딩됩니다.
- 리프 인증서의 유효 기간은 순수 Rust의 DER 리더가 파싱하며, RFC 5280의 `UTCTime`과 `GeneralizedTime`을 지원합니다. 리프 인증서 지문은 graviola의 SHA-256을 사용합니다.
- `ExecClock`을 통해 현재 `hio` 실행기가 캐시한 거친 입도의 월클럭을 직접 읽어(런타임이 없으면 시스템 클럭으로 폴백), 핸드셰이크 및 스캔 경로에서 빈번한 시스템 호출을 방지합니다.
- 하위 모듈 `bundle`(`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`)과 `client`(`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`)를 공개하여, 다운스트림에서 인증서 파싱, kTLS 서버 구성 및 `SSL_CERT_FILE`/`SSL_CERT_DIR` 클라이언트 신뢰 검증을 재사용할 수 있도록 합니다.

## 구성

`CertStoreCfg::new`의 초기 정책:

- 기본적으로 `EvictPolicy::S3Fifo`를 사용합니다.
- 정확 일치 항목과 와일드카드 항목에 수량 상한이 있으며, 기본값은 유휴 수명 제한을 비활성화합니다.
- 진행 중인 로딩에 수량 상한이 있고, 단일 로딩에 타임아웃이 적용됩니다.
- 부정 응답에 수명이 있으며, 일시적 실패는 더 짧은 수명을 사용하고, 두 가지 모두 각자의 수량 상한이 있습니다.
- 스캔이 만료되기 얼마 전에 항목을 제거하는지, 그리고 백그라운드 스캔 간격.
- TCP와 QUIC의 ALPN 목록은 기본적으로 비어 있으므로 명시적으로 설정해야 합니다.

## 사용

다음 예시는 `examples/static_cert.rs`에 해당합니다.

```rust
//! 캐시를 통해 TCP와 QUIC에 동일한 고정 인증서를 제공합니다.
//!
//! 기본 범위는 지정된 호스트와 SNI를 보내지 않은 클라이언트 모두에 동시에 응답하며,
//! 캐시는 한 번의 로딩으로 각자 ALPN 목록에 맞는 TCP 및 QUIC 서버 구성을 생성합니다.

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
