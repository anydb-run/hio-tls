[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Tiếng Anh](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Tiếng Trung giản thể](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Bộ đệm chứng chỉ động đơn nhân của hio.

Trình lắng nghe TLS hoặc điểm cuối QUIC yêu cầu cấu hình máy chủ từ bộ đệm theo tên máy chủ. Tên máy chủ chưa có trong bộ đệm chỉ kích hoạt một lần tải, được thực hiện thông qua `CertLoader` của [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); các yêu cầu đồng thời cho cùng một tên máy chủ sẽ chia sẻ lần tải đó, còn chứng chỉ tên miền chung sẽ dùng một bản sao để áp dụng cho tất cả các tên miền con một cấp của nó.

Bộ đệm không giữ các nguyên thủ liên nhân: trạng thái được lưu trong `Rc`, `RefCell` và `Cell`. Chỉ cấu hình chia sẻ do trình khởi tạo rustls yêu cầu mới sử dụng `Arc`.

## Các tính năng cốt lõi

- Tải SNI theo yêu cầu: tải thông qua hợp đồng `CertLoader` bất đồng bộ của `hio_cert_trait`. Chứng chỉ chỉ được phân tích cú pháp một lần, khóa riêng do nhà cung cấp graviola khớp với chứng chỉ lá, mỗi mục đồng thời giữ hai cấu hình máy chủ cho TCP và QUIC.
- Bảo vệ chống vỡ đồng thời: cùng một hostname khi có nhiều yêu cầu chưa có kết quả đồng thời thì chỉ thực hiện một lần tải. Mỗi hostname có một `Notify` để đánh thức toàn bộ tiến trình đang chờ, bảng tải đang thực hiện có giới hạn, khi giải phóng slot sẽ đánh thức toàn bộ yêu cầu đang xếp hàng, mỗi lần tải có thời gian chờ tối đa.
- Bộ đệm phủ định độc lập: các mục "không có chứng chỉ" và "vừa tải đã hết hạn" được lưu trong một phút; lỗi tức thời của trình tải dùng thời gian lùi ngắn hơn và không bao giờ gọi `remove`.
- Loại bỏ S3-FIFO mặc định: mục mới vào hàng đợi nhỏ, mục được tái sử dụng được thăng lên hàng đợi chính, quét thuần không làm nhiễm bẩn hàng đợi chính; cũng có thể chọn LRU, `max_cert_cnt` giới hạn số lượng mục theo tên máy chủ.
- Có hai đường dẫn cho hết hạn: khi truy trúng mục đã qua `not_after`, xóa mục, báo cho trình tải và tải lại một lần; nếu bản tải lại vẫn là chứng chỉ hết hạn thì báo lại và ghi vào bộ đệm phủ định. Mỗi nhân có một luồng con quét chịu trách nhiệm loại các mục sắp hết hạn trong vòng một ngày, báo các chứng chỉ đã hết hạn, và dọn các mục nhàn rỗi cùng bộ đệm phủ định.
- Chứng chỉ tên miền chung bao phủ tất cả tên miền con một cấp, tên miền cấp cao nhất được phân tích riêng; chứng chỉ phạm vi mặc định trả lời cho bất kỳ tên máy chủ nào, kể cả máy khách không gửi SNI.
- `resolve_tcp` và `resolve_quic` chia sẻ cùng một mục, nhưng trả về cấu hình với danh sách ALPN riêng biệt; trước khi các nhân khác phát hành chứng chỉ gia hạn, có thể dùng `invalidate` để loại bỏ hostname đó, câu trả lời phủ định của nó và mục mặc định được chia sẻ. Mục mặc định phục vụ cho tất cả hostname, do đó các hostname khác phụ thuộc vào nó cũng sẽ tải lại ở lần phân giải tiếp theo.
- Thời hạn hiệu lực của chứng chỉ lá được phân tích bởi trình đọc DER thuần Rust, hỗ trợ `UTCTime` và `GeneralizedTime` theo RFC 5280; dấu vân tay chứng chỉ lá sử dụng SHA-256 của graviola.
- Đọc trực tiếp thông qua `ExecClock` giá trị đồng hồ thời gian thực có độ phân giải thô do trình thực thi `hio` hiện tại lưu trong bộ đệm (nếu không có môi trường chạy thì quay lại đồng hồ hệ thống), nhờ đó tránh các lệnh gọi hệ thống thường xuyên trên đường dẫn bắt tay và quét.
- Công khai các mô-đun con `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`）và `client`（`ClientVerifyMode`、`client_config_builder`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`）, để các thành phần hạ nguồn tái sử dụng chức năng phân tích chứng chỉ, cấu hình máy chủ kTLS và xác minh độ tin cậy phía máy khách bằng `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Cấu hình

Chiến lược khởi tạo của `CertStoreCfg::new`:

- Mặc định sử dụng `EvictPolicy::S3Fifo`.
- Mục tên miền chính xác và tên miền chung có giới hạn số lượng, mặc định không kích hoạt thời hạn nhàn rỗi.
- Tải đang thực hiện có giới hạn số lượng, mỗi lần tải có thời gian hết hạn.
- Câu trả lời phủ định có thời hạn, lỗi tức thời dùng thời hạn ngắn hơn, cả hai đều có giới hạn
- Chu kỳ quét loại bỏ mục trước khi hết hạn bao lâu, và khoảng thời gian quét nền.
- Danh sách ALPN của TCP và QUIC mặc định là rỗng, cần thiết lập rõ.

## Sử dụng

Ví dụ dưới đây tương ứng với `examples/static_cert.rs`.

```rust
//! Cung cấp cùng một chứng chỉ fixture cho TCP và QUIC thông qua bộ nhớ đệm.
//!
//! Phạm vi mặc định đồng thời phản hồi cho máy chủ có tên và các máy khách không gửi SNI,
//! Bộ nhớ đệm dùng một lần tải để xây dựng cấu hình máy chủ TCP và QUIC với danh sách ALPN riêng tương ứng.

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
