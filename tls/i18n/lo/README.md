# hio_tls

ຊັ້ນ TLS ຂອງ hio. ມັນຂັບເຄື່ອນເຄື່ອງຈັກສະຖານະແບບບໍ່ມີບັບເຟີຂອງ [rustls](https://docs.rs/rustls) ໂດຍກົງ, ໂດຍເຮັດວຽກເທິງໄຫຼ `AsyncReadRentVec + AsyncWriteRentVec` ໃດກໍໄດ້, ບໍ່ຈຳເປັນຕ້ອງຮັກສາບັບເຟີຮັບ-ສົ່ງຂະໜາດ 16 KB ໃຫ້ແຕ່ລະການເຊື່ອມຕໍ່ອີກຕໍ່ໄປ.

ຂໍ້ຄຳລັບທີ່ຖືກອ່ານເຂົ້າບ້ອກໜຶ່ງໃນກ້ອງເບືອນ ຈະຖືກນຳໃຫ້ rustls ເຮັດວຽກບ່ອນເດີມ, ທີ່ແປງໂລກສູ່ຂໍ້ຄຳປະກາດຖືກຂຽນລົງເບືອນຂອງຜູ້ເອີ້ນໂດຍກົງ; ເມື່ອບ້ອກໃຊ້ໝົດ ຈະຖືກນຳກັບກ້ອງເບືອນທັນທີ. ການເຊື່ອມຕໍ່ຮັກສາພັກບໍ່ຄ້າງບ້ອກເບືອນໃດໆ, ເມື່ອຍສະຖານະຊ້າງຜູ້ໃຊ້ປະມານ 1.2 KB.

ໂດຍປົກກະຕິຈະບໍ່ເປີດໃຊ້ຄຸນສົມບັດນີ້. ເມື່ອເປີດ `ktls` ເທິງ Linux, ຫຼັງຈາກການຈັບມືສຳເລັດ ກະແຈຮັບ-ສົ່ງຈະຖືກສົ່ງໃຫ້ເຄື່ອງໃຈ: ການປົກປ້ອງບັນທຶກຈະຖືກຍ້າຍເຂົ້າໄປໃນໂຊເຄັດ, ໜ່ວຍຄວາມຈຳ TLS ໃນຜູ້ໃຊ້ຈະຫຼຸດລົງເປັນ 0, ແລະ ເຄື່ອງມືສົ່ງແບບ zero-copy ເຊັ່ນ `send_file` ກໍສາມາດໃຊ້ງານກັບການເຊື່ອມຕໍ່ທີ່ເຂົ້າລັບແລ້ວໄດ້ໂດຍກົງ. `ktls_compiled()` ຈະລາຍງານໃນຂັ້ນຕອນແຕ່ງໂປຣແກຣມວ່າການສ້າງປັດຈຸບັນສາມາດໃຊ້ຄຸນສົມບັດນີ້ໄດ້ຫຼືບໍ່, ໂດຍບໍ່ໄດ້ກວດສອບເຄື່ອງໃຈ.

## ການປະເມີນປະສິດທິພາບ

${ ./bench.md }

## ຄຸນສົມບັດຫຼັກ

- ເມື່ອຍສະຖານະແບບບໍ່ມີເບືອນ: ການເຊື່ອມຕໍ່ຄ້າງໄວ້ພຽງແຕ່ສະຖານະ ແລະ ຕາຕະລາງແປ້ຂອງ rustls, ບໍ່ມີເບືອນບັນທຶກຊ້ອນສອງທີ່ຂະຫຍາຍໄດ້.
- ພັກບໍ່ຄ້າງເບືອນ: ຊ່ອງຂໍ້ຄຳລັບ (`rx_buf`) ແລະ ຂໍ້ຄຳປະກາດຢູ່ລໍ (`PlainBuf`) ແມ່ນບ້ອກສອງຕົວອັນດັ່ງກັນທີ່ຖືກຮຽກໃຊ້ຕາມຄວາມຕ້ອງການ, ເມື່ອຖອດໝົດ ຫຼື ພັກ ຈະຖືກນຳກັບ `BufPool` ທັນທີ, `live_block_cnt` ກັບຄືນເຫຼືອ 0; ຊ່ອງຂໍ້ຄຳລັບເລີ່ມຈາກ 4 KB ແລະ ຂະຫຍາຍຕາມຄວາມຕ້ອງການ.
- ການອ່ານ-ຂຽນແບບສະຕຣີມລະດັບບັນທຶກ: ໃນການອ່ານແຕ່ລະຄັ້ງຈະປະມວນຜົນພຽງບັນທຶກດຽວ; ເມື່ອຂຽນດ້ວຍບັບເຟີຂະໜາດໃຫຍ່ ຂໍ້ມູນຈະຖືກແບ່ງອັດຕະໂນມັດເປັນຫຼາຍບັນທຶກ ແລະ ສົ່ງເປັນກຸ່ມພາຍໃນການເອີ້ນໃຊ້ດຽວ ໂດຍສູງສຸດ 64 KB; ຂໍ້ຄວາມທີ່ເຂົ້າລັບແບບກຸ່ມຈະຖືກຂຽນອອກເປັນບລັອກດຽວຜ່ານ `write_all` ໜຶ່ງຄັ້ງ, ສ່ວນຂໍ້ຄວາມທີ່ຍັງບໍ່ໄດ້ເຂົ້າລັບທີ່ເຫຼືອຈາກບັບເຟີຂະໜາດນ້ອຍຈະຖືກເກັບໄວ້ຊົ່ວຄາວຈົນຮອດການອ່ານຄັ້ງຕໍ່ໄປ; ເມື່ອໜ່ວຍເກັບຊົ່ວຄາວເຕັມເຊັ່ນກັນ, ບັນທຶກທີ່ rustls ໄດ້ແກ້ລັບແລ້ວກໍຈະຖືກເກັບໄວ້ຮອດການອ່ານຄັ້ງຕໍ່ໄປ ແລະ ຈະບໍ່ປ່ຽນໄປລໍຖ້າການສົ່ງຂໍ້ມູນ.
- ປິດເຕີມກາງແບບສະອາດ: ເສັ້ນທາງຊ້າງຜູ້ໃຊ້ຂອງ `shutdown` ຈະສົ່ງ `close_notify` ກ່ອນ ແລ້ວຈຶ່ງປິດທາງຂຽນພື້ນຖານ; ຫຼັງຈາກຝາກ່ອນປິດ, ການອ່ານກັບຄືນ 0, ຖືກຕັດສ່ວນ ຈະແຈ້ງ `UnexpectedEof`.
- ການໂອນໜ້າທີ່ໃຫ້ເຄື່ອງໃຈ: ເມື່ອໃຊ້ຄຸນສົມບັດ `ktls`, `AsKtlsFd` ຂອງຊັ້ນຖ່າຍໂອນຈະລາຍງານ `ktls_supported()` ແລະ ເດສຄຣິບເຕີເບົາໆ; ເມື່ອການຈັບມືສຳເລັດ ແລະ ບໍ່ມີຂໍ້ມູນຄ້າງຄາ, ກະແຈຈະຖືກສົ່ງໃຫ້ `install_ktls` ຂອງໄດຣເວີ ເພື່ອຕິດຕັ້ງ kTLS. ຖ້າຊັ້ນຖ່າຍໂອນ ຫຼື ເຄື່ອງໃຈບໍ່ຮອງຮັບ, ກໍຈະກັບມາໃຊ້ງານໃນຜູ້ໃຊ້ຢ່າງລຽບງ່າຍ. crate ນີ້ບໍ່ໄດ້ຂຶ້ນກັບ `hio_linux_sys` ໂດຍກົງ.
- ການສົ່ງຕໍ່ແບບໂປ່ງໃສ ແລະ ບໍ່ພັນກັນ: `TlsStream` ຈະສົ່ງຕໍ່ `AsDriverSock`, `hio_fs::send_file` ສາມາດຂຽນລົງໃນໄຫຼ TLS ໄດ້ໂດຍກົງ; crate ນີ້ບໍ່ໄດ້ພັນກັນໂດຍກົງກັບຄຸນສົມບັດການຕິດຕາມແບບ batch ເມື່ອບໍ່ມີກິດຈະກຳ, ຜູ້ເອີ້ນສາມາດດຶງ `TcpStream` ແລະ `TlsState` ຂັ້ນພື້ນຖານກັບຄືນຜ່ານ `into_parts` / `from_parts` ເມື່ອບໍ່ມີກິດຈະກຳ ແລ້ວມອບໃຫ້ `hio_tcp::idle::IdleTcpSet` ດູແລ.
- ການເຈລະຈາ ALPN: `alpn_protocol` ຈະສົ່ງຄືນໂປຣໂຕຄອນແອັບພລິເຄຊັນທີ່ເລືອກໃນຂັ້ນຈັບມື; ໂປຣໂຕຄອນທີ່ໃຊ້ກັນທົ່ວໄປ ແລະ ໂປຣໂຕຄອນທີ່ຜູ້ໃຊ້ກຳນົດເອງທີ່ຍາວບໍ່ເກີນ 14 ໄບຕ໌ຈະຖືກເກັບໄວ້ແບບ inline ໃນພື້ນທີ່ 16 ໄບຕ໌. ສ່ວນໂປຣໂຕຄອນທີ່ຍາວເກີນໄປຈະຖືກຍ້າຍໄປເກັບໃນພື້ນທີ່ແບບ slim; ຫຼັງຈາກໂອນໜ້າທີ່ໃຫ້ເຄື່ອງໃຈແລ້ວ, `TlsStream`, `TlsSplit` ແລະ `TlsState` ກໍຍັງຄົງຮັກສາຂໍ້ມູນໄວ້ຄົບຖ້ວນ.
- ຄວາມຖືກຕ້ອງຂອງຂໍ້ຜິດພາດ: `TlsError::Io` ຈະເກັບ `hio_trait::IoError` ໄວ້ໂດຍກົງ. ປະເພດ ແລະ ລະຫັດຕົ້ນສະບັບຂອງຂໍ້ຜິດພາດຂັ້ນພື້ນຖານຈະບໍ່ຫາຍໄປເມື່ອແປງເປັນ `io::Error`, ແລະ ການແປງນີ້ບໍ່ມີການຈັດສັນໜ່ວຍຄວາມຈຳ.
- ການແບ່ງແບບ full-duplex: `into_split_with` ຈະແບ່ງການເຊື່ອມຕໍ່ເປັນ `TlsReadHalf` ແລະ `TlsWriteHalf` ຕາມ closure ທີ່ຜູ້ເອີ້ນສະໜອງໃຫ້; ທັງສອງສາມາດ dereference ໄປຫາ `TlsSplit<R, W>` ໄດ້, ໂດຍແບ່ງກັນໃຊ້ສະຖານະ TLS ຊຸດດຽວກັນ ແລະ ມີ lock ໜຶ່ງໄຂ້ຕໍ່ທິດທາງດຽວ. ການອ່ານ ແລະ ການຂຽນຈຶ່ງສາມາດດຳເນີນໄປພ້ອມກັນໄດ້. `TlsSplit` ມີ `is_ktls_offloaded`, `user_tls_size` ແລະ `alpn_protocol` ໃຫ້ໃຊ້.

## ສັບທຳປະການຫຼັງຈາກຖ່າຍໄປເຄຣນ

ຫຼັງຈາກການປ້ອງກັນບັນທຶກຖືກຖາຍໃຫ້ເຄຣນ, ຊ້າງຜູ້ໃຊ້ບໍ່ຂີ້ແປບັນທຶກ TLS ໃດອີກ, ເຮັດໃຫ້ເກີດຄວາມແຕກຕ່າງສາມຈຸດ:

- ຈາກເສັ້ນທາງ Linux kTLS ຈະກວດຈັບ ແລະ ປະມວນຜົນແຈ້ງເຕືອນ TLS `close_notify` ໃນແບບ 2 ໄບຕ໌, ປ່ຽນ `EIO` ທີ່ເກີດຈາກການປິດຢ່າງປົກກະຕິຂອງຝ່າຍກົງກັນຂ້າມໃຫ້ສູນເສຍໄປເປັນ EOF `Ok(0)` ແບບສະອາດ ແລະ ຍັງຄົງຮັກສາ `EIO` ແທ້ຈິງອື່ນໆໄວ້; ບັນທຶກຄວາມຄວບຄຸມອື່ນໆທີ່ຍັງບໍ່ໄດ້ຖືກຈັດການ (ເຊັ່ນ TLS 1.3 `NewSessionTicket`) ຍັງຄົງຖືກສະແດງອອກຜ່ານ `EIO`, ຫາກເຊີບເວີທີ່ໄດ້ຖອດການຕິດຕັ້ງອອກແລ້ວ ຖ້າຝ່າຍກົງກັນຂ້າມໃຊ້ `recv`/`read` ທຳມະດາເພື່ອອ່ານ, ຄວນຕັ້ງຄ່າ `send_tls13_tickets = 0`.
- ເຄຣນບໍ່ສາມາດສົ່ງ `close_notify` ໂດຍກົງໄດ້, `shutdown` ຫຼັງຖ່າຍໄປເຄຣນ ຈະເຮັດພຽງ TCP ປິດເຕີມກາງ.
- `KeyUpdate` ແລະ ຄາຊ໌ຕັ່ງເຊື່ອມຕໍ່ (session ticket cache) ຈະຖືກປ່ອຍອອກພ້ອມກັບເຄື່ອງຈັກສະຖານະຢູ່ຝ່າຍຜູ້ໃຊ້ງານ. ເມື່ອເຄື່ອງຈັກກາງເຊື່ອແຈ້ງເຕືອນແລ້ວ, `KeyUpdate` ແລະ `NewSessionTicket` ຈະບໍ່ກັບຄືນໄປຢູ່ຝ່າຍຜູ້ໃຊ້ງານ, ແລະ kTLS ກໍບໍ່ມີອິນເຕີເຟສຳລັບຕິດຕັ້ງກະແຈໃໝ່, ດັ່ງນັ້ນ ເຊື່ອມຕໍ່ທີ່ໄດ້ຖອດການຕິດຕັ້ງອອກແລ້ວຈຶ່ງບໍ່ຕາມ `KeyUpdate` ແລະ ກໍບໍ່ຕິດຕາມຂີດຈຳກັດດ້ານຄວາມລັບຂອງຊຸດກະແຈ; ເຊື່ອມຕໍ່ທີ່ດຳເນີນເປັນເວລາດົນຕ້ອງສ້າງໃໝ່ເອງກ່ອນຮອດຂີດຈຳກັດ, ຫຼື ຮັກສາໄວ້ໃນ TLS ຝ່າຍຜູ້ໃຊ້ງານ.

## ການຈັດລຽງໄຟລ໌

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ແລະ `KtlsState`. ແບ່ງຕາມໜ້າທີ່ເປັນ `connector.rs` (ຈຸດເລີ່ມຕົ້ນຂອງລູກຄ້າ ແລະ ເຊີບເວີ), `state.rs` (ເຄື່ອງຈັກສະຖານະ ແລະ ຈenຊ່າງບັນທຶກ), `record/` (ການເຂົ້າລັບ ແລະ ແກ້ລັບບັນທຶກ: `mod.rs` ຈັດສັນ, `decrypt.rs` ແກ້ລັບ, `encrypt.rs` ເຂົ້າລັບ), `drive.rs` (ໜ່ວຍຂັບເຄື່ອນການສຳເຣກຂໍ້ມູນ), `rw.rs` (ການສຳເຣກຂໍ້ມູນອ່ານ-ຂຽນ), `handshake.rs` (ການຈັບມື, ການຟລັສ ແລະ ການປິດ), `split.rs` (`TlsSplit` ແລະ ເຄິ່ງອ່ານ-ຂຽນ), `sni.rs` (ການກວດຈັບ SNI ໃນ ClientHello ແບບເພີ່ມເຕີມ ແລະ ໂຕແຍກສ່ວນ), `ktls.rs` (ການຖອດຖອນໜ້າທີ່ໄປຍັງ kernel), `idle.rs` (`TlsState` ແລະ ຈຸດເລີ່ມຕົ້ນການແກະ-ຕໍ່).
- `src/ktls.rs`: ການປ່ຽນກຸນຈີການສຳເຣກຂໍ້ມູນເປັນ `KtlsKey` ດ້ວຍ Rust ລ້ວນໆ; ການກວດຈັບການຖອດຖອນ ແລະ ການຕິດຕັ້ງໂຊເຄັດຖືກຈັດການໂດຍສັນຍາການສຳເຣກຂໍ້ມູນ `AsKtlsFd`, crate ນີ້ບໍ່ຕັ້ງຊື່ແພັກເກດຂອງແພລດຟອມ.
- `src/error.rs`: `TlsError` ແລະ ການແປງໄປເປັນ `io::Error`; ຮູບແບບ `Io` ຊ່ວງເອົາ `hio_trait::IoError` ໄວ້ເຊັ່ນເດີມ.
- `examples/tls_echo.rs`: ສະແດງຕົວຢ່າງຄົບຖ້ວນທັງການຈັບມື, ການສົ່ງຄືນ ແລະ ການປິດ; `examples/sni_resolver.rs` ສະແດງຕົວຢ່າງການຈັບມືທີ່ໄດ້ຮັບການກຳນົດຄ່າຈາກ callback ແຍກ SNI.

## ການໃຊ້ງານ ແລະ ໜ້າຕ່າງຕໍ່ລອງ

ລູກຄ້າໃຊ້ `TlsConnector::connect`, ເຊີບເວີໃຊ້ `TlsAcceptor::accept`. ທັງສອງຮັບສະໄຕຣມໃດກໍໄດ້ທີ່ຈັດການ `TlsIo`, ທັງສອງສາມາດຄລອນໄດ້; `Rc<BufPool>` ທີ່ສົ່ງເຂົ້າໄປຕອນສ້າງຈະສະໜອງ window ໃຫ້ແຕ່ລະສະໄຕຣມ, ແບ່ງປັນກົນໄກກູ້ຄືນ 1 Hz ດຽວກັນກັບ buffer ພື້ນຖານ.

`TlsIo` ໃນການສ້າງທົ່ວໄປມີຄ່າເທົ່າກັບ `AsyncReadRentVec + AsyncWriteRentVec`; ເມື່ອໃຊ້ Linux ແລະ ເປີດໃຊ້ `ktls` ຍັງຕ້ອງການ `AsKtlsFd` ດ້ວຍ. `TlsStream::get_ref` ຍືມການສຳເຣກຂໍ້ມູນພື້ນຖານ.

ເມື່ອເອກະສານຢັ້ງຢືນປ່ຽນຕາມ SNI, ໃຫ້ໃຊ້ `TlsAcceptor::accept_with_resolver`. ມັນອ່ານ ClientHello ອັນທຳອິດເຂົ້າໄປໃນບລັອກ pool, ໃຊ້ຊື່ໂຮສ໌ທີ່ລູກຄ້າໃຫ້ເພື່ອລໍຖ້າ callback ຂອງການແກ້ໄຂ, ແລ້ວນຳບລັອກດຽວກັນນັ້ນໄປໃຫ້ handshake, ດັ່ງນັ້ນຈຶ່ງບໍ່ອ່ານ ciphertext ຊ້ຳ. ເມື່ອ callback ກັບຄ່າ `None` ມາ, ການເຊື່ອມຕໍ່ຈະຖືກສິ້ນສຸດດ້ວຍ `TlsError::NoCertificate`.

ຕົວຢ່າງຕໍ່ໄປນີ້ກົງກັບ `examples/sni_resolver.rs`:

```rust
//! ແກ້ໄຂການຕັ້ງຄ່າຂອງຝ່າຍເຊີບເວີຈາກ SNI ຂອງການເຊື່ອມຕໍ່ TLS ທີ່ສ້າງຈາກການຈຳລອງ.
//!
//! ເອກະສານຢັ້ງຢືນຖືກສ້າງຂຶ້ນພາຍໃນ process, callback ຂອງການແກ້ໄຂສາມາດເຫັນຊື່ໂຮສ໌ທີ່ລູກຄ້າໃຫ້, ຝ່າຍເຊີບເວີອ່ານ payload ໜຶ່ງແລ້ວ
//! ປິດການເຊື່ອມຕໍ່. ຂັ້ນຕອນທັງໝົດດຳເນີນການຢູ່ເທິງ in-memory backend ທີ່ກຳນົດຄ່າໄດ້.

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

/// ຊື່ຂອງຝ່າຍເຊີບເວີທີ່ຢູ່ໃນເອກະສານຢັ້ງຢືນ self-signed.
const SERVER_NAME: &str = "tenant.example.com";

/// ໄບຕ໌ທີ່ລູກຄ້າສົ່ງ.
const PAYLOAD: &[u8] = b"ping";

/// ສ້າງການຕັ້ງຄ່າຂອງລູກຄ້າ ແລະ ຝ່າຍເຊີບເວີທີ່ໃຊ້ເອກະສານຢັ້ງຢືນ self-signed ບັ່ນດຽວກັນ.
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

`parse_client_hello_sni` ເປີດໃຫ້ໃຊ້ຕົວແກ້ໄຂ slice ດຽວກັນ, ເພື່ອໃຫ້ stream `CRYPTO` ຂອງ QUIC ນຳໃຊ້ຊ້ຳ: ສົ່ງຮ່າງ handshake ຂອງ ClientHello ເຂົ້າໄປ (ບໍ່ລວມ 1 ໄບຕ໌ປະເພດ ແລະ 3 ໄບຕ໌ຄວາມຍາວ), ອ່ານຊື່ DNS ອັນທຳອິດ.

ນະໂຍບາຍ caching ມາດ້ວຍຜູ້ເອີ້ນໃຊ້, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ສະໜອງ cache ເອກະສານຢັ້ງຢືນແບບ single-core ເທິງ hook ນີ້.

ຖ້າຕ້ອງການເປີດການຖ່າຍໄປເຄຣນ, ກ່ອນໆໄປເປີດການດຶງແປ້ອອກ, ແລ້ວໃນການສ້າງ Linux ໃຫ້ເປີດຄຸນສົມບັດ `ktls`:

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

## ສະຖານະການ offload ໄປຫາ kernel

`TlsStream::ktls_state()` ສະແດງວ່າການເຊື່ອມຕໍ່ນີ້ໄປຮອດຂັ້ນຕອນໃດ, `is_ktls_offloaded()` ມີຄ່າເທົ່າກັບ `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: ປັດຈຸບັນຍັງເປັນ TLS ໃນ user space—build ບໍ່ມີ `ktls`, ການສົ່ງຂໍ້ມູນບໍ່ໄດ້ຮັບ raw descriptor, kernel ບໍ່ມີ module `tls`, ຫຼື state machine ໃນ user space ຍັງມີ record ທີ່ຍັງບໍ່ໄດ້ຖືກປ່ອຍອອກ;
- `CipherUnsupported`: cipher suite ທີ່ໂຕ້ຕອນໄດ້ບໍ່ມີຮູບແບບ record ໃນ kernel, ເຖິງແມ່ນວ່າ kernel ສາມາດ offload suite ອື່ນໄດ້ກໍຕາມ ກໍຍັງຄົງຢູ່ໃນ user space;
- `Offloaded`: kernel ຮັບຜິດຊອບການປ້ອງກັນ record, state machine ໃນ user space ຖືກປ່ອຍແລ້ວ;
- `Failed`: ການສົ່ງຜ່ານ key ໄດ້ເອົາ state machine ໃນ user space ໄປແລ້ວ ແຕ່ການຕິດຕັ້ງລົ້ມເຫຼວ, ການເຊື່ອມຕໍ່ຈະລາຍງານເປັນ `ConnectionAborted`.

`hio_trait::Cap::ktls` ອະທິບາຍວ່າ "ສາມາດໃຊ້ໄດ້ໃນຂັ້ນຕອນ compile ແລະ ການກວດສອບ", ສ່ວນ `KtlsState` ອະທິບາຍວ່າ "stream ນີ້ດຳເນີນໄປຮອດຂັ້ນຕອນໃດແທ້", ບໍ່ຄວນນຳທັງສອງມາໃຊ້ປະສົມກັນ. `USER_TLS_SIZE` ແມ່ນຂອບເຂດສູງສຸດເປັນໄບຕ໌ຂອງ state machine ການເຊື່ອມຕໍ່ໃນ user space, `user_tls_size` ສົ່ງຄືນຂະໜາດທີ່ stream ນີ້ໃຊ້ຢູ່ໃນປັດຈຸບັນ, ຫຼັງຈາກ offload ແລ້ວຈະເປັນ 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ແລະ `ktls_key_of_raw` ເປີດໃຫ້ເບິ່ງເວີຊັນ rustls, cipher suite ແລະ ການແປງ traffic key ໄປເປັນຮູບແບບ kTLS; ມັນຖືກໃຊ້ພຽງເມື່ອສ້າງ installation parameters ໃນຝ່າຍ driver ເທົ່ານັ້ນ.

ຫຼັງຈາກຕັ້ງ `alpn_protocols` ໃນການຕັ້ງຄ່າ rustls, ການແຊກມືສຳເລັດແລ້ວ ສາມາດສອບສວນຜົນຕົກລົງໄດ້:

```rust
let proto = tls.alpn_protocol();
```

## ແຕກອອກອ່ານ/ຂຽນ

ຫຼັງຈາກການແຊກມືສຳເລັດ ສາມາດແຕກ `TlsStream` ອອກເປັນສອງພາກ, ໃຫ້ການອ່ານ ແລະ ການຂຽນ ເຕີມຂຶ້ນແຕ່ລະຂ້າມ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ຮັບພຽງ `FnOnce(S) -> (R, W)` ໜຶ່ງຕົວ, ດັ່ງນັ້ນຊັ້ນ TLS ບໍ່ຂຶ້ນກັບປະເພດຊັອເຄັດສະເພາະ, ເສັ້ນລໍກັບໃດກໍໄດ້ທີ່ແຕກການສົ່ງ-ຮັບໄດ້.

ສອງພາກໃຊ້ແປ້ສະຖານະ TLS ແລະ ພະຕະໝານໜຶ່ງສອງທາງ: ອ່ານຂໍ້ຄຳລັບໃຊ້ພຽງພະຕະໝານອ່ານ, ສົ່ງບັນທຶກໃຊ້ພຽງພະຕະໝານຂຽນ, ຕາໜ່ວຍໜຶ່ງລໍເຄືອຂ້າມ ຕາໜ່ວຍອື່ນຍັງສົ່ງໄດ້. ແຕ່ລະພາກໃຫ້ `is_ktls_offloaded`, `user_tls_size` ແລະ `alpn_protocol`. ALPN ຫຼັງແຕກອອກ ຖືກຕອບດ້ວຍເຄື່ອງກັກໜຶ່ງບາຍ, ປະຕິບັດການນອກເນີນ `h2`, `http/1.1` ຖືກແຈ້ງໂດຍ `TlsStream` ກ່ອນແຕກພຽງ.

ຕົວຢ່າງສົມບູນທີ່ດາວໃຊ້ໄດ້ລຸ່ມນີ້ ປະສານກັບ `examples/tls_echo.rs`:

```rust
//! ສົ່ງຄືນ payload ໜຶ່ງຜ່ານ TLS listener ແລະ TLS client.
//!
//! ໂປຣແກຣມດຳເນີນການຢູ່ເທິງ in-memory backend ທີ່ກຳນົດຄ່າໄດ້: ເອກະສານຢັ້ງຢືນຖືກສ້າງຂຶ້ນພາຍໃນ process, handshake ຂອງທັງສອງຝ່າຍຖືກດຳເນີນໂດຍ single-core executor
//! ທີ່ polling ເພື່ອດັນຂັ້ນຕອນໄປຂ້າງໜ້າ, ດັ່ງນັ້ນຄວາມຍາວຂອງ payload ທີ່ພິມອອກຈະເປັນດຽວກັນໃນທຸກ platform.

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

/// ຊື່ຂອງຝ່າຍເຊີບເວີທີ່ຢູ່ໃນເອກະສານຢັ້ງຢືນ self-signed.
const SERVER_NAME: &str = "localhost";

/// ຈຳນວນໄບຕ໌ທີ່ລູກຄ້າສົ່ງ ແລະ ຄາດຫວັງວ່າຈະໄດ້ຮັບຄືນ.
const PAYLOAD_LEN: usize = 64 * 1024;

/// ສ້າງການຕັ້ງຄ່າຂອງລູກຄ້າ ແລະ ຝ່າຍເຊີບເວີທີ່ໃຊ້ເອກະສານຢັ້ງຢືນ self-signed ບັ່ນດຽວກັນ.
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
    // ຝ່າຍເຊີບເວີຮັບການເຊື່ອມຕໍ່ໜຶ່ງ, ອ່ານ payload ໜຶ່ງ ແລະ ສົ່ງຄືນເປັນຕົ້ນສະບັບ.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ລູກຄ້າປິດກ່ອນ; ກ່ອນໜ້ານັ້ນຂໍ້ມູນທີ່ສົ່ງຄືນຍັງສາມາດອ່ານໄດ້.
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

    // ແຈ້ງການການປິດຂອງລູກຄ້າຈະເຮັດໃຫ້ການອ່ານຂອງຝ່າຍເຊີບເວີສິ້ນສຸດລົງ, ຝ່າຍເຊີບເວີກ່ອນທີ່ຈະປິດການສົ່ງຂໍ້ມູນ
    // ຈະສົ່ງແຈ້ງການການປິດຂອງຕົນເອງ.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## ລາຍລະອຽດການປະເມີນປະສິດທິພາບ

${ ./bench/detail.md }
