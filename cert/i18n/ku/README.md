[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Îngilîzî](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Çînîya sade](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Kasheya dînamîk a sertîfîkayan a yek-navokî ya hio.

Guhêrkerê TLS an qada QUIC li gorî navê hostê ji kasşeyê mîhengên serverê dixwaze. Navê hostê yê serd tenê carekê barandinê pêk tîne; barandin bi `CertLoader` a [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) tê temamkirin. Daxwazên hevdem ên heman navê hostê vê barandinê parve dikin; sertîfîkaya domaina giştî jî bi kopiyekê hemû bin-domainên yek-qonaxî digire bin bandorê.

Kasşe pêkhateyên nav-navokî nahewîne: rewş di `Rc`, `RefCell` û `Cell` de tê hilanîn. Tenê mîhengên parvekirî yên ku avakera rustls pêdivî pê heye `Arc` bi kar tînin.

## Taybetmendiyên bingehîn

- Barandina SNI li gorî pêdiviyê: bi peymana asînkron a `CertLoader` ya `hio_cert_trait` tê barandin. Sertîfîka tenê carekê tê şîrovekirin; mifteya taybet bi peşkêşkerê graviola re û bi sertîfîka pelê re tê hevahengkirin, her ket têkildarî her du mîhengên serverê yên TCP û QUIC diparêze.
- Parastina li hember hilweşîna hevdem: ji bo heman navê hostê, barê hevdem ên bê encam tenê carekê tê pêkanîn. Ji bo her hostekî, `Notify` hemû kesên li bendê hişyar dike; tabloya barandina di rê de sînorê jorîn heye, dema cih tê berdan hemû daxwazên li rêzê tên hişyarkirin, û her barandinek wexta dawî heye.
- Kasheya neyînî ya serbixwe: sertîfîka tune û "piştî barandinê jixwe derbasbûyî" ji bo deqeyekê tên kasşekirin; xeletiyên kêliyê yên barîner paşveçûneke kurtir bi kar tînin û tu carî `remove` nayê gazîkirin.
- Derxistina standard a S3-FIFO: ketên nû dikevin rêza biçûk, ketên ji nû ve bikarhatî tên bilindkirin rêza sereke, skana tenê rêza sereke qirêj nake; LRU jî dikare were hilbijartin, `max_cert_cnt` hejmara ketên hostan sînordar dike.
- Derbasbûna maweyê du rêyan heye: dema ketek ku `not_after` derbas kiriye tê dîtin, ew tê rakirin, barîner tê agahdarkirin û ji nû ve tê barandin; heke barandina nû jî sertîfîkayeke derbasbûyî be, careke din tê agahdarkirin û di kasheya neyînî de tê nivîsandin. Di her navokê de korekî skanê heye ku ketên di rojekê de dê derbas bibin radibe, sertîfîkayên derbasbûyî agahdar dike, û ketên vala û kasheya neyînî paqij dike.
- Sertîfîkaya domaina giştî hemû bin-domainên yek-qonaxî digire bin bandorê, lê domaina asta jorîn bi serê xwe tê şîrovekirin; sertîfîkaya mîhengê standard ji bo her hostê bersiv dide, tevî xerîdarên ku SNI naneşandine.
- `resolve_tcp` û `resolve_quic` heman rêzikan parve dikin, lê her yek konfigurasyona lîsteya ALPN a xwe vedigerîne; berî ku navendên din sertîfîkaya nûvekirî belav bikin, bi `invalidate` ew host, bersiva wî ya neyînî û rêzika standard a parvekirî dikarin werin jêbirin. Rêzika standard ji bo hemû hostan xizmet dike, ji ber vê yekê hostên din ên ku lê girêdayî ne jî di çareserkirina paşîn de dê ji nû ve bên barandîn.
- Maweya sertîfîkaya pelê ji aliyê xwendekarekî DER yê bi tevahî Rust ve tê şîrovekirin, piştgiriya `UTCTime` û `GeneralizedTime` yên RFC 5280 dike; tiliya sertîfîkaya pelê SHA-256 ya graviola bi kar tîne.
- Bi `ExecClock` rasterast demjimêra dîwarî ya nîşan-qata ya ku ji hêla pêkxerê `hio` yê niha ve hatî hejandin tê xwendin (heke dema çalak tune be, vedigere demjimêra pergalê), da ku li ser rêçên destlidan û skankirinê gaziyên pergalê yên pir caran bên dûrxistin.
- Modûlên jêrîn ên vekirî `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) û `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) tên vekirin, da ku aliyên jêrîn şiroveya sertîfîkayan, sazûnama aliyê xizmetkarê kTLS û kontrolkirina baweriya xerîdar a `SSL_CERT_FILE`/`SSL_CERT_DIR` vebirrin.

## Mîheng

Sîyasetên destpêkê yên `CertStoreCfg::new`:

- Bi standard `EvictPolicy::S3Fifo` bi kar tîne.
- Ji bo ketên tam û yên domaina giştî sînorê hejmarê heye; bi standard temenê valahiyê nayê çalak kirin.
- Ji bo barandinên di rê de sînorê hejmarê heye, her barandin demjimêrê sînorî heye.
- Bersivên neyînî temenek heye, têkçûnên kêliyê temenek kurtir bi kar tînin, her du sînorê hejmarê xwe yê heye.
- Ka skan çiqas berî derbasbûnê ketan radibe, û navbera skanên paşxaneyê.
- Lîsteyên ALPN yên TCP û QUIC bi standard vala ne, divê bi awayekî eşkere bên danîn.

## Bikaranîn

Mînaka li jêr bi `examples/static_cert.rs` re têkildar e.

```rust
//! Bi kasşeyê ji bo TCP û QUIC heman sertîfîkaya fixture peyda dike.
//!
//! Mîhengê standard ji bo hem hostên bi nav û hem jî xerîdarên ku SNI naneşandine bersiv dide,
//! Kasşe bi barandineke yekcarî mîhengên serverê yên TCP û QUIC bi lîsteyên ALPN yên xwe ava dike.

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
