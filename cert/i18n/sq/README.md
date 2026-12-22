[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglisht](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Kinezisht e thjeshtuar](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Kashe dinamike me një bërthamë për certifikatat e hio.

Listener-i TLS ose pika përfundimtare QUIC kërkon konfigurimin e serverit nga kashe sipas emrit të hostit. Një emër hosti i ftohtë shkakton vetëm një ngarkim; ngarkimi përfundohet përmes `CertLoader`-it të [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md). Kërkesat konkurrente për të njëjtin emër hosti ndajnë këtë ngarkim, ndërsa certifikata me emër domenor mbulon të gjitha nëndometet e nivelit të parë me një kopje të vetme.

Kashe nuk mban primitive ndërbërthamore: gjendja ruhet në `Rc`, `RefCell` dhe `Cell`. Vetëm konfigurimi i përbashkët i kërkuar nga konstruktuesi i rustls përdor `Arc`.

## Karakteristikat kryesore

- Ngarkim SNI sipas kërkesës: ngarkohet përmes kontratës asinkrone `CertLoader` të `hio_cert_trait`. Certifikata analizohet vetëm një herë; çelësi privat përputhet me certifikatën fletë nga ofruesi graviola, dhe çdo hyrje mban njëkohësisht konfigurime serveri si për TCP, ashtu edhe për QUIC.
- Mbrojtje kundër goditjeve njëkohëse: për të njëjtin emër hosti, goditjet njëkohëse pa përfundim kryhen vetëm një herë. Çdo host ka një `Notify` që zgjon të gjithë pritësit; tabela e ngarkimeve në progres ka një kufi, dhe kur lirohen vendet, zgjohen të gjitha kërkesat në radhë; çdo ngarkim ka një kohëskadencë.
- Kashe negative e pavarur: certifikatat që mungojnë dhe ato «të ngarkuara, por tashmë të skaduara» ruhen për një minutë; gabimet e përkohshme të ngarkuesit përdorin një kohë prite më të shkurtër dhe nuk thirret kurrë `remove`.
- Zhvendosje S3-FIFO si parazgjedhje: hyrjet e reja hyjnë në radhën e vogël, ndërsa hyrjet e ripërdorura ngriten në radhën kryesore; skanimet e thjeshta nuk e ndotin radhën kryesore. Mund të zgjidhet edhe LRU, ndërsa `max_cert_cnt` kufizon numrin e hyrjeve për emrat e hostit.
- Ekzistojnë dy rrugë për skadencën: kur gjendet një hyrje me `not_after` të kaluar, ajo hiqet, ngarkuesi njoftohet dhe ngarkohet përsëri; nëse edhe ngarkimi i ri sjell një certifikatë të skaduar, njoftimi përsëritet dhe hyrja shkruhet në kashen negative. Një korutinë skanimi për çdo bërthamë është përgjegjëse për heqjen e hyrjeve që do të skadojnë brenda një dite, njoftimin për certifikatat e skaduara dhe pastrimin e hyrjeve të përdorura pak, si edhe të kashes negative。
- Certifikata me emër domenor mbulon të gjitha nëndometet e nivelit të parë; domeni kryesor analizohet veçmas. Certifikata me fushëveprim parazgjedhës i përgjigjet çdo emri hosti, përfshirë klientët që nuk kanë dërguar SNI.
- `resolve_tcp` dhe `resolve_quic` ndajnë të njëjtat hyrje, por kthejnë konfigurime me listat e tyre përkatëse ALPN; para se bërthamat e tjera të publikojnë certifikata të rinovuara, mund të përdoret `invalidate` për të hequr atë hosti, përgjigjen e tij negative dhe hyrjen parazgjedhëse të përbashkët. Hyrja parazgjedhëse shërben për të gjithë hostët, prandaj edhe hostët e tjerë që mbështeten te ajo do ta ngarkojnë përsëri gjatë analizës së radhës.
- Periudha e vlefshmërisë së certifikatës fletë analizohet nga një lexues DER i shkruar plotësisht në Rust, i cili mbështet `UTCTime` dhe `GeneralizedTime` të RFC 5280; gjurma e certifikatës fletë përdor SHA-256 të graviola.
- Përmes `ExecClock` lexohet drejtpërdrejt orja murale me granularitet të madh e ruajtur në keshin e ekzekutuesit `hio`（në mungesë të kohës së ekzekutimit, kthehet te ora e sistemit），për të shmangur thirrjet e shpeshta të sistemit në rrugët e ngarkimit të lidhjes dhe skanimit.
- Nënmodulat e publikuara `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`）dhe `client`（`ClientVerifyMode`、`client_config_builder`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`）sigurojnë ripërdorim nga modulat e poshtëme për analizën e certifikatave, konfigurimin e serverit kTLS dhe verifikimin e besimit të klientit përmes `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurimi

Politika fillestare e `CertStoreCfg::new`:

- Si parazgjedhje përdoret `EvictPolicy::S3Fifo`.
- Hyrjet e sakta dhe ato me emër domenor kanë një kufi numri; jetëgjatësia e hyrjeve të përdorura pak nuk aktivizohet si parazgjedhje.
- Numri i ngarkimeve në proces ka një kufi dhe çdo ngarkim ka një kohëskadencë.
- Përgjigjet negative kanë një jetëgjatësi; dështimet e përkohshme përdorin një jetëgjatësi më të shkurtër, dhe të dyja llojet kanë kufi numri.
- Cikël sa kohë para skadencës hiqen hyrjet nga skanimi, si dhe intervali i skanimeve në sfond.
- Listat ALPN për TCP dhe QUIC janë bosh si parazgjedhje dhe duhen vendosur shprehërisht.

## Përdorimi

Shembulli i mëposhtëm përkon me `examples/static_cert.rs`.

```rust
//! Siguron të njëjtën certifikatë montuese për TCP dhe QUIC përmes kashes.
//!
//! Fushëveprimi parazgjedhës i përgjigjet si emrave të emërtuar të hostit, ashtu edhe klientëve që nuk kanë dërguar SNI,
//! kasheja krijon konfigurime serveri TCP dhe QUIC me listat e tyre përkatëse ALPN përmes një ngarkimi të vetëm.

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
