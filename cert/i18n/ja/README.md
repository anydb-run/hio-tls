[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio のシングルコア動的証明書キャッシュ。

TLS リスナーまたは QUIC エンドポイントは、ホスト名に基づいてキャッシュからサーバー構成を要求します。コールドなホスト名はロードを一度だけトリガーし、そのロードは [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) の `CertLoader` によって行われます。同じホスト名への並行リクエストはこのロードを共有し、ワイルドカード証明書はその全 1 レベルサブドメインを 1 件のコピーでカバーします。

キャッシュはコア間プリミティブを保持しません。状態は `Rc`、`RefCell`、`Cell` に格納されます。rustls のコンストラクタが要求する共有構成のみ `Arc` を使用します。

## 主な特徴

- オンデマンド SNI ロード：`hio_cert_trait` の非同期 `CertLoader` 契約を通じてロードされます。証明書は一度だけパースされ、秘密鍵は graviola プロバイダーがリーフ証明書と照合します。各エントリには TCP と QUIC の 2 つのサーバー構成が同時に保持されます。
- 並行スルーパンチ保護：同一ホスト名の並行ミスヒットに対してはロードを一度だけ実行する。各ホストにつき 1 つの `Notify` が待機中のすべてのリクエストをウェイクアップする。進行中ロードテーブルには上限があり、スロットが解放された時点でキューイング中のリクエストをすべてウェイクアップする。1 回のロードにはタイムアウトが設定されている。
- 独立ネガティブキャッシュ：証明書なしおよび「ロード時点で既に期限切れ」は 1 分間キャッシュします。ローダーの一時的なエラーにはより短いバックオフを使用し、`remove` は呼び出しません。
- デフォルトの S3-FIFO エビクション：新規エントリは小規模キューに入り、再利用されたエントリはメインキューに昇格します。スキャンのみではメインキューを汚染しません。LRU の選択も可能で、`max_cert_cnt` がホストエントリの数を制約します。
- 期限切れには 2 つの経路があります。`not_after` を経過したエントリにヒットした場合は削除し、ローダーに通知して一度再ロードします。再ロード後も証明書が期限切れの場合は再度通知し、ネガティブキャッシュに書き込みます。各コアには 1 つのスキャンコルーチンがあり、1 日以内に期限切れとなるエントリを除外し、既に期限切れの証明書を通知し、アイドルエントリとネガティブキャッシュをクリーンアップします。
- ワイルドカード証明書は全 1 レベルサブドメインをカバーし、トップレベルドメインは個別に解析します。デフォルトの作用範囲証明書は SNI を送信していないクライアントを含む任意のホストに応答します。
- `resolve_tcp` と `resolve_quic` は同じエントリを共有するが、それぞれ独自の ALPN リスト設定を返す。他のコアが更新された証明書を公開する前に、`invalidate` を用いて当該ホスト、そのネガティブレスポンス、および共有デフォルトエントリを破棄できる。デフォルトエントリはすべてのホストに対して提供されるため、それに応じている他のホストも次の解析時に再ロードされる。
- リーフ証明書の有効期間は純 Rust の DER リーダーによってパースされ、RFC 5280 の `UTCTime` と `GeneralizedTime` をサポートします。リーフ証明書のフィンガープリントには graviola の SHA-256 を使用します。
- `ExecClock` を介して、現在の `hio` 実行者がキャッシュしている粗粒度のウォールクロックを直接読み取り（ランタイムが存在しない場合はシステムクロックにフォールバックする）、ハンドシェイクおよびスキャン経路での高頻度なシステムコールを回避する。
- サブモジュール `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`）および `client`（`ClientVerifyMode`、`client_config_builder`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`）を公開し、下流コンポーネントが証明書解析、kTLS サーバー設定、および `SSL_CERT_FILE` / `SSL_CERT_DIR` によるクライアントの信頼検証を再利用できるようにする。

## 設定

`CertStoreCfg::new` の初期ポリシー：

- デフォルトで `EvictPolicy::S3Fifo` を使用します。
- 正確なドメインとワイルドカードのエントリには数の上限があり、デフォルトではアイドル生存期間は有効になりません。
- 進行中ロードには数の上限があり、単一ロードにはタイムアウトが設定されています。
- ネガティブ応答には生存期間があり、一時的な失敗にはより短い生存期間を使用し、両方ともそれぞれ数の上限があります。
- スキャンが期限切れ前にどの時点でエントリを除外するか、およびバックグラウンドスキャンの間隔。
- TCP と QUIC の ALPN リストはデフォルトで空であり、明示的に設定する必要があります。

## 使用例

以下の例は `examples/static_cert.rs` に対応します。

```rust
//! キャッシュを介して TCP と QUIC に同じ fixture 証明書を供給します。
//!
//! デフォルトの作用範囲は、名前付きホストと SNI を送信していないクライアントの両方に同時に応答し、
//! キャッシュは一度のロードで、それぞれの ALPN リストに応じた TCP と QUIC のサーバー構成を構築します。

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
