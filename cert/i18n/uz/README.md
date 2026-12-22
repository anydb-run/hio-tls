[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Sodda xitoycha](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio ning bitta yadroli dinamik sertifikat keshi.

TLS tinglovchisi yoki QUIC nuqtasi host nomiga koʻra keshdan server konfiguratsiyasini soʻraydi. Sovuq host nomi faqat bitta yuklanishni boshqatadi; yuklanish [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) dagi `CertLoader` orqali amalga oshiriladi; bir xil host nomiga yoʻnaltirilgan bir vaqtdagi soʻrovlar shu yagona yuklanishdan birgalikda foydalanadi, umumiy domen sertifikati esa oʻzining barcha bir pogʻonalik quyi domenlarini bitta nusxasi bilan qoplaydi.

Kesh yadroaro primitivlarni saqlamaydi: holat `Rc`, `RefCell` va `Cell` ichida saqlanadi. Faqat rustls konstruktori talab qiladigan umumiy konfiguratsiyada `Arc` ishlatiladi.

## Asosiy xususiyatlar

- Kerak boʻlganda SNI yuklash: `hio_cert_trait` ning asinxron `CertLoader` shartnomasi orqali yuklanadi. Sertifikat faqat bitta marta tahlil qilinadi, xususiy kalit graviola provayderi tomonidan barg sertifikatga moslanadi; har bir yozuvda TCP va QUIC uchun server konfiguratsiyasining ikkita nusxasi saqlanadi.
- Konkurrent zarbadan himoya: bir xil gast nomiga tushgan konkurrent miss'lar orasida faqat bitta yuklash bajariladi. Har bir gast uchun bitta `Notify` orqali barcha kutiluvchilar o'rgatiladi; in-flight yuklash jadvali cheklangan, slot bo'shatilganda navbatdagi barcha so'rovlarni o'rgatadi; bir marta yuklash uchun timeout belgilangan.
- Mustaqil manfiy kesh: sertifikat yo'qligi va "yuklanganidek muddati o'tgan" holati bir daqiqa keshlanadi; yuklashchining bir lamta xatolari qisqaroq orqaga qaytish (backoff) foydalanadi va hech qachon `remove` chaqirilmaydi.
- Standart S3-FIFO chiqarib tashlash: yangi yozuvlar kichik navbatga kiradi, qayta ishlatilgan yozuvlar asosiy navbatga ko'tariladi, sof skanerlash asosiy navbatni ifloslantirmaydi; LRU ham tanlanishi mumkin, `max_cert_cnt` xost yozuvlari sonini chegaralaydi.
- Muddati o'tish uchun ikkita yo'l mavjud: `not_after` vaqti o'tgan yozuvga tushilganda u olib tashlanadi, yuklashchiga xabar beriladi va bir marta qayta yuklanadi; qayta yuklashda ham sertifikat muddati o'tgan bo'lsa, yana xabar berilib, manfiy keshga yoziladi. Har bir yadro uchun bitta skanerlovchi ko'ruv jarayoni (kordin) bir kun ichida muddati o'tadigan yozuvlarni chiqarib tashlash, allaqachon muddati o'tgan sertifikatlarni xabar berish va bo'sh yozuvlar hamda manfiy keshni tozalash uchun javobgar.
- Umumiy domen sertifikati barcha bir darajali qo'shi Domenlarni qamrab oladi, yuqori darajali domen alohida yechiladi; standart doira sertifikati istalgan xostga, shu jumladan SNI yubormagan mijozlarga ham javob beradi.
- `resolve_tcp` va `resolve_quic` bir xil kirishni ulashishadi, lekin har biri o'z ALPN ro'yxatiga ega konfiguratsiyani qaytaradi; boshqa yadro yangilangan sertifikatni e'lon qilishidan oldin `invalidate` orqali ushbu gastni, uning manfiy javobini va umumiy standart kirishni bekor qilish mumkin. Standart kirish barcha gastlarga xizmat qiladi, shuning uchun undan foydalanadigan boshqa gastlar ham keyingi tahlil paytida qayta yuklanadi.
- Tomir sertifikatining amal qilish muddati sof Rust tili yozilgan DER o'quvchisi tomonidan tahlil qilinadi, u RFC 5280 dagi `UTCTime` va `GeneralizedTime` formatlarini qo'llab-quvvatlaydi; tomir sertifikatining izi graviola kutubxonasining SHA-256 algoritmi orqali hisoblanadi.
- `ExecClock` orqali hozirgi `hio` ijrochi keshidagi qalin granulyar devor soatini bevosita o'qish (runtime mavjud bo'lmasa tizim soatiga o'tish), qo'l berish va skanerlash yo'llarida tez-tez tizim chaqiruvlarini qilmashdan saqlaydi.
- Ochiq submodullar `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) va `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) — pastki qism sertifikat tahlili, kTLS server konfiguratsiyasi hamda `SSL_CERT_FILE`/`SSL_CERT_DIR` mijoz ishonch tekshiruvini qayta foydalanish uchun ochiq berilgan.

## Sozlamalar

`CertStoreCfg::new` ning boshlang'ich strategiyasi:

- Standart holda `EvictPolicy::S3Fifo` ishlatiladi.
- Aniq va universal domen kirishlarining soni chegaralangan; bo's turish muddati standart holatda yoqilmagan.
- Jarayonda yuklanayotgan obyektlar soni chegaralangan; bitta yuklash bo'yicha vaqt chegarasi mavjud.
- Manfiy javoblar muddatiga ega; darhol yuz beradigan muvaffaqiyatsizliklar uchun qisqaroq muddat qo'llaniladi; ikkalasining ham o'z soni chegarasi bor.
- Skanerlash muddati tugashidan qancha vaqt oldin kirishlarni olib tashlashi hamda fon skanerlashining oraliq vaqti.
- TCP va QUIC uchun ALPN ro'yxatlari standart holatda bo'sh bo'lib, ularni aniq ko'rinishda sozlash kerak.

## Ishlatish

Quyidagi misol `examples/static_cert.rs` ga mos keladi.

```rust
//! Kesh yordamida TCP va QUIC uchun bir xil sinov sertifikati taqdim etiladi.
//!
//! Standart doirada nomlangan mezbonlar hamda SNI yubormagan mijozlarga bir vaqtning o'zida javob beriladi,
//! Kesh bitta yuklash orqali har birining o'z ALPN ro'yxatiga ega TCP va QUIC server konfiguratsiyalarini shakllantiradi.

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
