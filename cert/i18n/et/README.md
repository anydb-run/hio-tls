[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inglise](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Lihtsustatud hiina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio ühetuumaline dünaamiline sertifikaatide vahemälu.

TLS-kuulaja või QUIC-lõpp-punkt pärib hostinime järgi vahemälust serverikonfiguratsiooni. Külm hostinimi käivitab laadimise ainult üks kord, mis viiakse läbi [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) `CertLoader` kaudu; sama hostinime korralised päringud jagavad seda laadimist ning wildcard-sertifikaat asendab kõigi oma ühetasemeliste alamdomeenide konfiguratsiooni ühe koopiaga.

Vahemälu ei hoia tuumadevahelisi primitiive: olek säilitatakse `Rc`, `RefCell` ja `Cell` struktuurides. Ainult rustls-i konstruktorile vajalikku jagatud konfiguratsiooni esindab `Arc`.

## Põhijooned

- SNI-põhine laadimine vajaduse korral: laadimine toimub `hio_cert_trait` asünkroonse `CertLoader` liidese kaudu. Sertifikaat analüüsitakse ainult üks kord, privahtvõti sobitatakse graviola pakkuja poolt lehe-sertifikaadiga ning igasse kirjesse säilitatakse nii TCP- kui ka QUIC-serverikonfiguratsioon.
- Üheaegse läbimurde kaitse: sama võrgunime korral tehakse üheaegsetest tabamustest ainult üks laadimine. Iga võrgunime kohta on üks `Notify`, mis äratab kõik ootajad; käimasolevate laadimiste tabelil on ülempiir, pesa vabastamisel äratakse kõik järjekorras olevad päringud; ühe laadimise korral kehtib ajapiirang.
- Sõltumatu negatiivne vahemälu: sertifikaadita juhtumid ja „laadimisel juba aegunud" sertifikaadid salvestatakse minutiks; laaduri hetkellised vead kasutavad lühemat tagasitõmbumisaega ning `remove`-i ei kutsuta kunagi.
- Standardne S3-FIFO kõrvaldamine: uued kirjed lisatakse väikesele järjekorrale, taaskasutatud kirjed tõstetakse põhijärjekorda ning puhtad skaneerimised ei riku põhijärjekorda; valida saab ka LRU, kus `max_cert_cnt` piirab hostikirjete arvu.
- Aegumisel on kaks teed: kui leitakse kirje, mille `not_after` on möödunud, eemaldatakse see, teatatakse laadurile ja laaditakse sertifikaat uuesti. Kui ka uuesti laaditud sertifikaat on aegunud, teatatakse sellest veel kord ja salvestatakse negatiivsesse vahemällu. Iga tuuma jaoks töötab üks skaneerimisrutiin, mis eemaldab kirjed, mis aeguvad järgmise päeva jooksul, teatab juba aegunud sertifikaatidest ning puhastab passiivsed kirjed ja negatiivse vahemälu.
- Wildcard-sertifikaat hõlmab kõiki ühetasemelisi alamdomeene, tippdomeen analüüsitakse eraldi; vaikimisi vastab sertifikaat igale hostinimele, sealhulgas klientidele, kes ei saatnud SNI-d.
- `resolve_tcp` ja `resolve_quic` jagavad sama kirjet, kuid tagastavad oma ALPN-loendite konfiguratsiooni; enne kui teised tuumad väljastavad uuendatud sertifikaate, saab kasutada `invalidate`-i, et kõrvaldada see võrgunimi, selle eitav vastus ja jagatud vaikekiri. Vaikekiri teenindab kõiki võrgunimesid, mistõttu ka teised sellest sõltuvad võrgunimed laadivad järgmise lahendamise korral uuesti.
- Lehe-sertifikaadi kehtivusaeg analüüsitakse puhtalt Rustis töötava DER-lugejaga, mis toetab RFC 5280 vorme `UTCTime` ja `GeneralizedTime`; lehe-sertifikaadi sõrmejäljeks kasutatakse graviola SHA-256-d.
- Kaudu `ExecClock`i lugedes otse praeguse `hio` täitja vahemällu salvestatud jämeda granulaarsusega seinakella (kui käitusaega pole, kasutatakse süsteemikella), vältides sagedasi süsteemikõnesid käepüügi ja skaneerimise teedel.
- Avalikud alammodulid `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) ja `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), mille allvooluühendused saavad kordkasutada sertifikaatide analüüsimist, kTLS-i serverikonfiguratsiooni ning `SSL_CERT_FILE`/`SSL_CERT_DIR` kliendi usaldusallika kontrolli.

## Konfiguratsioon

`CertStoreCfg::new` algpoliitika:

- Standardina kasutatakse `EvictPolicy::S3Fifo`.
- Täpsete ja wildcard-kirjete arv on piiratud ning passiivsete kirjete eluiga on vaikimisi keelatud.
- Pooleliolevate laadimiste arv on piiratud ja igal laadimisel on aegumisaeg.
- Negatiivsetel vastustel on kehtivusaeg; hetkelliste tõrgete puhul kasutatakse lühemat kehtivusaega ning mõlemal liigil on oma arvupiirang.
- Määrab, kui kaua enne aegumist skaneerimine kirjed eemaldab, ning taustskaneerimise intervalli.
- TCP ja QUIC ALPN-nimekirjad on vaikimisi tühjad ning need tuleb seada selgesõnaliselt.

## Kasutamine

Järgmine näide vastab failile `examples/static_cert.rs`.

```rust
//! Pakub vahemälu kaudu TCP-le ja QUIC-ile sama kinnitatud sertifikaati.
//!
//! Vaikimisi vastab sertifikaat nii nimetatud hostidele kui ka SNI-d saatmata klientidele,
//! ning vahemälu loob ühe laadimise põhjal vastavate ALPN-nimekirjadega nii TCP- kui ka QUIC-serverikonfiguratsiooni.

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
