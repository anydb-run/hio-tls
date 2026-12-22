[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angļu valoda](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Vienkāršā ķīniešu valoda](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio viencēru dinamiskā sertifikātu kešatmiņa.

TLS klausītājs vai QUIC gals pēc domēna vārda pieprasa no kešatmiņas servera konfigurāciju. Jauns domēna vārds izraisa tikai vienu ielādi, kuru veic [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) moduļa `CertLoader`; vienlaicīgi pieprasījumi pēc tā paša domēna vārda izmanto vienu un to pašu ielādi, savukārt plašā domēna sertifikāts ar vienu kopiju aizstāj visus tā viena līmeņa apakšdomēnus.

Kešatmiņa neuzglabā starpcēru primitīvus: stāvoklis tiek turēts `Rc`, `RefCell` un `Cell`. Tikai rustls konstruktoram nepieciešamā koplietotā konfigurācija izmanto `Arc`.

## Galvenās funkcijas

- SNI ielāde pēc pieprasījuma: ielāde tiek veikta, izmantojot `hio_cert_trait` asinhrono `CertLoader` saskarni. Sertifikāts tiek parsēts tikai vienreiz, privātā atslēga tiek saskaņota ar gala sertifikātu, izmantojot graviola nodrošinātāju, un katrā ierakstā saglabātas gan TCP, gan QUIC servera konfigurācijas.
- Vienlaicīgu caursitiena aizsardzība: vienam un tam pašam domēna nosaukumam vienlaicīgu ne-trāpījumu gadījumā tiek izpildīta tikai viena ielāde. Katram domēna nosaukumam viens `Notify`, kas modina visus gaidītājus; notiekošo ielāžu tabulai ir ierobežojums, brīvojot slotu tiek modināti visi rindā esošie pieprasījumi, un katram ielādes procesam ir laika limits.
- Neatkarīga negatīvo atbilžu kešatmiņa: sertifikātu trūkuma un „ielādēts, bet jau derīgs beidzies" ieraksti tiek glabāti vienu minūti; ielādētāja momentānās kļūdas izmanto īsāku atkārtotu mēģinājumu aizkavi, un `remove` netiek izsaukts nekad.
- Noklusējuma S3-FIO izmešana: jauni ieraksti nonāk mazajā rindā, bet atkārtoti izmantoti ieraksti tiek pārcelti uz galveno rindu; tīra skenēšana nepasliktina galvenās rindas stāvokli. Var izvēlēties arī LRU, un `max_cert_cnt` ierobežo domēnu ierakstu skaitu.
- Ir divi derīguma termiņa beigu apstrādes ceļi: ja tiek atrasts ieraksts, kura `not_after` ir pagājis, tas tiek noņemts, ielādētājs tiek informēts un ieraksts tiek pārlādēts; ja arī pēc pārlādes sertifikāts joprojām ir derīgs beidzies, ielādētājs tiek informēts atkārtoti, un ieraksts tiek ievietots negatīvo atbilžu kešatmiņā. Katrā cērumā darbojas skenēšanas kordināts, kas noņem ierakstus, kuru derīguma termiņš beigsies dienas laikā, informē par jau beigušies sertifikātiem un notīra neaktīvos ierakstus un negatīvo atbilžu kešatmiņu.
- Plašā domēna sertifikāts aptver visus viena līmeņa apakšdomēnus, bet augstākā līmeņa domēni tiek parsēti atsevišķi; noklusējuma darbības jomas sertifikāts atbild uz jebkuru domēnu, tostarp klientiem, kuri nav nosūtījuši SNI.
- `resolve_tcp` un `resolve_quic` koplieto vienu un to pašu ierakstu, taču atgriež konfigurāciju ar saviem ALPN sarakstiem; pirms citi kodoli publicē atjauninātu sertifikātu, var izmantot `invalidate`, lai noraidītu šo domēna nosaukumu, tā negatīvo atbildi un kopīgo noklusējuma ierakstu. Noklusējuma ieraksts apkalpo visus domēna nosaukumus, tāpēc arī citi domēna nosaukumi, kas no tā ir atkarīgi, nākamajā risināšanas reizē tiks atkārtoti ielādēti.
- Gala sertifikāta derīguma termiņu parsē tīri Rust izstrādāts DER lasītājs, kas atbalsta RFC 5280 `UTCTime` un `GeneralizedTime`; gala sertifikāta īsumu aprēķina, izmantojot graviola SHA-256.
- Izmantojot `ExecClock`, tieši nolasiet pašreizējā `hio` izpildītāja kešatmiņā glabāto rupjās granularitātes sienas laiku (ja nav izpildlaika, izmanto sistēmas pulksteni), lai izvairītos no biežām sistēmas izsaukumiem rokasspiediena un skenēšanas ceļos.
- Atklājiet apakšmoduļus `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) un `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), lai lejupstraumes komponentes varētu atkārtoti izmantot sertifikātu parsēšanu, kTLS servera konfigurāciju un klientu uzticamības pārbaudi, izmantojot `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurācija

`CertStoreCfg::new` sākotnējā politika:

- Noklusējumā izmantota `EvictPolicy::S3Fifo`.
- Precīzu un plašo domēnu ierakstu skaitam ir ierobežojums; noklusējumā neaktivitātes termiņš nav iespējots.
- Aktīvajām ielādēm ir skaita ierobežojums, un katrai ielādei ir laika limits.
- Negatīvajām atbildēm ir glabāšanas laiks; momentānām kļūdām tas ir īsāks, un abiem ir atsevišķi skaita ierobežojumi.
- Laiks pirms derīguma termiņa beigām, kad skenēšana noņem ierakstus, un fona skenēšanas intervāls.
- TCP un QUIC ALPN saraksti noklusējumā ir tukši un jāiestata skaidri.

## Izmantošana

Tālāk dotais piemērs atbilst `examples/static_cert.rs`.

```rust
//! Izmantojot kešatmiņu, TCP un QUIC tiek nodrošināts viens un tas pats testēšanas sertifikāts.
//!
//! Noklusējuma darbības joma atbild gan uz nosauktiem domē
//! Kešo TCP un QUIC servera konfigurācijas, kuras ar vienu ielādi izveido atsevišķus ALPN sarakstus.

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
