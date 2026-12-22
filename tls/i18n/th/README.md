# hio_tls

ชั้น TLS ของ hio ขับเคลื่อน state machine แบบไม่มี buffer ของ [rustls](https://docs.rs/rustls) โดยตรง ทำงานบนสตรีม `AsyncReadRentVec + AsyncWriteRentVec` ใดก็ได้ ไม่ต้องคง buffer รับ-ส่งขนาด 16 KB ต่อ connection อีกต่อไป

เมื่ออ่านข้อมูลเข้ารหัสเข้าบล็อกของบัฟเฟอร์พูลแล้ว ส่งต่อให้ rustls ประมวลผลที่ตำแหน่งเดิมทันที ส่วนข้อความชัดเจนที่ถอดรหัสแล้วเขียนตรงเข้าบัฟเฟอร์ของผู้เรียกใช้; เมื่อใช้บล็อกหมดแล้วส่งคืนสู่พูลทันที การเชื่อมต่อ keep-alive ที่ว่างเปล่าไม่ใช้บล็อกบัฟเฟอร์ใด ๆ state machine ใน user-space มีขนาดประมาณ 1.2 KB。

ไม่เปิด feature นี้โดยค่าเริ่มต้น บน Linux เมื่อเปิด `ktls` เมื่อ handshake เสร็จจะส่งกุญแจรับ-ส่งให้ kernel ทันที: record protection ย้ายไป socket, memory TLS ใน user space เหลือ 0, zero-copy sender เช่น `send_file` ใช้กับ connection ที่เข้ารหัสได้โดยตรง `ktls_compiled()` รายงานในระดับ compile ว่า build ปัจจุบันมีสมรรถนะนี้หรือไม่ โดยไม่ probe kernel

## การทดสอบประสิทธิภาพ

${ ./bench.md }

## ลักษณะหลัก

- State machine แบบไม่มีบัฟเฟอร์: การเชื่อมต่อเก็บเพียงสถานะและตารางคีย์ของ rustls เท่านั้น ไม่มี record double-buffer ที่ขยายได้。
- ไม่ใช้ทรัพยากรเมื่อว่าง: จินตนาเข้ารหัส (`rx_buf`) และข้อความชัดเจนที่เก็บชั่วคราว (`PlainBuf`) เป็นบล็อกอิสระสองบล็อกที่ขอใช้ตามความต้องการ เมื่อแต่ละบล็อกว่างเปล่าหรือใช้งานเสร็จจะส่งคืน `BufPool` ทันที `live_block_cnt` กลับเป็น 0; จินตนาเข้ารหัสเริ่มจาก 4 KB แล้วขยายตามความต้องการ。
- การอ่าน/เขียนแบบสตรีมระดับเรคคอร์ด: การอ่านแต่ละครั้งประมวลผลเรคคอร์ดหนึ่งรายการ การเขียนบัฟเฟอร์ใหญ่จะถูกตัดแบ่งอัตโนมัติเป็นเรคคอร์ดหลายรายการแล้วรวมกลุ่มส่งสูงสุด 64 KB ภายในการเรียกเพียงครั้งเดียว เหมารหัสรวม (batched ciphertext) จะถูกเขียนออกเป็นบล็อกพูลเดียวผ่านคำสั่ง `write_all` ครั้งเดียว ส่วน plaintext เหลือในบัฟเฟอร์เล็กจะถูกพักไว้จนถึงการอ่านครั้งถัดไป; เมื่อหน้าต่างพักเต็มเช่นกัน เรคคอร์ดที่ถอดรหัสแล้วภายใน rustls จะถูกค้างไว้จนถึงการอ่านครั้งถัดไป โดยจะไม่เปลี่ยนไปรอการส่งข้อมูล
- การ half-close ที่สะอาด: `shutdown` ในเส้นทาง user-space จะส่ง `close_notify` ก่อน แล้วจึงปิดด้านเขียนระดับล่าง; เมื่ออีกฝ่ายปิดแล้ว การอ่านจะคืนค่า 0 หากถูกตัดจะรายงาน `UnexpectedEof`。
- Kernel offload: ภายใต้ feature `ktls` ทรานสปอร์ตรายงาน `ktls_supported()` และ bare descriptor ผ่าน `AsKtlsFd`; เมื่อ handshake เสร็จและไม่มีข้อมูลค้าง จะส่งกุญแจให้ `install_ktls` ของ driver เพื่อติดตั้ง kTLS หากทรานสปอร์ตหรือ kernel ไม่รองรับ จะอยู่ใน user space โดยไร้รอยต่อ crate นี้ไม่ dependency `hio_linux_sys` โดยตรง
- การส่งผ่านแบบโปร่งใสและ zero coupling: `TlsStream` ส่งต่อ `AsDriverSock`, `hio_fs::send_file` เขียนลง TLS stream ได้โดยตรง; crate นี้ไม่ coupling กับ idle batch listening โดยตรง ผู้เรียกใช้ดึง `TcpStream` และ `TlsState` ฐานกลับผ่าน `into_parts` / `from_parts` เมื่อ idle แล้วส่งให้ `hio_tcp::idle::IdleTcpSet` ดูแล
- ALPN negotiation: `alpn_protocol` คืนค่าโปรโตคอลแอปที่ handshake เลือก; storage แบบกะทัดรัด 16 ไบต์ inline โปรโตคอลทั่วไปและ custom ที่ไม่เกิน 14 ไบต์, โปรโตคอลที่เกินจะถอยสู่ slim box storage อัตโนมัติ, `TlsStream`, `TlsSplit` และ `TlsState` ยังครบถ้วนหลัง kernel offload
- Error fidelity: `TlsError::Io` รับ `hio_trait::IoError` ตรงๆ, ประเภท error ฐานและรหัสต้นฉบับไม่หายไปเมื่อ map ไป `io::Error`, การแปลงไม่มีการ allocate
- Full-duplex split: `into_split_with` แบ่ง connection เป็น `TlsReadHalf` และ `TlsWriteHalf` ตาม closure ที่ผู้เรียกใช้ให้; ทั้งสอง deref ไป `TlsSplit<R, W>` ร่วม TLS state ชุดเดียวกัน, แต่ละ direction ใช้ spinlock หนึ่งตัว, อ่าน-เขียน advance พร้อมกันได้, `TlsSplit` ให้ `is_ktls_offloaded`, `user_tls_size` และ `alpn_protocol`

## ความหมายหลัง offload ไปเคอร์เนล

หลังส่งการป้องกัน record ไปยังเคอร์เนลแล้ว user-space ไม่ได้ parse TLS record ใด ๆ อีก ทำให้เกิดความแตกต่างสามจุด:

- พาท kTLS บน Linux ระบุและ consume alert TLS `close_notify` ขนาด 2 ไบต์, รวม `EIO` จาก peer close ปกติเป็น EOF `Ok(0)` อย่างสะอาด และรักษา `EIO` จริงที่อื่นไว้; control record ที่ไม่ได้จัดการ (เช่น TLS 1.3 `NewSessionTicket`) ยัง expose ผ่าน `EIO`, server หลัง offload หาก peer อ่านด้วย `recv`/`read` ธรรมดา ควรตั้ง `send_tls13_tickets = 0`
- เคอร์เนลไม่สามารถส่ง `close_notify` ออกมาเองได้ `shutdown` หลัง offload ทำเพียง TCP half-close。
- KeyUpdate และ session ticket cache ถูกปล่อยพร้อม user-space state machine; kernel ทำ decrypt record, `KeyUpdate` และ `NewSessionTicket` จะไม่กลับ user space และ kTLS ไม่มี interface ติดตั้งกุญแจใหม่, ดังนั้น connection หลัง offload ไม่ follow `KeyUpdate` และไม่ track ข้อจำกัดความลับของ cipher suite; connection ระยะยาวต้อง rebuild เองก่อนถึงขีดจำกัด หรือเก็บใน user-space TLS

## โครงสร้างไฟล์

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` และ `KtlsState` แยกตามหน้าที่เป็น `connector.rs` (ทางเข้า client และ server), `state.rs` (state machine และ record window), `record/` (เข้ารหัส/ถอดรหัส record: `mod.rs` dispatch, `decrypt.rs` decrypt, `encrypt.rs` encrypt), `drive.rs` (transport driver), `rw.rs` (transport อ่าน-เขียน), `handshake.rs` (handshake, flush และ close), `split.rs` (`TlsSplit` และ read/write half), `sni.rs` (SNI sniff แบบ incremental ของ ClientHello และ slice parser), `ktls.rs` (kernel offload), `idle.rs` (`TlsState` และทางเข้า-ออกประกอบ/แยก)
- `src/ktls.rs`: การแปลง traffic key เป็น `KtlsKey` แบบ pure Rust; การตรวจจับ offload และการติดตั้ง socket อยู่ในสัญญาทรานสปอร์ต `AsKtlsFd`, crate นี้ไม่ได้ระบุ platform package
- `src/error.rs`: `TlsError` และการ map ไป `io::Error`; variant `Io` เก็บ `hio_trait::IoError` ไว้แบบเดิม
- `examples/tls_echo.rs`: แสดงตัวอย่าง handshake, echo และ close แบบครบถ้วน; `examples/sni_resolver.rs` แสดงตัวอย่าง handshake ที่ใช้ SNI resolve callback สำหรับให้ config

## การใช้งานและ interface

Client ใช้ `TlsConnector::connect`, server ใช้ `TlsAcceptor::accept` ทั้งสองรับสตรีมที่ implement `TlsIo` ใดก็ได้ และ clone ได้; `Rc<BufPool>` ที่ส่งเข้ามาตอนสร้างให้ window ต่อสตรีมแต่ละตัว ร่วมใช้ระบบ reclaim 1 Hz เดียวกับ core buffer

`TlsIo` ใน build ธรรมดามีความเทียบเท่ากับ `AsyncReadRentVec + AsyncWriteRentVec`; บน Linux ที่เปิด `ktls` ต้องมี `AsKtlsFd` ด้วย, `TlsStream::get_ref` ยืม transport ฐาน

เมื่อใบรับรองเปลี่ยนแปลงตาม SNI ให้ใช้ `TlsAcceptor::accept_with_resolver` ฟังก์ชันนี้จะอ่าน ClientHello แรกเข้ามาในบล็อกที่จัดสรรไว้ล่วงหน้า รอการตอบกลับจากการแปลงชื่อโดยใช้ชื่อโฮสต์ที่ไคลเอนต์ส่งมา จากนั้นจึงส่งบล็อกเดียวกันนั้นไปยังขั้นตอนการจับมือ ดังนั้นจึงไม่มีการอ่านข้อความเข้ารหัสซ้ำ เมื่อการตอบกลับคืนค่า `None` การเชื่อมต่อจะสิ้นสุดลงด้วย `TlsError::NoCertificate`

ตัวอย่างต่อไปนี้สอดคล้องกับ `examples/sni_resolver.rs`:

```rust
//! แปลง SNI จาก TLS connection จำลองหนึ่งรายการเพื่อรับการกำหนดค่าฝั่งเซิร์ฟเวอร์
//!
//! ใบรับรองถูกสร้างขึ้นภายในโปรเซส การตอบกลับการแปลงชื่อจะเห็นชื่อโฮสต์ที่ไคลเอนต์ส่งมา และหลังจากฝั่งเซิร์ฟเวอร์อ่านเพย์โหลดหนึ่งชุดแล้ว
//! การเชื่อมต่อจะถูกปิด กระบวนการทั้งหมดทำงานบนเบื้องหลังหน่วยความจำแบบกำหนดผลลัพธ์ได้

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// ชื่อเซิร์ฟเวอร์ที่มาพร้อมกับใบรับรองที่ลงนามด้วยตนเอง
const SERVER_NAME: &str = "tenant.example.com";

/// ไบต์ที่ไคลเอนต์ส่ง
const PAYLOAD: &[u8] = b"ping";

/// การกำหนดค่าฝั่งไคลเอนต์และเซิร์ฟเวอร์ที่สร้างใบรับรองที่ลงนามด้วยตนเองใบเดียวกัน
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let client_pool = Rc::clone(&pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = TlsAcceptor::accept_with_resolver(&pool, stream, async |sni| {
        assert_eq!(sni, Some(SERVER_NAME), "the client presented a host name");
        Some(server_cfg.clone())
      })
      .await?;
      let (res, _payload) = tls.read_exact(vec![0u8; PAYLOAD.len()]).await;
      res?;
      println!("resolved {SERVER_NAME} from SNI");
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(())
    });

    let stream = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
      .connect(addr)
      .await?;
    let mut tls = TlsConnector::new(client_cfg, client_pool)
      .connect(SERVER_NAME, stream)
      .await?;
    let (res, _sent) = tls.write_all(PAYLOAD.to_vec()).await;
    res?;
    tls.shutdown().await?;
    server.await??;
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

`parse_client_hello_sni` เปิดเผยตัวแปลงสไลซ์เดียวกันเพื่อให้สตรีม `CRYPTO` ของ QUIC นำกลับมาใช้ใหม่ได้ โดยรับส่วนเนื้อหาการจับมือของ ClientHello (ไม่รวมไบต์ชนิดหนึ่งไบต์และความยาวสามไบต์) แล้วอ่านชื่อ DNS แรกออกมา

กลยุทธ์การแคชเป็นความรับผิดชอบของผู้เรียกใช้ [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ให้บริการแคชใบรับรองแบบคอร์เดียวบนฮุกนี้

หากต้องการเปิดใช้งานการถ่ายโอนภาระงานไปยังเคอร์เนล ก่อนอื่นให้เปิดการสกัดคีย์ จากนั้นเปิดใช้งานฟีเจอร์ `ktls` ในการสร้างสำหรับ Linux:

```rust
use std::sync::Arc;

use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
  rustls_graviola_quic::default_provider(),
))
.with_safe_default_protocol_versions()
.expect("safe protocol versions")
.with_root_certificates(root_store)
.with_no_client_auth();
cfg.enable_secret_extraction();
```

## สถานะการถ่ายโอนภาระงานไปยังเคอร์เนล

`TlsStream::ktls_state()` แสดงว่าการเชื่อมต่อนี้ดำเนินไปถึงขั้นตอนใดแล้ว ส่วน `is_ktls_offloaded()` เทียบเท่ากับ `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: ปัจจุบันยังคงเป็น TLS ในระดับผู้ใช้—ในการสร้างไม่มี `ktls`, การส่งข้อมูลไม่สามารถรับดิสคริปเตอร์ดิบได้, เคอร์เนลไม่มีโมดูล `tls` หรือสถานะเครื่องจักรในระดับผู้ใช้ยังคงมีเรคคอร์ดที่ยังไม่ได้ประมวลผลคั่งอยู่;
- `CipherUnsupported`: ชุดรหัสที่ตกลงกันได้ไม่มีรูปแบบเรคคอร์ดของเคอร์เนล แม้เคอร์เนลจะสามารถถ่ายโอนภาระงานของชุดรหัสอื่นได้ก็ยังคงทำงานในระดับผู้ใช้;
- `Offloaded`: เคอร์เนลเข้าควบคุมการป้องกันเรคคอร์ดแล้ว และสถานะเครื่องจักรในระดับผู้ใช้ได้ถูกปล่อยไปแล้ว;
- `Failed`: การส่งมอบคีย์ได้นำสถานะเครื่องจักรในระดับผู้ใช้ไปแล้วแต่การติดตั้งล้มเหลว ตั้งแต่นั้นไปการเชื่อมต่อจะรายงานข้อผิดพลาดเป็น `ConnectionAborted`

`hio_trait::Cap::ktls` อธิบายถึง "ความพร้อมใช้งานในช่วงคอมไพล์และตรวจจับ" ส่วน `KtlsState` อธิบายถึง "ขั้นตอนที่สตรีมนี้ดำเนินไปถึงจริง" ทั้งสองอย่างนี้ไม่ควรนำมาใช้ปะปนกัน `USER_TLS_SIZE` คือขีดจำกัดไบต์สูงสุดของสถานะเครื่องจักรการเชื่อมต่อในระดับผู้ใช้ และ `user_tls_size` จะคืนค่าขนาดที่สตรีมนี้ใช้อยู่ในปัจจุบัน ซึ่งจะเป็น 0 หลังจากถ่ายโอนภาระงานแล้ว

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` และ `ktls_key_of_raw` เปิดเผยการแปลงเวอร์ชัน rustls, ชุดรหัส และคีย์ข้อมูลไปยังรูปแบบที่ kTLS ใช้ โดยจะใช้เฉพาะเมื่อสร้างพารามิเตอร์การติดตั้งฝั่งไดรเวอร์เท่านั้น

ตั้งค่า `alpn_protocols` ในการตั้งค่า rustls แล้ว หลัง handshake เสร็จสิ้นสามารถตรวจสอบผลการเจรจาได้:

```rust
let proto = tls.alpn_protocol();
```

## การแยกการอ่าน/เขียน

หลัง handshake เสร็จสิ้น สามารถแยก `TlsStream` ออกเป็นสองส่วน ให้การอ่านและเขียนดำเนินไปแต่ละทาง:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` รับเฉพาะ `FnOnce(S) -> (R, W)` ตัวเดียว ดังนั้นชั้น TLS ไม่พึ่งพาชนิด socket เฉพาะ closure ใดที่แยกการรับส่งได้ก็ใช้ได้。

ทั้งสองส่วนแบ่งปันสถานะ TLS และ single-core gate ทั้งสองทิศทาง: การอ่านข้อมูลเข้ารหัสใช้เพียง read gate, การส่ง record ใช้เพียง write gate ฝั่งหนึ่งรอเน็ตเวิร์กอีกฝั่งยังสามารถส่งได้ แต่ละส่วนมี `is_ktls_offloaded`, `user_tls_size` และ `alpn_protocol` ALPN หลังแยกจะตอบจากแคชหนึ่งไบต์ โปรโตคอลนอกเหนือจาก `h2` และ `http/1.1` จะรายงานโดย `TlsStream` ก่อนแยกเท่านั้น。

ตัวอย่างรันได้ครบถ้วนด้านล่างตรงกับ `examples/tls_echo.rs`:

```rust
//! สะท้อนเพย์โหลดหนึ่งชุดผ่านตัวฟัง TLS และไคลเอนต์ TLS
//!
//! โปรแกรมทำงานบนเบื้องหลังหน่วยความจำแบบกำหนดผลลัพธ์ได้: ใบรับรองถูกสร้างขึ้นภายในโปรเซส และการจับมือทั้งสองฝั่งดำเนินการโดยตัวดำเนินการแบบคอร์เดียว
//! ที่ทำการโพลล์เพื่อดำเนินการต่อไป ดังนั้นความยาวของเพย์โหลดที่พิมพ์ออกมาจึงเหมือนกันในทุกแพลตฟอร์ม

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// ชื่อเซิร์ฟเวอร์ที่มาพร้อมกับใบรับรองที่ลงนามด้วยตนเอง
const SERVER_NAME: &str = "localhost";

/// จำนวนไบต์ที่ไคลเอนต์ส่งและคาดหวังว่าจะได้รับกลับคืน
const PAYLOAD_LEN: usize = 64 * 1024;

/// การกำหนดค่าฝั่งไคลเอนต์และเซิร์ฟเวอร์ที่สร้างใบรับรองที่ลงนามด้วยตนเองใบเดียวกัน
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let acceptor = TlsAcceptor::new(server_cfg, pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // เซิร์ฟเวอร์รับการเชื่อมต่อหนึ่งรายการ อ่านเพย์โหลดหนึ่งชุดแล้วสะท้อนกลับไปเหมือนเดิม
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ไคลเอนต์จะปิดก่อนหน้านั้น แต่ก่อนที่จะปิด ข้อมูลที่สะท้อนกลับยังคงสามารถอ่านได้
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(PAYLOAD_LEN)
    });

    let bound = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true));
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // การแจ้งเตือนการปิดของไคลเอนต์ทำให้การอ่านของเซิร์ฟเวอร์สิ้นสุดลง และก่อนที่การส่งจะปิดลง
    // เซิร์ฟเวอร์จะส่งการแจ้งเตือนการปิดของตนเองออกไป
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }
