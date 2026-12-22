[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglų](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Paprastoji kinų](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio vieno branduolio dinaminė sertifikatų talpykla.

TLS klausytojas arba QUIC galinis taškas pagal hosto pavadinimą iš talpyklos prašo serverio konfigūracijos. Šaltas hosto pavadinimas sukelia įkėlimą tik vieną kartą; jį atlieka [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) `CertLoader`. To paties hosto pavadinimo lygiagretūs užklausimai dalijasi šiuo įkėlimu, o plataus domeno sertifikatas viena kopija apima visus jo vieno lygio subdomenus.

Talpykla nelaiko tarpbranduolinių primityvų: būsena saugoma `Rc`, `RefCell` ir `Cell`. Tik rustls konstruktoriaus reikalaujama bendra konfigūracija naudojama per `Arc`.

## Pagrindinės savybės

- SNI įkėlimas pagal poreikį: per `hio_cert_trait` asinchroninį `CertLoader` kontraktą. Sertifikatas analizuojamas tik vieną kartą, privatus raktas susiejamas su lapo sertifikatu per graviola teikėją, o kiekviename įraše išsaugomos tiek TCP, tiek QUIC serverio konfigūracijos.
- Konkurencinio pralaužimo apsauga: tam pačiam hosto vardui konkurentiniai nepataikymai sukelia tik vieną įkėlimą. Kiekvienas hostas turi vieną `Notify`, pažadinantį visus laukiančiuosius; einamųjų įkėlimų lentelė turi viršutinę ribą, o atlaisvinant lizdą pažadinami visi eilėje laukiantys užklausimai; kiekvienas įkėlimas turi laiko limitą.
- Nepriklausoma neigiamų atsakymų talpykla: „sertifikato nėra" ir „įkėlus paaiškėjo, kad pasibaigė galiojimas" saugomi minutę; įkėliklio momentinės klaidos naudoja trumpesnį atidėjimą, o `remove` niekada nekviečiamas.
- Numatytoji S3-FIFO šalinimo politika: nauji įrašai patenka į mažąją eilę, pakartotinai panaudoti įrašai perkelti į pagrindinę eilę, o vien skenavimas neužteršia pagrindinės eilės; galima pasirinkti ir LRU, o `max_cert_cnt` riboja hosto įrašų skaičių.
- Galiojimo pabaigos apdorojimas turi du kelius: pataikius į įrašą, kurio `not_after` jau praėjo, jis pašalinamas, įkėliklui pranešama ir atliekamas dar vienas pakartotinis įkėlimas; jei pakartotinis įkėlimas vis dar grąžina pasibaigusį sertifikatą, vėl pranešama ir įrašoma į neigiamų atsakymų talpyklą. Kiekviename branduolyje veikia viena skenavimo gija, pašalinanti per parą pasibaigsiančius įrašus, pranešanti apie jau pasibaigusius sertifikatus ir valanti neaktyvius įrašus bei neigiamų atsakymų talpyklą.
- Plataus domeno sertifikatas apima visus vieno lygio subdomenus, o aukščiausiojo lygio domenas analizuojamas atskirai; numatytojo taikymo srities sertifikatas atsako bet kuriam hostui, įskaitant klientus, nesiuntusius SNI.
- `resolve_tcp` ir `resolve_quic` dalijasi tuo pačiu įrašu, tačiau grąžina atitinkamas ALPN sąrašų konfigūracijas; prieš kitiems branduoliams paskelbiant atnaujintus sertifikatus galima naudoti `invalidate`, kad būtų panaikintas atitinkamas hostas, jo neigiami atsakymai ir bendras numedžiotojas įrašas. Numedžiotojas įrašas aptarnauja visus hostus, todėl kiti hostai, nuo jo priklausantys, kitą kartą atlikdami analizę taip pat vėl įkels duomenis.
- Lapo sertifikato galiojimo laikotarpį analizuoja grynojo Rust DER skaitytuvas, palaikantis RFC 5280 `UTCTime` ir `GeneralizedTime`; lapo sertifikato pirštų atspaudžiui naudojamas graviola SHA-256.
- Naudodami `ExecClock` tiesiogiai nuskaitome dabartinio `hio` vykdytuvo talpykloje saugomą grubios detalizacijos sieninio laikrodžio vertę (jei veikimo laikiklio nėra, grįžtama prie sistemos laikrodžio), taip išvengiant dažnų sistemos paskvietimų sutarimo ir nuskaitymo keliuose.
- Atskleidžiame submodulius `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) ir `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), kad žemesnio lygio komponentai galėtų pakartotinai naudoti sertifikatų analizę, kTLS serverio konfigūraciją bei kliento patikimumo tikrinimą pagal `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigūracija

`CertStoreCfg::new` pradinė politika:

- Numatytoji `EvictPolicy::S3Fifo`.
- Tikslių ir plataus domeno įrašų skaičius ribojamas, neaktyvumo laikotarpis numatytoji neįjungtas.
- Einamų įkėlimų skaičius ribojamas, kiekvienas įkėlimas turi laiko limitą.
- Neigiami atsakymai turi galiojimo laikotarpį, momentiniai nesklandymai – trumpesnį; abiem atvejais atskirai ribojamas skaičius.
- Laikas iki galiojimo pabaigos, per kurį skenavimas pašalina įrašus, ir foninio skenavimo intervalas.
- TCP ir QUIC ALPN sąrašai numatytoji tušti, juos reikia nustatyti aiškiai.

## Naudojimas

Žemiau pateiktas pavyzdys atitinka `examples/static_cert.rs`.

```rust
//! Per talpyklą tiekiamas tas pats bandymui skirtas sertifikatas TCP ir QUIC.
//!
//! Numatytoji taikymo sritis atsako tiek vardiniam hostui, tiek klientams, nesiuntusiems SNI,
//! Talpykla vienu įkėlimu sukuria atitinkamų ALPN sąrašų TCP ir QUIC serverio konfigūracijas.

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
