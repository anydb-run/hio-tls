[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Tiếng Anh](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Tiếng Trung giản thể](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Khế ước tải chứng chỉ giữa bộ đệm chứng chỉ động và bộ lưu trữ tầng dưới.

Crate này định nghĩa những gì bộ đệm yêu cầu từ bộ lưu trữ, và cần báo lại gì sau khi bản ghi chứng chỉ hết hạn. Nó chỉ phụ thuộc thư viện chuẩn; các adapter cho cơ sở dữ liệu, Redis, S3 hoặc ACME có thể thực hiện khế ước này mà không cần đưa vào ngăn xếp TLS hay môi trường chạy hio.

## Kiểu dữ liệu

- `CertBundle` mang chuỗi chứng chỉ đã mã hóa và khóa riêng, có thể xây dựng từ văn bản PEM hoặc mỗi mục một chứng chỉ DER; `with_scope` khai báo tên máy chủ mà chứng chỉ bao phủ.
- `CertScope` có `Exact` biểu thị đúng máy chủ được yêu cầu, `Wildcard` biểu thị tất cả tên miền con một cấp dưới tên miền chung suy ra từ yêu cầu, `Default` biểu thị bất kỳ máy chủ nào, bao gồm cả client không gửi SNI.
- `ExpiredCert` báo lại máy chủ đã tải chứng chỉ hết hạn, thời điểm `not_after` và bản tóm tắt SHA-256 của chứng chỉ lá dạng DER; bộ lưu trữ có thể xóa có điều kiện dựa trên đó mà không vô tình xóa chứng chỉ mới vừa được gia hạn của một nhân khác.
- `CertLoader` tải chứng chỉ theo máy chủ tùy chọn và xóa chứng chỉ hết hạn; cả hai phương thức đều trả về future gốc không có ràng buộc `Send`, nhất quán với môi trường chạy mỗi nhân của luồng.

Kết quả trống là phủ nhận rõ ràng và sẽ được lưu bộ đệm tạm thời; lỗi thuộc thất bại tức thời, sẽ thử lại sớm hơn.

## Sử dụng

Ví dụ dưới đây tương ứng với `examples/file_loader.rs`.

```rust
//! Tải một chứng chỉ và khóa riêng từ thư mục được đặt tên theo máy chủ.
//!
//! Adapter minh họa hai lệnh gọi mà bộ lưu trữ cần thực hiện: khi bộ đệm không có dữ liệu, đọc `<host>.crt` và
//! `<host>.key`; khi chứng chỉ trong bộ đệm hết hạn, xóa hai tệp này. Future ở đây không cần môi trường chạy để
//! hoàn tất; ví dụ dùng một vòng lặp thăm dò tối thiểu để điều khiển chúng.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Bộ lưu trữ chứng chỉ theo thư mục, lấy tên máy chủ làm khóa.
struct FileLoader {
  /// Thư mục gốc chứa các tệp PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Dùng `dir` làm thư mục gốc chứng chỉ.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Đường dẫn tệp tương ứng với máy chủ `host` và phần mở rộng.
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
    // Nếu tệp không còn tồn tại thì coi như đã xóa xong; các lỗi khác do bộ đệm xử lý.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Nếu tệp không còn tồn tại thì coi như đã xóa xong.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Điều khiển một future sẵn sàng ngay lập tức cho đến khi hoàn tất.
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
  // Khi thư mục không có máy chủ này, việc tải trả về `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Báo cáo hết hạn sẽ xóa chứng chỉ và khóa riêng mà bộ đệm đã tải cho máy chủ này.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
