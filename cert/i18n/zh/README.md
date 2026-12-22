[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio 的单核动态证书缓存。

TLS 监听器或 QUIC 端点按主机名向缓存索取服务端配置。冷主机名只触发一次加载，加载通过 [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) 的 `CertLoader` 完成；同一主机名的并发请求共享这次加载，泛域名证书则以一份副本覆盖其所有单级子域。

缓存不持有跨核原语：状态放在 `Rc`、`RefCell` 与 `Cell` 中。只有 rustls 构造器要求的共享配置使用 `Arc`。

## 核心特点

- 按需 SNI 加载：通过 `hio_cert_trait` 的异步 `CertLoader` 契约加载。证书只解析一次，私钥由 graviola 提供者与叶证书匹配，每个条目同时保留 TCP 与 QUIC 两份服务端配置。
- 并发击穿保护：同一主机名的并发未命中只执行一次加载。在途加载有数量上限，单次加载有超时。加载完成或取消后，缓存先移除在途记录并释放可变借用，再依次唤醒同一主机的等待者和所有排队等候槽位的请求。唤醒回调可安全访问缓存。
- 独立的负缓存：无证书与“载入即已过期”缓存一分钟；加载器的瞬时错误使用更短退避，且从不调用 `remove`。
- 默认 S3-FIFO 淘汰：新条目进入小队列，被复用的条目晋升主队列，纯扫描不会污染主队列；也可选择 LRU，`max_cert_cnt` 约束主机条目数量。
- 过期有两条路径：命中已过 `not_after` 的条目时移除、回报加载器并重载一次；重载仍是过期证书则再次回报并写入负缓存。每核一个扫描协程负责剔除一天内将过期的条目、回报已经过期的证书，并清理空闲条目与负缓存。
- 泛域名证书覆盖所有单级子域，顶级域单独解析；默认作用域证书应答任意主机，包括未发送 SNI 的客户端。
- `resolve_tcp` 与 `resolve_quic` 共享同一份条目，但返回各自 ALPN 列表的配置；发布续期证书后，在各核调用 `invalidate`，清除该主机的精确条目与负缓存、能匹配它的泛域名条目及共享的默认条目。失效前启动的加载仍可应答原请求，但无法回填这些条目。等待者醒来后会重新查询，其他主机的精确结果和负缓存仍可写入。
- 叶证书有效期由纯 Rust 的 DER 读取器解析，支持 RFC 5280 的 `UTCTime` 与 `GeneralizedTime`；叶证书指纹使用 graviola 的 SHA-256。
- 通过 `ExecClock` 直接读取当前 `hio` 执行器缓存的粗粒度墙钟（无运行时则回退系统时钟），避免在握手和扫描路径上频繁系统调用。
- 公开子模块 `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`）与 `client`（`ClientVerifyMode`、`client_config_builder`、`webpki_root_store`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`），供下游复用证书解析、kTLS 服务端配置以及信任校验。

## 与加载器共享主机键

自定义 `CertLoader` 可直接调用 `hio_cert::host::norm_host` 生成与缓存一致的查询键。未发送 SNI 时返回空串，ASCII 大写字母折成小写，输入无需转换时借用原串。

将规范化且没有末尾点号的域名传给 `hio_cert::host::wildcard_suffix`，可得到单级泛域名匹配使用的后缀。例如 `api.example.com` 返回 `Some("example.com")`，`example.com` 返回 `None`。这两个函数只处理缓存键，域名格式与公共后缀检查由调用方负责。

## 配置

`CertStoreCfg::new` 的初始策略：

- 默认使用 `EvictPolicy::S3Fifo`。
- 精确与泛域名条目有数量上限，默认不启用空闲寿命。
- 在途加载有数量上限，单次加载有超时。
- 无证书与瞬时失败的结果共用 `max_neg_cnt` 个负缓存名额，瞬时失败保留时间较短。`with_max_neg_cnt` 可设为任意 `usize`，设为 0 可禁用负缓存。
- 扫描在过期前多久剔除条目，以及后台扫描的间隔。
- TCP 与 QUIC 的 ALPN 列表默认为空，需要显式设置。

## 客户端根证书

`client::load_system_root_store` 优先读取 `SSL_CERT_FILE`。未设置时，合并 `SSL_CERT_DIR` 各目录中可用的 PEM 证书。两个变量都未设置时，才查找默认的证书文件。

多个目录在 Unix 上用冒号分隔，在 Windows 上用分号分隔。Rust 程序可用 `std::env::join_paths` 拼接目录。

## 使用

以下示例对应 `examples/static_cert.rs`。

```rust
//! 通过缓存为 TCP 与 QUIC 提供同一张夹具证书。
//!
//! 默认作用域同时应答命名主机与未发送 SNI 的客户端，
//! 缓存用一次加载构造出各自 ALPN 列表的 TCP 与 QUIC 服务端配置。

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
