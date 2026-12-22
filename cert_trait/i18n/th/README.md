[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![จีนตัวย่อ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

สัญญาการโหลดใบรับรองระหว่างแคชใบรับรองแบบไดนามิกกับที่เก็บข้อมูลระดับล่าง

crate นี้นิยามว่าแคชจะร้องขออะไรจากที่เก็บข้อมูล และเมื่อข้อมูลใบรับรองหมดอายุแล้วจะส่งคืนอะไร โดยอาศัยเพียงไลบรารีมาตรฐานเท่านั้น ตัวปรับสำหรับฐานข้อมูล Redis S3 หรือ ACME สามารถปฏิบัติตามสัญญานี้ได้โดยไม่ต้องนำเข้า TLS stack หรือ hio runtime

## ประเภทข้อมูล

- `CertBundle` หนุ้สายโซ่ใบรับรองที่เข้ารหัสแล้วกับคีย์ส่วนตัว ซึ่งสร้างจากข้อความ PEM หรือใบรับรอง DER หนึ่งใบต่อรายการได้ ส่วน `with_scope` ใช้ระบุชื่อโฮสต์ที่ใบรับรองครอบคลุม
- `CertScope` แบบ `Exact` หมายถึงโฮสต์ที่ร้องขออย่างแม่นยำ `Wildcard` หมายถึงซับโดเมนระดับเดียวทั้งหมดภายใต้โดเมนหลักที่อนุมานจากร้องขอ และ `Default` หมายถึงโฮสต์ใดก็ได้ รวมถึงไคลเอนต์ที่ไม่ได้ส่ง SNI
- `ExpiredCert` ส่งคืนโฮสต์ที่โหลดใบรับรองที่หมดอายุ เวลา `not_after` และค่าแฮช SHA-256 ของใบรับรองใบสุดท้ายในรูปแบบ DER ที่เก็บข้อมูลสามารถใช้เงื่อนไขนี้ลบข้อมูลได้โดยจะไม่ลบใบรับรองใหม่ที่เพิ่งต่ออายุสำหรับคอร์อื่นโดยไม่ได้ตั้งใจ
- `CertLoader` โหลดใบรับรองตามโฮสต์ที่ระบุ (ถ้ามี) และลบใบรับรองที่หมดอายุ โดยทั้งสองเมธอดคืนค่า native future ที่ไม่มีข้อจำกัด `Send` ซึ่งสอดคล้องกับรันไทม์ต่อคอร์ของเธรด

ผลลัพธ์ว่างเปล่าถือเป็นคำตอบปฏิเสธอย่างชัดเจนและจะถูกเก็บเข้าแคชชั่วคราว ส่วนข้อผิดพลาดถือเป็นความล้มเหลวชั่วคราวและจะมีการลองใหม่เร็วกว่า

## การใช้งาน

ตัวอย่างต่อไปนี้สอดคล้องกับ `examples/file_loader.rs`

```rust
//! โหลดใบรับรองและคีย์ส่วนตัวหนึ่งชุดจากไดเรกทอรีที่ตั้งชื่อตามโฮสต์
//!
//! ตัวปรับแสดงให้เห็นการเรียกสองอย่างที่ที่เก็บข้อมูลต้องมี: เมื่อแคชไม่มีข้อมูล ให้อ่าน `<host>.crt` และ
//! `<host>.key` และเมื่อใบรับรองในแคชหมดอายุ ให้ลบไฟล์ทั้งสองนี้ future ในที่นี้ไม่ต้องใช้รันไทม์ก็
//! ทำงานเสร็จได้ ตัวอย่างใช้วงจรการ poll แบบง่ายที่สุดเพื่อขับเคลื่อนการทำงาน

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ที่เก็บใบรับรองในไดเรกทอรีโดยใช้ชื่อโฮสต์เป็นคีย์
struct FileLoader {
  /// ไดเรกทอรีรากที่เก็บไฟล์ PEM
  dir: PathBuf,
}

impl FileLoader {
  /// ใช้ `dir` เป็นไดเรกทอรีรากของใบรับรอง
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// พาธไฟล์ที่สอดคล้องกับโฮสต์ `host` และนามสกุลไฟล์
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
    // หากไฟล์ไม่มีอยู่แล้ว ให้ถือว่าการลบเสร็จสมบูรณ์ ส่วนข้อผิดพลาดอื่นให้แคชจัดการ
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// หากไฟล์ไม่มีอยู่แล้ว ให้ถือว่าการลบเสร็จสมบูรณ์
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// ขับเคลื่อน future ที่พร้อมทำงานทันทีจนกว่าจะเสร็จ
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
  // เมื่อไม่มีโฮสต์ดังกล่าวในไดเรกทอรี การโหลดจะคืนค่า `Ok(None)`
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // เมื่อได้รับการแจ้งเตือนว่าหมดอายุ จะลบใบรับรองและคีย์ส่วนตัวที่โหลดสำหรับโฮสต์นี้ออกจากแคช
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
