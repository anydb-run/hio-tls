[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![簡體中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio 的單核心動態憑證快取。

TLS 監聽器或 QUIC 端點會依主機名向快取索取伺服器端設定。冷門主機名只觸發一次載入，載入由 [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) 的 `CertLoader` 完成；相同主機名的並行請求會共用這次載入，通配域名憑證則以一份副本覆蓋其所有單層子域名。

快取不持有跨核心原語：狀態存放在 `Rc`、`RefCell` 與 `Cell` 中。只有 rustls 建構子所需的共用設定會使用 `Arc`。

## 核心特點

- 依需 SNI 載入：透過 `hio_cert_trait` 的異步 `CertLoader` 合約載入。憑證只解析一次，私鑰由 graviola 提供程序與葉憑證配對，每個條目同時保留 TCP 與 QUIC 兩份伺服器端設定。
- 並發擊穿保護：同一主機名的並發未命中只會執行一次載入。每個主機有一個 `Notify` 喚醒所有等待者，在途載入表有上限，釋放槽位時喚醒所有排隊請求，單次載入有超時。
- 獨立的負向快取：無憑證與「載入即已過期」快取一分鐘；載入器的即時錯誤使用更短的退避，且不會呼叫 `remove`。
- 預設 S3-FIFO 淘汰：新條目進入小隊列，被重用的條目晉升主隊列，純掃描不會污染主隊列；也可選擇 LRU，`max_cert_cnt` 約束主機條目數量。
- 過期有兩條途徑：命中已過 `not_after` 的條目時移除、回報載入器並重新載入一次；重新載入仍是過期憑證則再次回報並寫入負向快取。每個核心有一個掃描協程，負責剔除一天內即將過期的條目、回報已過期的憑證，並清理閒置條目與負向快取。
- 通配域名憑證覆蓋所有單層子域名，頂級域名則獨立解析；預設作用域憑證回應任意主機，包括未傳送 SNI 的客戶端。
- `resolve_tcp` 與 `resolve_quic` 共用同一組條目，但回傳各自 ALPN 清單的設定；在其他核心發布續期憑證前，可用 `invalidate` 捨棄該主機、其否定答案與共用的預設條目。預設條目服務所有主機，因此依賴它的其他主機也會在下次解析時重新載入。
- 葉憑證有效期由純 Rust 的 DER 讀取器解析，支援 RFC 5280 的 `UTCTime` 與 `GeneralizedTime`；葉憑證指紋使用 graviola 的 SHA-256。
- 透過 `ExecClock` 直接讀取目前 `hio` 執行器快取的粗粒度牆鐘（無執行時則回退系統時鐘），避免在握手與掃描路徑上頻繁系統呼叫。
- 公開子模組 `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`）與 `client`（`ClientVerifyMode`、`client_config_builder`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`），供下游複用憑證解析、kTLS 伺服器端設定以及 `SSL_CERT_FILE`/`SSL_CERT_DIR` 客戶端信任驗證。

## 設定

`CertStoreCfg::new` 的初始策略：

- 預設使用 `EvictPolicy::S3Fifo`。
- 精確與通配域名條目都有數量上限，預設不啟用閒置壽命。
- 進行中的載入有數量上限，單次載入有超時。
- 否定回應有壽命，即時失敗使用更短的壽命，兩者各有數量上限。
- 掃描提前多久剔除過期條目，以及背景掃描的間隔。
- TCP 與 QUIC 的 ALPN 清單預設為空，需顯式設定。

## 使用

以下範例對應 `examples/static_cert.rs`。

```rust
//! 透過快取為 TCP 與 QUIC 提供同一張測試樣板憑證。
//!
//! 預設作用域同時回應命名主機與未傳送 SNI 的客戶端，
//! 快取以一次載入建立各自 ALPN 清單的 TCP 與 QUIC 伺服器端設定。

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
