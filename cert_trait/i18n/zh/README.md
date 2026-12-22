[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

动态证书缓存与底层存储之间的证书加载契约。

本 crate 定义缓存向存储索取什么，以及证书记录过期后回报什么。它只依赖标准库，数据库、Redis、S3 或 ACME 适配器无需引入 TLS 栈或 hio 运行时即可实现这一契约。

## 类型

- `CertBundle` 携带编码后的证书链与私钥，可用 PEM 文本或每项一张 DER 证书构造；`with_scope` 声明证书覆盖的主机名。
- `CertScope` 的 `Exact` 表示请求的精确主机，`Wildcard` 表示由请求推导出的泛域名下的所有单级子域，`Default` 表示任意主机，包括未发送 SNI 的客户端。
- `ExpiredCert` 回报过期证书的加载主机、`not_after` 时刻与叶证书 DER 的 SHA-256 摘要，存储可以据此条件删除，不会误删另一个核刚续期的新证书。
- `CertLoader` 按可选主机加载证书并删除过期证书，两个方法都返回不带 `Send` 约束的原生 future，与线程每核运行时一致。

空结果是明确的否定答案，会被短暂缓存；错误属于瞬时失败，会更早重试。

## 使用

以下示例对应 `examples/file_loader.rs`。

```rust
//! 从以主机名命名的目录加载一份证书与私钥。
//!
//! 适配器展示存储需要实现的两个调用：缓存未命中时读取 `<host>.crt` 与
//! `<host>.key`，缓存证书过期时删除这两个文件。这里的 future 无需运行时即可
//! 完成，示例用一个最小轮询循环驱动它们。

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// 以主机名为键的目录证书存储。
struct FileLoader {
  /// 存放 PEM 文件的根目录。
  dir: PathBuf,
}

impl FileLoader {
  /// 以 `dir` 作为证书根目录。
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// 主机 `host` 与扩展名对应的文件路径。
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
    // 文件已不存在即视为删除完成；其他错误交给缓存处理。
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// 文件已不存在即视为删除完成。
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// 驱动一个立即就绪的 future 直到完成。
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
  // 目录中没有该主机时，加载返回 `Ok(None)`。
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // 过期回报会删除缓存为该主机加载的证书与私钥。
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
