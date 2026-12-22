[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Englenska](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Einfalt kínverskt](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Dýnamísk vottorðageymsla hio fyrir einan kjarna.

TLS-hlustari eða QUIC-endipunktur biður geymsluna um þjónustuaðgerðir eftir gagnaheiti. Kald gagnaheiti kalla fram aðeins eina hleðslu, sem framkvæmað er með `CertLoader` úr [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); samtímis beiðnir með sömu gagnaheiti deila hleðslunni, en víðgripavottorð yfirskrifa alla einstiga undirgripi með einu eintaki.

Geymslan geymir engar upplýsingar sem krossa kjarnamörk: ástand er geymt í `Rc`, `RefCell` og `Cell`. Aðeins sameiginlegar uppsetningar sem smiðjar rustls krefjast nota `Arc`.

## Helstu eiginleikar

- SNI-hleðsla að þörfum: hleðslu er framkvæmt með ósamstilltu `CertLoader`-samningi `hio_cert_trait`. Vottorð er greint aðeins einu sinni, einkalykill er paraður við blaðvottorð af graviola-veitanda, og hvert skráð efni geymir bæði TCP- og QUIC-þjónustuaðgerðir.
- Vernd gegn samþrýstingarspillingu: Samþrýstandi ófundir fyrir sömu gagnanöfn keyra aðeins eina hleðslu. Eitt `Notify` fyrir hverja vél vekur alla biðjendur, hleðslutöfla í vinnslu hefur hámark, og þegar pláss er leyst vekast allir biðjandi fyrirspurnir; hleðsla hefur tímatakmark.
- Sérstök neikvæð geymsla: vantar vottorð og „úrelt við hleðslu" eru geymd í eina mínútu; bráðabirgðavilla hleðsluleysts notar styttri endurtekningartíma og `remove` er aldrei kallað.
- Sjálfgefin S3-FIFO-útskipun: ný efni fara í litla röð, endurnýjuð efni lyfta upp í aðalröð og hreint skanið mengar ekki aðalröðina; LRU má einnig velja, og `max_cert_cnt` takmarkar fjölda gagnaheitisefna.
- Tveir vegar eru til úrelse: ef efni sem er komið fram úr `not_after` er fundið, er fjarlægt, tilkynnt til hleðsluleysts og endurhleðst einu sinni; ef endurhleðslan skilar enn úreltu vottorði, er aftur tilkynnt og skrifað í neikvæðu geymsluna. Einn skanarþráður á hverjum kjarna sér um að fjarlægja efni sem verða úrelt innan dags, tilkynna úrelt vottorð og hreinsa óvirkt efni og neikvæðu geymsl
- Vildkortsvottar ná yfir alla undirdómena á einu stigi en aðaldómenin er greind fyrir sig; vottar með sjálfgefnu gildissviði svara hvaða vert sem er, þar á meðal viðskiptavinum sem senda ekki SNI.
- `resolve_tcp` og `resolve_quic` deila sömu upplýsingum, en skila stillingum með sínum eigin ALPN-listum; áður en önnur kjarni birtir endurnýjað vottorð má nota `invalidate` til að farga vél, neikvæða svari hennar og sameiginlegum sjálfgefnunum upplýsingunum. Sjálfgefnu upplýsingarnar þjóna öllum vélum, þannig að aðrar vélar sem treysta á þær hlaða þeim einnig aftur við næstu greiningu.
- Gildistími blaðvotta er túlkaður af DER-aflesi sem er hreint á Rust og styður `UTCTime` og `GeneralizedTime` samkvæmt RFC 5280; fingurmerki blaðvotta eru reiknuð með SHA-256 úr graviola.
- Með því að lesa beint með `ExecClock` fæst grofkornað veggklukka sem núverandi `hio`-keyrslueining geymir í skyndiminni (ef engin keyrslutími er í boði, er kerfisklukkan notuð í staðinn), sem forðar endurtekinum kerfisboðum á handabaráttu- og skannaleiðum.
- Opinar undireiningarnar `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) og `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), svo niðstreymiseiningar geti endurnýtað vottorðsgreiningu, kTLS-þjónustustillingar og traustprófun viðskiptavina fyrir `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Stillingar

Upphafsstefna `CertStoreCfg::new`:

- Sjálfgefið er notað `EvictPolicy::S3Fifo`.
- Fjöldi upptaka fyrir nákvæma og vildkortsdómena er takmarkaður; sjálfgefið er óvirktími ekki virkjaður.
- Fjöldi lestra sem eru á ferðinni er takmarkaður og hver lestur hefur tímatök.
- Neikvæð svör hafa líftíma, augnabliksmistök nýta styttri líftíma og fjöldi beggna tegunda er takmarkaður.
- Hversu frumvarp áður en gildistími lítir út er skannað til að fjarlægja upptökur, auk bils milli bakgrunnsskana.
- ALPN-listar fyrir TCP og QUIC eru tómir sjálfgefið og þurfa að vera stilltir með vitund.

## Notkun

Eftirfarandi dæmi samsvarar `examples/static_cert.rs`.

```rust
//! Veitir sömu prófvottara fyrir TCP og QUIC með gagnagrunni.
//!
//! Sjálfgefið gildissvið svarar bæði nefnum vertum og viðskiptavinum sem senda ekki SNI,
//! Gagnagrunninn smíðar TCP- og QUIC-þjónustustillingar með sínum ALPN-listum í einum lestri.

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
