[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engleski](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Pojednostavljeni kineski](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Dinamična predmemorija certifikata za jedno jezgro u hio.

TLS slušatelj ili QUIC krajnja točka prema nazivu hosta traži od predmemorije konfiguraciju servera. Stalni naziv hosta pokreće samo jedno učitavanje, koje se dovršava putem `CertLoader` iz [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); istodobni zahtjevi za isti naziv hosta dijele to učitavanje, dok certifikat s wildcardom istom kopijom pokriva sve njegove subdomene jedne razine.

Predmemorija ne zadržava primitive koje se protežu preko jezgri: stanje se pohranjuje u `Rc`, `RefCell` i `Cell`. Tek zajednička konfiguracija koju zahtijeva konstruktor rustls-a koristi `Arc`.

## Ključne značajke

- Učitavanje SNI-ja prema potrebi: učitava se putem asinkronog ugovora `CertLoader` iz `hio_cert_trait`. Certifikat se parsira samo jednom, privatni ključ se povezuje s krajnjim certifikatom putem pružatelja graviola, a svaki zapis istodobno zadržava konfiguracije servera i za TCP i za QUIC.
- Zaštita od istodobnog preopterećenja: za istodobne promašaje s istim nazivom glavnog računala izvršava se samo jedno učitavanje. Jedan `Notify` po glavnom računalu budi sve koji čekaju, tablica učitavanja u tijeku ima ograničenje, prilikom oslobađanja utora bude se svi zahtjevi u redu čekanja, a svako pojedinačno učitavanje ima vremensko ograničenje.
- Nezavisna negativna predmemorija: certifikati koji ne postoje i oni „zastarjeli odmah po učitavanju" pohranjuju se jednu minutu; trenutačne pogreške učitavača koriste kraće razdoblje povlačenja, a `remove` se nikada ne poziva.
- Zadani S3-FIFO postupak izbacivanja: novi unosi ulaze u malu redovinu, ponovno iskorišteni unosi se poboljšavaju u glavnu redovinu, a čisto skeniranje ne onečišćava glavnu redovinu; može se odabrati i LRU, pri čemu `max_cert_cnt` ograničava broj unosa domaćina.
- Postoje dvije staze za istek: pri pogovoru na unos čije je `not_after` već prošao, unos se uklanja, javi se loaderu i ponovno učitava jednom; ako je i nakon ponovnog učitavanja certifikat i dalje istekao, ponovno se javi i upiše u negativni predmemorijski zapis. Svaka jezgra ima jednu skenirajuću konvenciju koja uklanja unose koji će isteknuti u roku od jednog dana, javlja već istekle certifikate te čisti neaktivne unose i negativne predmemorijske zapise.
- Certifikati s općim nazivom domene obuhvaćaju sve poddomene jedne razine, a vršna domena razrješava se zasebno; certifikati zadane domene odgovaraju bilo kojem domaćinu, uključujući klijente koji nisu poslali SNI.
- `resolve_tcp` i `resolve_quic` dijele iste stavke, ali vraćaju konfiguracije za svoje popise ALPN-a; prije nego što druge jezgre objave obnovljene certifikate, pomoću `invalidate` moguće je odbaciti to glavno računalo, njegov negativan odgovor i zajedničku zadanu stavku. Zadana stavka služi svim glavnim računalima, pa će se i druga glavna računala koja ovise o njoj ponovno učitati pri sljedećem razrješavanju.
- Razdoblje valjanosti listnog certifikata razrješava čisto Rustov DER čitač, uz podršku za `UTCTime` i `GeneralizedTime` iz RFC 5280; otisak listnog certifikata koristi SHA-256 iz gravedule.
- Izravnim čitanjem kroz `ExecClock` dohvaća se grubo zrnata zidna satnica koju trenutno predmemorizira izvršitelj `hio` (ako nema runtimea, vraća se na sustavni sat), čime se izbjegavaju učestali sustavni pozivi na putanjama rukovanja i skeniranja.
- Objavljeni su podmoduli `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) i `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), za ponovnu upotrebu u nizvodnim komponentama: analiza certifikata, konfiguracija kTLS poslužitelja te provjera pouzdanosti klijenta putem `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfiguracija

Početna politika za `CertStoreCfg::new`:

- Zadano se koristi `EvictPolicy::S3Fifo`.
- Unosi s točnim i općim nazivom domene imaju gornju granicu broja; neaktivni životni vijek zadano nije uključen.
- Učitavanja u tijeku imaju gornju granicu broja, a svako pojedinačno učitavanje ima vremenski rok.
- Negativni odgovori imaju životni vijek; trenutačni neuspjeh koristi kraći životni vijek, a oba tipa imaju zasebnu gornju granicu broja.
- Koliko prije isteka skeniranje uklanja unose te koliki je razmak između pozadinskih skeniranja.
- Popisi ALPN-a za TCP i QUIC zadano su prazni i moraju se eksplicitno postaviti.

## Korištenje

Sljedeći primjer odgovara datoteci `examples/static_cert.rs`.

```rust
//! Predmemorija pruža isti testni certifikat za TCP i QUIC.
//!
//! Zadana domena istodobno odgovara imenovanim domaćinima i klijentima koji nisu poslali SNI,
//! Predmemorija jednim učitavanjem izgrađuje konfiguracije TCP i QUIC poslužitelja sa vlastitim popisima ALPN-a.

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
