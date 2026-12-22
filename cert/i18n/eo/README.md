[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angla](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Simpligita ĉina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

La unukerna dinamika atestila bufero de hio.

TLS-aŭskultiloj aŭ QUIC-finoj petas de la bufero la servilan agordon laŭ hostnomo. Malvarma hostnomo iniciatas nur unu ŝarĝon, plenumatan per la `CertLoader` de [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); samtemaj petoj por la sama hostnomo dividas tiun ŝarĝon, kaj ĝenerala domajna atestilo per unu kopio kovras ĉiujn ĝiajn ununivelajn subdomajnojn.

La bufero ne tenas interkernajn primitivojn: la stato troviĝas en `Rc`, `RefCell` kaj `Cell`. Nur la kune uzata agordo postulata de la rustls-konstruilo uzas `Arc`.

## Ĉefaj trajtoj

- Ŝarĝo laŭ postulo per SNI: ŝarĝado per la asinka `CertLoader`-kontrakto de `hio_cert_trait`. La atestilo estas analizata nur unufoje; la privata ŝlosilo kongruas al la folia atestilo per la graviola provizanto, kaj ĉiu enigo samtempe konservas TCP- kaj QUIC-servilajn agordojn.
- Protekto kontraŭ samtempa tralego: por la sama hostnomo, samtempaj misvenkoj efektivigas nur unu ŝarĝon. Por ĉiu hosto unu `Notify` vekiĝigas ĉiujn atendantojn; la tabelo de enproceza ŝarĝo havas supran limon; liberigante spacon oni vekiĝigas ĉiujn vindentajn petojn; unuopa ŝarĝo havas tempolimon.
- Sendependa negativa bufero: atestiloj mankantaj kaj „jam eksvalidiĝintaj tuj post ŝarĝo" estas konservataj unu minuton; momentaj eraroj de la ŝarĝilo uzas pli mallongan evitperiodon, kaj `remove` neniam estas vokata.
- Defaŭlta S3-FIFO-elmovo: novaj enigoj eniras la malgrandan vicon, reuzataj enigoj estas promociataj al la ĉefa vico, kaj simpla skanado ne malpurigas la ĉefan vicon; ankaŭ LRU estas elektebla, kaj `max_cert_cnt` limigas la nombron de hostaj enigoj.
- Ekzistas du vojoj por eksvalidiĝo: kiam trafita enigo jam pasis `not_after`, ĝi estas forigita, la ŝarĝilo estas informita kaj la ŝarĝo estas ripetata; se la reŝarĝita atestilo ankaŭ estas eksvalidiĝinta, la ŝarĝilo estas denove informita kaj la rezulto estas skribita en la negativan buferon. Unu skanada koreto por ĉiu kerno forigas enigojn kiuj eksvalidiĝos ene de unu tago, informas pri jam eksvalidiĝintaj atestiloj, kaj purigas senaktivajn enigojn kaj la negativan buferon.
- Ĝenerala domajna atestilo kovras ĉiujn ununivelajn subdomajnojn; supraj domajnoj estas analizataj aparte. Defaŭlta agordkampeno respondas al ajna hostnomo, inkluzive de klientoj kiuj ne sendis SNI.
- `resolve_tcp` kaj `resolve_quic` dividas la saman eniron, sed donas konfigurojn kun siaj propraj ALPN-listoj; antaŭ ol aliaj kernoj publikigas renovigitajn atestilojn, oni povas per `invalidate` forĵeti tiun hoston, ĝian negativan respondon kaj la komunan defaŭltan eniron. La defaŭlta eniro servas al ĉiuj hostoj, do aliaj hostoj dependaj de ĝi ankaŭ reŝarĝos ĝin ĉe la sekva resolvo.
- La valideca periodo de folia atestilo estas analizata de tute Rusta DER-legilo, kiu subtenas `UTCTime` kaj `GeneralizedTime` laŭ RFC 5280; la fingrospuro de la folia atestilo uzas SHA-256 de graviola.
- Per `ExecClock` rekte legi la nunan grangranan murhorloĝon kaŝmemoritan de la `hio`-ekzekutanto (sen tempodeveno, revenu al la sistema horloĝo), por eviti oftajn sistemajn alvokojn sur la vojoj de manŝakado kaj skanado.
- Publikaj submoduloj `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`） kaj `client`（`ClientVerifyMode`、`client_config_builder`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`）， por ke malsupaj konsumantoj povu reuzi la atestilan analizon, la kTLS-servilan agordon kaj la klientan fidan kontrolon per `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfiguro

La komenca politiko de `CertStoreCfg::new`:

- Defaŭlte oni uzas `EvictPolicy::S3Fifo`.
- Precizaj kaj ĝeneraligitaj domajnaj enigoj havas nombrajn limojn; defaŭlte la senaktiveca vivdaŭro ne estas aktivigita.
- Enprocesaj ŝarĝoj havas nombrajn limojn, kaj ĉiu ŝarĝo havas tempolimon.
- Negativaj respondoj havas vivdaŭron; momentaj malsukcesoj uzas pli mallongan vivdaŭron, kaj ambaŭ tipoj havas proprajn nombrajn limojn.
- Kiom da tempo antaŭ la eksvalidiĝo la skanado forigas enigojn, kaj la intervalo de la fona skanado.
- La ALPN-listoj por TCP kaj QUIC estas defaŭlte malplenaj kaj devas esti eksplicite agorditaj.

## Uzo

La jena ekzemplo respondas al `examples/static_cert.rs`.

```rust
//! Per kaŝmemo oni provizas al TCP kaj QUIC la saman fiksan atestilon.
//!
//! La defaŭta amplekso samtempe respondas al nomitaj gastoj kaj al klientoj, kiuj ne sendis SNI,
//! La kaŝmemo konstruas per unu ŝarĝo la TCP- kaj QUIC-serverajn konfigurojn, ĉiu kun sia propra ALPN-listo.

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
