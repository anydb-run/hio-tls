[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![簡體中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

動態憑證快取與底層儲存之間的憑證載入契約。

本 crate 定義快取向儲存索取哪些內容，以及憑證記錄過期後回報哪些資訊。它僅依賴標準庫，資料庫、Redis、S3 或 ACME 適配器無需引入 TLS 堆疊或 hio 執行時即可實現此契約。

## 類型

- `CertBundle` 攜帶已編碼的憑證鏈與私鑰，可用 PEM 文字或每個項目一張 DER 憑證構成；`with_scope` 則聲明憑證涵蓋的主機名稱。
- `CertScope` 的 `Exact` 表示請求的正確主機，`Wildcard` 表示由請求推導出的泛用網域名下的所有單層子域，`Default` 表示任意主機，包括未傳送 SNI 的客戶端。
- `ExpiredCert` 回報過期憑證的載入主機、`not_after` 時間點以及葉憑證 DER 的 SHA-256 摘要，儲存系統可據此條件刪除，而不會誤刪另一個核心剛續訂的新憑證。
- `CertLoader` 會根據可選主機載入憑證並刪除過期憑證，兩個方法均傳回不含 `Send` 約束的原生 future，與每核心執行緒的執行時一致。

空結果代表明確的否定答案，會被短暫快取；錯誤則屬於暫時性失敗，會更早重新嘗試。

## 使用

以下範例對應 `examples/file_loader.rs`。

```rust
//! 從以主機名命名的目錄載入一份憑證與私鑰。
//!
//! 適配器展示了儲存需要實現的兩個呼叫：快取未命中時讀取 `<host>.crt` 與
//! `<host>.key`，快取憑證過期時刪除這兩個檔案。此處的 future 無需執行時即可
//! 完成，範例以一個最簡輪詢迴圈驅動它們。

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// 以主機名為鍵的目錄憑證儲存。
struct FileLoader {
  /// 存放 PEM 檔案的根目錄。
  dir: PathBuf,
}

impl FileLoader {
  /// 以 `dir` 作為憑證根目錄。
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// 主機 `host` 與副檔名對應的檔案路徑。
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
    // 檔案已不存在即視為刪除完成；其他錯誤交由快取處理。
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// 檔案已不存在即視為刪除完成。
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// 驅動一個立即就緒的 future，直到完成。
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
  // 目錄中沒有該主機時，載入會傳回 `Ok(None)`。
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // 過期回報會刪除快取中為該主機載入的憑證與私鑰。
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
