[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

動的証明書キャッシュと基盤ストレージ間の証明書ロード契約。

この crate は、キャッシュがストレージに何を要求し、証明書レコードが期限切れになった後に何を返すかを定義します。標準ライブラリのみに依存するため、データベース、Redis、S3、または ACME アダプターは、TLS スタックや hio ランタイムを導入することなく、この契約を実装できます。

## 型

- `CertBundle` は、エンコードされた証明書チェーンと秘密鍵を保持し、PEM テキストまたは各証明書が 1 枚の DER 形式で構築できます。`with_scope` は証明書が対象とするホスト名を宣言します。
- `CertScope` の `Exact` は要求された正確なホスト名を表し、`Wildcard` は要求から導出されたワイルドカードドメイン配下のすべての 1 階層サブドメインを表し、`Default` は SNI を送信しないクライアントを含む任意のホストを表します。
- `ExpiredCert` は、期限切れ証明書のロード元ホスト、`not_after` 時刻、およびリーフ証明書の DER 形式の SHA-256 ダイジェストを返します。ストレージはこれに基づき条件付き削除を実行でき、別コアが更新したばかりの新しい証明書を誤って削除することはありません。
- `CertLoader` は任意のホスト指定で証明書をロードし、期限切れ証明書を削除します。両メソッドとも `Send` 制約のないネイティブ future を返し、スレッドごとのコア実行時と一致します。

空の結果は明確な否定的な回答であり、短時間キャッシュされます。エラーは一時的な失敗とみなされ、より早く再試行されます。

## 使用法

以下の例は `examples/file_loader.rs` に対応します。

```rust
//! ホスト名で名付けられたディレクトリから証明書と秘密鍵を 1 組ロードします。
//!
//! このアダプターは、ストレージが実装すべき 2 つの呼び出しを示します。キャッシュミス時には `<host>.crt` と
//! `<host>.key` を読み込み、キャッシュされた証明書が期限切れになった際にはこれら 2 つのファイルを削除します。ここの future はランタイムなしで
//! 完了できるため、例では最小限のポーリングループでこれらを駆動します。

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ホスト名をキーとするディレクトリ内の証明書ストレージ。
struct FileLoader {
  /// PEM ファイルを格納するルートディレクトリ。
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` を証明書のルートディレクトリとして使用します。
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ホスト `host` と拡張子に対応するファイルパス。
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
    // ファイルが既に存在しない場合は削除完了とみなし、その他のエラーはキャッシュに処理を委ねます。
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ファイルが既に存在しない場合は削除完了とみなします。
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// 即座に準備が整う future を完了するまで駆動します。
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
  // ディレクトリに該当するホストが存在しない場合、ロードは `Ok(None)` を返します。
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // 期限切れの通知は、そのホストのためにキャッシュされた証明書と秘密鍵を削除します。
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
