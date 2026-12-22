[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Saesneg](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Cieineg Syml](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Cyswlt cerfwdi dynegol un-sarn hio.

Mae dynlysgwyr TLS neu fannau QUIC yn gofyn am gynlluniad gweinyddol i'r cyswlt yn ôl enw gwesteiwr. Nid yw enw gwesteiwr oer ond yn achosi llwytho unwaith, caiff y llwytho ei gwblhau trwy `CertLoader` [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); mae caeys concordant o'r un enw gwesteiwr yn rhannu'r llwytho hwn, ac mae cerfyd parth enw gwrthddrwychol yn cwmpasu pob is-barth ar un lefel ag un copi.

Nid yw'r cyswlt yn dal elfennau rhwng-sarn: mae cyflwr mewn `Rc`, `RefCell` a `Cell`. Dim ond y cyfluniad rhannu a ofnir gan adeiladwydd rustls sy'n defnyddio `Arc`.

## Nodweddau craidd

- Llwytho SNI ar alw: llwythir trwy gytgord `CertLoader` asyncron `hio_cert_trait`. Nid yw'r cerfyd ond yn cael ei ddeall unwaith, cynghaeir yr allwedd bersonol â'r cerfyd dail gan ddarparwr graviola, ac mae pob cofnod yn dal dau gynlluniad gweinyddol ar yr un pryd, TCP a QUIC.
- Diogelu rhag bwrw cydamserol: dim ond unwaith y mae llwythiad yn cael ei gynnal pan fydd angyfarwyddiadau cydamserol i'r un enw gwesteiwr. Mae `Notify` unigol ar gyfer pob gwesteiwr yn deffro'r holl arosyddion, mae gan y tabl llwytho ar y taith egor terfyn uchaf, caiff holl geisiadau yn y becyn eu deffro wrth ryddhau slotiau, ac mae gan bob llwythiad amser allan.
- Cyswlt negatif annibynol: cachir "dim cerfyd" a "wedi ei lasio ar lwytho" am un munud; defnyddir gwrth-ddwylo byrrach ar gyfer gwallau dros dro gan y llwythwr, ac ni chaiff `remove` ei galw erioed.
- Gollwng S3-FIFO wrth ddewis: mae cofnodion newydd yn mynd i'r rwch bach, caiff cofnodion a ail-ddefnyddir eu hysbyldu i'r rwch brif, nid yw arholiad pur yn llygru'r rwch brif; gellir dewis LRU hefyd, mae `max_cert_cnt` yn cyfyngu nifer cofnodion y gwesteiwr.
- Mae dau ffyrdd o lasiant: pryd yn daro cofnod sydd wedi losgi `not_after`, caiff ei dynnu, adroddir i'r llwythwr, a'i ail-lwytho unwaith; os yw'r ail-lwytho yn dal i fod yn gerrfyd wedi ei lasio, adroddir eto a sgrifennir i'r cyswlt negatif. Mae un co-dealiad arholu fesul sarn yn gyfrifol am dynnu cofnodion a lasir o fewn diwrnod, adrodd cerfwdi wedi eu lasio, a glirio cofnodion gwag a'r cyswlt negatif.
- Mae cerfwdi parth enw gwrthddrwychol yn cwmpasu pob is-barth ar un lefel, ac mae'r parth enw am canol yn cael ei ddeall yn annibynnol; mae cerfyd ysgwyd ddiof yn ateb unrhyw gwesteiwr, gan gynnwys cleientiaid sydd heb anfon SNI.
- Mae `resolve_tcp` a `resolve_quic` yn rhannu'r un set o gofnodion, ond yn dychwelyd eu hymgwysiadau ALPN eu hunain; cyn i gronfeydd eraill gyhoeddi tystiolaethau adnewyddiedig, gellir defnyddio `invalidate` i ddileu'r gwesteiwr hwnnw, ei atebion negyddol a'r cofnod rhagosbarth cyffredin. Mae'r cofnod rhagosbarth yn gwasanaethu pob gwesteiwr, felly bydd gwesteion eraill sy'n dibynnu arno yn ail-lwytho wrth ymgynghori nesaf.
- Mae dilysrwydd cerfyd dail yn cael ei ddeall gan ddarllenydd DER pur Rust, sy'n cefnogi `UTCTime` a `GeneralizedTime` RFC 5280; mae print-felin cerfyd dail yn defnyddio SHA-256 o graviola.
- Drwy `ExecClock`, darllenir yn uniongyrchol yr oriau wal bras-grain a gachir gan weithredydd `hio` presennol (yn dychwelyd at oriau'r system os nad oes amgylchedd rhedeg), gan osgoi galwadau system digyranoledig ar y llwybr cyd-ddeall a sganio.
- Cyhoeddir yr is-fodiwlau `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) a `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), er defnydd iawn gan gydrannau islaw ar gyfer dadansoddi tystysgrifau, cyfluniad gweinydd kTLS, a gwiriad ymddiriedaeth cleient `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Cyfluniad

Egwyddor cychwynnol `CertStoreCfg::new`:

- Defnyddir `EvictPolicy::S3Fifo` wrth ddewis.
- Mae terfyn ar nifer cofnodion parth enw union a gwrthddrwychol, ac nid yw oedran gwag yn cael ei chynnal wrth ddewis.
- Mae terfyn ar nifer llwythi yn y gwylo, ac mae terfyn amser ar bob llwytho unigol.
- Mae oedran ar atebion negyddol, defnyddir oedran byrrach ar fethiannau dros dro, ac mae terfyn nifer ar bob un.
- Faint o amser cyn lasiant yw cofnodion yn cael eu tynnu gan yr arholiad, a rhywngwyneb yr arholiad cefndir.
- Mae rhestrau ALPN TCP a QUIC yn wag wrth ddewis, ac rhaid eu gosod yn awgrymus.

## Defnydd

Mae'r enghraifft a ganlyn yn cyfateb i `examples/static_cert.rs`.

```rust
//! Darparu'r un cerfyd fflach i TCP a QUIC trwy'r cyswlt.
//!
//! Mae ysgwyd ddiof yn ateb gwesteiwyr enwedig a chleientiaid heb anfon SNI ar yr un pryd,
//! Mae'r cyswlt yn defnyddio un llwytho i adeiladu cyfluniadau gweinydd TCP a QUIC gyda'u rhestrau ALPN unigol.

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
