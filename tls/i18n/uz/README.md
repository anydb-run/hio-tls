# hio_tls

hio'ning TLS qatlami. U [rustls](https://docs.rs/rustls) ning buferlanmagan holat mashinasini bevosita ishga tushiradi va istalgan `AsyncReadRentVec + AsyncWriteRentVec` oqimi ustida ishlaydi; endi har bir ulanish uchun doimiy 16 KB kirish-chiqish buferi saqlanmaydi.

Shifrlangan ma'lumot bir bufer havuzi blokiga o'qilgandan keyin joyida rustls'ga qayta ishlash uchun topshiriladi, shifrsizlashtirilgan matn to'g'ridan-to'g'ri chaqiruvchi buferiga yoziladi; blok bir marta ishlatilgach darhol havuzga qaytariladi. Bo'sh holda saqlanib turuvchi ulanishlar hech qanday bufer blokini egallamaydi, foydalanuvchi fazosidagi holat mashinasi taxminan 1.2 KB.

Xususiyat standart holatda yoqilmagan. Linux'da `ktls` yoqilgach, muzokara tugashi bilan yuborish va qabul qilish kalitlari yadroga topshiriladi: yozuvlarni himoya soketga o'tkaziladi, foydalanuvchi holatidagi TLS xotirasi 0 ga tushadi, `send_file` kabi nol nusxalashli yuboruvchilar shifrlangan ulanishga bevosita ta'sir ko'rsata oladi. `ktls_compiled()` kompilyatsiya paytida joriy build'da shu imkoniyat mavjudligini bildiradi, yadroni tekshirmaydi.

## Ishlash samaradorligini baholash

${ ./bench.md }

## Asosiy xususiyatlar

- Buferiz holat mashinasi: ulanish faqat rustls holatini va kalitlar jadvalini saqlaydi, o'stirish mumkin bo'lgan yozuv ikki tomonlama buferi yo'q.
- Bo'sh holda nol bandlik: shifrlangan ma'lumot oynasi (`rx_buf`) va vaqtincha matn (`PlainBuf`) — ikkita mustaqil, zaruratga qarab ajratiladigan bloklar, har biri bo'shatilganda yoki bo'sh holatga tushganda darhol `BufPool`ga qaytariladi, `live_block_cnt` 0'ga qaytadi; shifrlangan ma'lumot oynasi 4 KB'dan boshlab zaruratga qarab o'sadi.
- Rekord darajasidagi oqimli o'qish/yozish: bitta o'qish amali bitta rekordni ishlaydi; katta buferdagi yozishlar avtomatik ravishda bir nechta rekordga bo'linib, bitta chaqiruv doirasida biriktirilgan holda ko'pi bilan 64 KB hajmda yuboriladi; biriktirilgan shifrlangan matn bitta havza bloki sifatida bitta `write_all` orqali yoziladi, kichik buferdagi qolgan ochiq matn esa keyingi o'qish amali uchun vaqtincha saqlanadi; saqlash oynasi ham to'lganda, rustls ichida shifrdan olingan rekordlar ham keyingi o'qishgacha kutib turadi va uzuvni kutishga o'tmaydi.
- Toza yarim yopish: foydalanuvchi fazo yo'lidagi `shutdown` avval `close_notify` yuboradi, so'ngra pastki qavatdagi yozish yo'nalishini yopadi; muqobil tomon yopilganda o'qish 0 qaytaradi, kesilishda esa `UnexpectedEof` xatoli chiqadi.
- Yadroga yuklama o'tkazish: `ktls` xususiyati ishlatilganda, uzatishning `AsKtlsFd` qismi `ktls_supported()` va yalang'och deskriptorni bildiradi; muzokara tugab, qolgan ma'lumotlar bo'lmasa, kalitlar drayverning `install_ktls` funksiyasiga topshiriladi va drayver tomonidan kTLS o'rnatiladi. Uzatish yoki yadro buni qo'llab-quvvatlamasa, ishlash uzluksiz foydalanuvchi holatida davom etadi. Ushbu crate `hio_linux_sys` ga bevosita bog'lanmagan.
- O'tkazish va nozik bog'lanish: `TlsStream` `AsDriverSock` ni uzatadi, `hio_fs::send_file` esa TLS oqimiga bevosita yozishi mumkin; ushbu crate bo'sh vaqtda guruhli kuzatuv xususiyatiga bevosita bog'lanmagan. Chaqiruvchi bo'sh vaqtda `into_parts` / `from_parts` orqali quyi darajadagi `TcpStream` va `TlsState` ni qaytarib olib, ularni `hio_tcp::idle::IdleTcpSet` ga topshira oladi.
- ALPN muzokarasi: `alpn_protocol` muzokarada tanlangan ilova protokolini qaytaradi; 16 baytli ixcham joylashtirishda odatiy va 14 baytdan oshmaydigan maxsus protokollar satr ichida saqlanadi, haddan tashqari uzun protokollar esa avtomatik ravishda yupqa qutidagi saqlashga o'tkaziladi. `TlsStream`, `TlsSplit` va `TlsState` yadroga yuklama o'tkazilgandan keyin ham to'liq saqlanib qoladi.
- Xatolarning asl holatini saqlash: `TlsError::Io` bevosita `hio_trait::IoError` ni o'z ichiga oladi; quyi darajadagi xato turlari va dastlabki kodlari `io::Error` ga o'tkazilganda yo'qolmaydi, o'zgartirish esa alohida alokajon ajratmaydi.
- To'liq duplex bo'linish: `into_split_with` chaqiruvchi taqdim etgan yopiq funksiyaga muvofiq ulanishni `TlsReadHalf` va `TlsWriteHalf` ga bo'ladi; ikkalasi ham `TlsSplit<R, W>` ga dereferensiyalanadi, bitta TLS holatini baham ko'radi, har bir yo'nalish uchun bittadan yadroli qulf mavjud bo'lib, o'qish va yozish bir vaqtda davom etishi mumkin. `TlsSplit` `is_ktls_offloaded`, `user_tls_size` va `alpn_protocol` funksiyalarini taqdim etadi.

## Yadroga uzatilgandan keyingi semantikasi

Yozuv himoyasi yadroga topshirilgandan so'ng, foydalanuvchi fazosida hech qanday TLS yozuvi tahlil qilinmaydi, bundan uch xil farq kelib chiqadi:

- Linux kTLS yo'li 2 baytli TLS `close_notify` ogohlantirishini aniqlab, qayta ishlaydi; qarshi tomonning odatiy yopilishidan kelib chiqqan `EIO` xatosi sof EOF — `Ok(0)` ga aylantiriladi, qolgan haqiqiy `EIO` xatolari esa saqlanib qoladi. Qolgan qo'llab-quvvatlanmagan boshqaruv yozuvlari (masalan, TLS 1.3 `NewSessionTicket`) hamon `EIO` orqali namoyon etiladi. Yuklama o'tkazilgandan keyingi serverda qarshi tomon oddiy `recv`/`read` orqali o'qisa, `send_tls13_tickets = 0` qiymatini belgilash kerak.
- Yadro faol ravishda `close_notify` yubora olmaydi, yadroga uzatilgandan keyingi `shutdown` faqat TCP yarim yopishni bajaradi.
- KeyUpdate va sessiya tiklanish biletlari foydalanuvchi holatidagi holat mashinasi bilan birgalikda ozod etiladi. Yadro yozuvlarni deşifrlaydi, shu sababli `KeyUpdate` va `NewSessionTicket` foydalanuvchi holatiga qaytmaydi; kTLS'da yangi kalitlarni o'rnatish interfeysi ham mavjud emas. Shuning uchun yuklama o'tkazilgandan keyingi ulanish `KeyUpdate` ni kuzatmaydi va shifr paketlarining maxfiylik chegarasini ham nazorat qilmaydi. Uzoq davom etadigan ulanishlar shu chegaraga yetishidan oldin o'zlari qayta tuzilishi yoki foydalanuvchi holatidagi TLS'da saqlanishi kerak.

## Fayllar tuzilishi

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` va `KtlsState`. Mas'uliyatlariga ko'ra `connector.rs` (mijoz va server kirish nuqtalari), `state.rs` (holat mashinasi va yozuv oynasi), `record/` (yozuvlarni shifrlash-deşifrlash: `mod.rs` taqsimoti, `decrypt.rs` deşifrlash, `encrypt.rs` shifrlash), `drive.rs` (uzatish drayveri), `rw.rs` (o'qish-yozish uzatishi), `handshake.rs` (muzokara, yangilash va yopish), `split.rs` (`TlsSplit` hamda o'qish-yozish yarim qismlari), `sni.rs` (ClientHello SNI'sini bosqichma-bosqich aniqlash va kesma tahlilchisi), `ktls.rs` (yadroga yuklama o'tkazish), `idle.rs` (`TlsState` hamda qo'shish-ajratish kirish nuqtalari) ga bo'lingan.
- `src/ktls.rs`: Ma'lumotlar oqimi kalitlarini `KtlsKey` ga sof Rust orqali o'zgartirish; yuklama o'tkazishni aniqlash va soketga o'rnatish `AsKtlsFd` uzatish shartnomasiga mansub, ushbu crate platforma paketlariga nom bermaydi.
- `src/error.rs`: `TlsError` va uni `io::Error` ga o'tkazish; `Io` varianti `hio_trait::IoError` ni asl holatida saqlaydi.
- `examples/tls_echo.rs`: Muzokara, javob qaytarish va yopilishning to'liq namoyishi; `examples/sni_resolver.rs`: SNI asosida tahlil qilish orqali konfiguratsiyani ta'minlovchi muzokara namoyishi.

## Ishlatish va interfeyslar

Mijoz tomon `TlsConnector::connect` dan, server tomon esa `TlsAcceptor::accept` dan foydalanadi. Ikkalasi ham `TlsIo` ni amalga oshirgan istalgan oqimni qabul qiladi va ko'chirilishi mumkin; tuzilish paytida o'tkaziladigan `Rc<BufPool>` har bir oqim uchun oyna ta'minlaydi va asosiy buferlar bilan bir xil 1 Hz'lik qayta tiklash tizimidan foydalanadi.

Oddiy kompilyatsiyada `TlsIo` `AsyncReadRentVec + AsyncWriteRentVec` ga teng; Linux'da `ktls` yoqilgan bo'lsa, `AsKtlsFd` ham talab etiladi. `TlsStream::get_ref` quyi darajadagi uzatish resursini qarzga oladi.

SNI ga qarab sertifikat o‘zgarganda `TlsAcceptor::accept_with_resolver` dan foydalaniladi. U birinchi ClientHello ni pool’langan blokka o‘qiydi, mijoz taqdim etgan mezbon nomiga ko‘ra tahlil callback’ini kutadi, so‘ng ayni blokni qo‘lma-qo‘l jarayoniga topshiradi, shu sababli şifrlangan ma'lumot qayta o‘qilmaydi. Callback `None` qaytarsa, aloqa `TlsError::NoCertificate` bilan yakunlanadi.

Quyidagi misol `examples/sni_resolver.rs` ga mos keladi:

```rust
//! Simulyatsiya qilingan TLS aloqasidagi SNI orqali server konfiguratsiyasini tahlil qilish.
//!
//! Sertifikat jarayon ichida yaratiladi, tahlil callback’i mijoz taqdim etgan mezbon nomini ko‘ra oladi, server esa bir yuklamani o‘qib chiqqach,
//! aloqani yopadi. Butun jarayon deterministik xotira backend’ida ishlaydi.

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

/// O‘z-o‘zini imzolagan sertifikatda ko‘rsatilgan server nomi.
const SERVER_NAME: &str = "tenant.example.com";

/// Mijoz yuborgan baytlar.
const PAYLOAD: &[u8] = b"ping";

/// Bir xil o‘z-o‘zini imzolagan sertifikat uchun mijoz va server konfiguratsiyalarini yaratish.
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

`parse_client_hello_sni` QUIC `CRYPTO` oqimi tomonidan qayta foydalanish uchun ayni bir slice parser’ini ochib beradi: ClientHello qo‘lma-qo‘l tanishuv tanasini (bir baytlik tur va uch baytlik uzunlikni hisobga olmasdan) olib kirib, birinchi DNS nomini o‘qiydi.

Keshlash strategiyasini chaqiruvchi tomon boshqaradi; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ushbu hook ustiga bir yadroli sertifikat keshini taqdim etadi.

Yadroga uzatishni yoqish uchun avval kalit chiqarishni yoqing, so'ng Linux qurilmasida `ktls` xususiyotini faollashtiring:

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

## Yadro tomonidan yukdan ozod etilish holati

`TlsStream::ktls_state()` ushbu aloqa qaysi bosqichga yetganini ko‘rsatadi, `is_ktls_offloaded()` esa `ktls_state() == KtlsState::Offloaded` ga teng:

- `Unsupported`: hozircha foydalanuvchi holatidagi TLS ishlayapti — yig‘ilishda `ktls` yo‘q, uzatishdan yalang‘och deskriptor olib bo‘lmaydi, yadroda `tls` moduli mavjud emas yoki foydalanuvchi holatidagi state machine hali bo‘shatilmagan rekordlarni ushlab turibdi;
- `CipherUnsupported`: kelishilgan şifrlash to‘plamining yadro rekord formati mavjud emas; yadro boshqa to‘plamlarni yukdan ozod eta olsa ham, foydalanuvchi holatida qoladi;
- `Offloaded`: yadro rekordlarni himoya qilishni o‘z zimmasiga oldi, foydalanuvchi holatidagi state machine bo‘shatildi;
- `Failed`: kalitlarni topshirish foydalanuvchi holatidagi state machine’ni olib ketdi, biroq o‘rnatish muvaffaqiyatsiz bo‘ldi; undan keyin aloqa `ConnectionAborted` xatosi bilan yakunlanadi.

`hio_trait::Cap::ktls` "kompilyatsiya va aniqlash paytida mavjud" deganini, `KtlsState` esa "ushbu oqim amalda qaysi bosqichga yetgan" deganini ifodalaydi; ularni chalkashtirmang. `USER_TLS_SIZE` — bitta foydalanuvchi holatidagi aloqa state machine’ining maksimal bayt hajmi, `user_tls_size` esa oqimning hozirgi bandligini qaytaradi; yukdan ozod etilgandan

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` va `ktls_key_of_raw` — rustls versiyasi, shifr kompleksi hamda trafik kalitining kTLS ifodasiga o‘tkazilishini ochadi; ular faqat haydovchi tomonidagi o‘rnatish parametrlarini tuzilishda ishlatiladi.

rustls sozlamalarida `alpn_protocols`'ni o'rnating, qo'l-quyboshish yakunlangach muzokara natijasini so'rash mumkin:

```rust
let proto = tls.alpn_protocol();
```

## O'qish va yozishni ajratish

Qo'l-quyboshish yakunlangandan keyin `TlsStream`'ni ikki yarmiga ajratish mumkin, o'qish va yozish bir-biridan mustaqil ravishda davom etsin:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` faqat bitta `FnOnce(S) -> (R, W)` qabul qiladi, shuning uchun TLS qatlami aniq soket tipiga bog'liq emas, transportni ajrata oladigan istalgan funksiya mos.

Ikki yarim TLS holatini va ikkala yo'nalishdagi yadro qulfini ulashadi: shifrlangan ma'lumot o'qish faqat o'qish qulfini egallaydi, yozuv yuborish faqat yozish qulfini egallaydi, bir tomon tarmoqni kutayotganda ikkinchi tomon hali yuborishda. Har bir yarim `is_ktls_offloaded`, `user_tls_size` va `alpn_protocol`'ni taqdim etadi. Ajratilgandan keyingi ALPN bir baytli kesh orqali javob beradi, `h2` va `http/1.1` tashqarisidagi protokollar faqat ajratishdan oldin `TlsStream` tomonidan xabar beriladi.

Quyidagi to'liq ishlaydigan namuna `examples/tls_echo.rs`'ga mos:

```rust
//! TLS tinglovchi va TLS mijoz orqali yuklama qaytariladi.
//!
//! Dastur deterministik xotira orqa qismida ishlaydi: sertifikatlar jarayon ichida yaratiladi, ikkala tomondagi qo‘l siquv ham bitta yadroli ijrochi tomonidan
//! so‘rov orqali ilgari suriladi, shuning uchun chop etilgan yuklama uzunligi har qanday platformada bir xil bo‘ladi.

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

/// O‘z-o‘zini imzolagan sertifikatda saqlanadigan xizmat tomon nomi.
const SERVER_NAME: &str = "localhost";

/// Mijoz tomon yuboradigan va qaytarib olishni kutayotgan bayt soni.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Bir xil o‘z-o‘zini imzolagan sertifikatni tuzish uchun mijoz va xizmat tomonlari konfiguratsiyalari.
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
    // Xizmat tomon bir ulanishni qabul qilib, yuklamani o‘qiydi va o‘zgarmas holatda qaytaradi.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Mijoz tomon avval yopadi; shunga qadar qaytarilgan ma’lumotlarni o‘qish mumkin.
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

    // Mijoz tomoning yopish xabarnomasi xizmat tomon o‘qishini tugatadi; xizmat tomon uzilishni yopishdan oldin
    // o‘zining yopish xabarnomasi yuboradi.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Ishlab chiqarish samaradorligi baholash tafsilotlari

${ ./bench/detail.md }
