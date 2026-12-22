[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![енглески](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![једноставни кинески](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Једнојезгарна динамичка кеширана меморија за сертификате у hio-у.

TLS слушалица или QUIC крајња тачка преузима серверску конфигурацију из кеширане меморије по имену хоста. Хладно име хоста покреће само једно учитавање, које се обавља преко `CertLoader`-а из [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); истовремени захтеви за исто име хоста деле то учитавање, а wildcard сертификат преко једне копије покрива све своје једнонивојне потдомене.

Кеширана меморија не чува примитиве између језгара: стање се чува у `Rc`, `RefCell` и `Cell`. Само заједничка конфигурација коју захтева конструктор rustls-а користи `Arc`.

## Основне карактеристике

- Учитавање SNI-ја по потреби: учитавање се обавља преко асинхроног уговора `CertLoader` из `hio_cert_trait`. Сертификат се парсира само једном, приватни кључ се упарује са листним сертификатом преко провајдера graviola, а сваки унос истовремено чува серверску конфигурацију и за TCP и за QUIC.
- Заштита од истовременог пробијања: за исти хост-назив, истовремене промашаје извршавају само једно учитавање. Сваки хост има један `Notify` који буди све чекајуће; табела текућих учитавања има горњу границу, а при ослобађању слота буди се сви захтеви у реду; свако учитавање има временски лимит.
- Nezavisan negativni keš: „nema sertifikata" i „učitano kao već istekao" keširaju se jednu minutu; tranzitorne greške učitavača koriste kraći bek-of, i nikada se ne poziva `remove`.
- Podrazumevana S3-FIFO evikcija: novi unosi ulaze u mali red, ponovo korišćeni unosi unapređuju se u glavni red, čisto skeniranje ne zagađuje glavni red; može se izabrati i LRU, `max_cert_cnt` ograničava broj domenskih unosa.
- Istekanje ima dva puta: pogodak unosa čiji je `not_after` prođen uklanja unos, prijavljuje učitavaču i ponovo učita jednom; ako je ponovno učitani sertifikat i dalje istekao, ponovo se prijavljuje i upisuje u negativni keš. Po jezgru jedna skenirajuća korutina uklanja unose koji će istaći tokom dana, prijavljuje već istekle sertifikate i čisti neaktivne unose i negativni keš.
- Opšti (wildcard) sertifikat pokriva sve jednonivozne poddomene, vrhovni domen se rešava odvojeno; podrazumevani opseg sertifikata odgovara bilo kojem domenu, uključujući klijente koji nisu poslali SNI.
- `resolve_tcp` и `resolve_quic` деле исте уносе, али враћају конфигурације са сопственим ALPN листама; пре него што други језгри објаве продужене сертификате, помоћу `invalidate` могу се одбацити тај хост, његов негативан одговор и заједнички подразумевани унос. Подразумевајући унос служи свим хостовима, па ће и други хостови који зависе од њега при следећем решавању поново учитати податке.
- Važenje lišćeg sertifikata parsira čist Rust DER čitač, podržava `UTCTime` i `GeneralizedTime` iz RFC 5280; otisak lišćeg sertifikata koristi SHA-256 iz graviola.
- Посредством `ExecClock` директно се чита грубозрнани зидни сат кеширан у тренутном извршиоцу `hio` (без runtime-а враћа се системском сату), чиме се избегавају учестали системски позиви на путањама руковања и скенирања.
- Јавни подмодули `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) и `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), намењени нижим слојевима за поновну употребу парсирања сертификата, конфигурације kTLS сервера и верификације поверења клијента преко `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfiguracija

Početna strategija za `CertStoreCfg::new`:

- Podrazumevano koristi `EvictPolicy::S3Fifo`.
- Tačni i opšti domenski unosi imaju gornju granicu broja, podrazumevano nije aktivno trajanje neaktivnosti.
- U toku učitavanja ima gornju granicu broja, pojedinačno učitavanje ima tajm-aut.
- Negativni odgovori imaju trajanje, tranzitorni neuspeh koristi kraće trajanje, oba imaju gornju granicu broja.
- Koliko pre isteka skeniranje uklanja unos, i interval pozadinskog skeniranja.
- ALPN liste za TCP i QUIC podrazumevano su prazne, moraju se eksplicitno postaviti.

## Upotreba

Sledeći primer odgovara `examples/static_cert.rs`.

```rust
//! Kroz keš obezbeđuje isti fiksni sertifikat za TCP i QUIC.
//!
//! Podrazumevani opseg odgovara imenovanim domenima i klijentima koji nisu poslali SNI,
//! keš sa jednim učitavanjem pravi konfiguracije TCP i QUIC servera sa svojim ALPN listama.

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
