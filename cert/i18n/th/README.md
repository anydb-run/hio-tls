[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![ไทย](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

แคชใบรับรองแบบไดนามิกสำหรับแกนเดี่ยวของ hio

ตัวฟัง TLS หรือจุดสิ้นสุด QUIC จะร้องขอการตั้งค่าฝั่งเซิร์ฟเวอร์จากแคชตามชื่อโฮสต์ ชื่อโฮสต์เย็นจะทำการโหลดเพียงครั้งเดียว การโหลดทำผ่าน `CertLoader` ของ [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); คำขอพร้อมกันสำหรับชื่อโฮสต์เดียวกันจะแชร์การโหลดครั้งนี้ ใบรับรองแบบ wildcard จะครอบคลุมโดเมนย่อยระดับเดียวทั้งหมดด้วยสำเนาเดียว

แคชไม่ถือโครงสร้างข้อมูลข้ามแกน: สถานะถูกเก็บใน `Rc`, `RefCell` และ `Cell` มีเพียงการตั้งค่าแบบแชร์ที่คอนสตรัคเตอร์ของ rustls ต้องการเท่านั้นที่ใช้อ้างอิง `Arc`

## คุณสมบัติหลัก

- การโหลด SNI แบบตามความต้องการ: โหลดผ่านสัญญา `CertLoader` แบบ async ของ `hio_cert_trait` ใบรับรองถูกแยกแยะเพียงครั้งเดียว กุญแจส่วนตัวถูกจับคู่กับใบรับรองใบลูกโดยผู้ให้บริการ graviola แต่ละรายการเก็บการตั้งค่าฝั่งเซิร์ฟเวอร์สำหรับ TCP และ QUIC พร้อมกัน
- การป้องกันการทะลุทะลวงพร้อมกัน: คำขอไม่พบข้อมูลพร้อมกันของโฮสต์เนมเดียวกันจะดำเนินการโหลดเพียงครั้งเดียวเท่านั้น แต่ละโฮสต์มี `Notify` หนึ่งตัวเพื่อปลุกผู้รอทั้งหมด ตารางโหลดที่กำลังดำเนินการมีขีดจำกัดสูงสุด เมื่อปล่อยช่องว่างจะปลุกคำขอที่รอคิวทั้งหมด และการโหลดแต่ละครั้งมีเวลาหมดอายุ
- แคชติดลบอิสระ: ไม่มีใบรับรองและ "โหลดมาแล้วหมดอายุ" ถูกแคชหนึ่งนาที; ความผิดพลาดชั่วครู่ของตัวโหลดใช้การถอยร่นสั้นกว่า และจะไม่เรียก `remove` เด็ดขาด
- การกำจัดแบบ S3-FIFO เป็นค่าเริ่มต้น: รายการใหม่เข้าคิวเล็ก รายการที่ถูกนำกลับมาใช้ใหม่จะได้รับการส่งเสริมเข้าคิวหลัก การสแกนล้วนจะไม่ปนเปื้อนคิวหลัก; สามารถเลือก LRU ได้เช่นกัน `max_cert_cnt` จะกำหนดจำนวนรายการโฮสต์
- การหมดอายุมีสองเส้นทาง: เมื่อพบรายการที่ผ่าน `not_after` แล้ว ให้ลบและแจ้งตัวโหลดเพื่อโหลดอีกครั้ง; หากยังหมดอายุหลังโหลดใหม่ ให้แจ้งอีกครั้งและเขียนลงแคชติดลบ คอยรูตินสแกนหนึ่งตัวต่อแต่ละแกนมีหน้าที่ลบบทรายการที่จะหมดอายุภายในหนึ่งวัน แจ้งใบรับรองที่หมดอายุแล้ว และทำความสะอาดรายการว่างและแคชติดลบ
- ใบรับรองแบบ wildcard ครอบคลุมโดเมนย่อยระดับเดียวทั้งหมด โดเมนระดับบนสุดถูกแยกแยะอย่างอิสระ; ใบรับรองขอบเขตเริ่มต้นจะตอบสนองโฮสต์ใดก็ได้ รวมถึงไคลเอนต์ที่ไม่ได้ส่ง SNI
- `resolve_tcp` และ `resolve_quic` ใช้รายการข้อมูลชุดเดียวกัน แต่กลับคืนค่าการกำหนดค่าพร้อมรายการ ALPN ของตนเอง; ก่อนที่คอร์อื่นจะเผยแพร่ใบรับรองที่ต่ออายุแล้ว สามารถใช้ `invalidate` เพื่อลบบันทึกของโฮสต์นั้น คำตอบเชิงปฏิเสธ และรายการเริ่มต้นที่ใช้ร่วมกันได้ รายการเริ่มต้นให้บริการแก่ทุกโฮสต์ ดังนั้นโฮสต์อื่นที่พึ่งพารายการเริ่มต้นนี้ก็จะโหลดใหม่อีกครั้งในการแก้ไขชื่อครั้งถัดไป
- ระยะเวลาใบรับรองใบลูกถูกแยกแยะโดยตัวอ่าน DER ที่เขียนด้วย Rust ล้วน รองรับ `UTCTime` และ `GeneralizedTime` ตาม RFC 5280; รอยนิ้วมือของใบรับรองใบลูกใช้ SHA-256 จาก graviola
- อ่านเวลานาฬิกาจริงแบบหยาบที่ตัวดำเนินการ `hio` ปัจจุบันแคชไว้โดยตรงผ่าน `ExecClock` (หากไม่มีรันไทม์ จะกลับไปใช้นาฬิกาของระบบ) เพื่อหลีกเลี่ยงการเรียกระบบบ่อยครั้งบนเส้นทางการแฮนด์เชคและการสแกน
- เปิดเผยซับโมดูล `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) และ `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) เพื่อให้ฝั่งดาวน์สตรีมนำไปใช้ซ้ำสำหรับการแยกวิเคราะห์ใบรับรอง การกำหนดค่าเซิร์ฟเวอร์ kTLS และการตรวจสอบความเชื่อถือของไคลเอนต์ผ่าน `SSL_CERT_FILE`/`SSL_CERT_DIR`

## การตั้งค่า

นโยบายเริ่มต้นของ `CertStoreCfg::new`:

- ใช้ `EvictPolicy::S3Fifo` เป็นค่าเริ่มต้น
- รายการโฮสต์ที่ตรงกันแน่นอนและ wildcard มีขีดจำกัดจำนวน ค่าเริ่มต้นไม่เปิดใช้งานอายุเมื่อว่าง
- การโหลดที่อยู่ในกระบวนการมีขีดจำกัดจำนวน แต่ละครั้งมี timeout
- คำตอบปฏิเสธมีอายุ ความล้มเหลวชั่วครู่ใช้อายุน้อยกว่า ทั้งสองอย่างมีขีดจำกัดจำนวนแยกต่างหาก
- ระยะเวลาที่ตัวสแกนจะลบบทรายการก่อนหมดอายุ และช่วงเวลาการสแกนในเบื้องหลัง
- รายการ ALPN ของ TCP และ QUIC เป็นค่าว่างเริ่มต้น ต้องตั้งค่าอย่างชัดเจน

## การใช้งาน

ตัวอย่างด้านล่างสอดคล้องกับ `examples/static_cert.rs`

```rust
//! ให้ใบรับรอง fixture เดียวกันสำหรับ TCP และ QUIC ผ่านแคช
//!
//! ขอบเขตเริ่มต้นตอบสนองทั้งโฮสต์ที่มีชื่อและไคลเอนต์ที่ไม่ได้ส่ง SNI,
//! แคชใช้การโหลดครั้งเดียวเพื่อสร้างการตั้งค่าฝั่งเซิร์ฟเวอร์ TCP และ QUIC พร้อมรายการ ALPN ของแต่ละฝ่าย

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
