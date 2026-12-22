[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Gàidhlig](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Càch dhearbhadh dinamach aon-chrois airson hio.

Faighidh làisteilichean TLS no crìochan QUIC còmaidh taobh an t-seirbheiseach bhon chàch a thaobh ainm-òstair. Chan eil ainm-òstair fionnar a' brosnachadh ach aon luchdadh, air a choileadheadh le `CertLoader` [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); roinnidh iarrtasan co-chothromach air an aon ainm-òstair an luchdadh seo, is gheibhear còmaidh a h-uile fo-àireachd aon-ìre le dearbhadh fiolm aon lethbhreac.

Chan eil prìomh-ghnìomhan eadar-chroiseach aig a' chàch: tha staid ann an `Rc`, `RefCell` is `Cell`. Chan eil ach còmaidh roinneil a tha riatanach don togalaiche rustls a bhruidheanas `Arc`.

## Prìomh fheartan

- Luchdadh SNI mar a dh'fheumar: air a luchdadh tro chonrach `CertLoader` neo-choiseanta de `hio_cert_trait`. Chan eil dearbhaidhean air an dearbhadh ach aon uair, thèid iuchraichean prìobhaideach a choileadadh le fo-thoiseachadh graviola is dearbhadh-duilleag, is gheibhear dà chòmaidh an t-seirbheiseach (TCP is QUIC) aig gach aonad.
- Dìon an aghaidh briseadh co-shìnte: nuair a thachras mì-thoraidhean co-shìnte airson an aon ainm-òsta, thèid aon luchdachadh a-mhàin a dhèanamh. Airson gach òsta, nì aon `Notify` gach neach-foighidh a dhùsgadh; tha uachdar riaraichte air an taobhlaidh luchdachaidh a tha air an rathad, agus nuair a thèid slota a leigeil ma sgaoil, nì iad a h-uile iarrtas anns an làimh a dhùsgadh; tha crìoch-àm air gach luchdachadh.
- Càch-dhiullachd eadhonach: 'gun dhearbhadh' is 'air a luchdadh ach seach' airson mionaid; bidh mearachdan fàn-taice an luchdaiche a' cleachdadh ais-tharrgaidh nas giorra, is chan eil `remove` air a ghairm a-riamh.
- Sgaradh S3-FIFO às deidh: thèid aonadan ùra a-steach don t-seòlaiche beag, thèid aonadan a chleachdar a-rithist a thogail chun an t-seòlaiche mhòir, is cha mhealaich sgan fìor an t-seòlaiche mhòir; faodaidh LRU a bhith air a thaghadh cuideachd, is tha `max_cert_cnt` a' cur crìoch air an àireamh aonadan òstair.
- Tha dà shlighe aig ùine-thuirt: ma bhuaillear aonad thar `not_after`, thèid e a thoirt air falbh, air aithisg a chur ris an luchdaiche is a dhath-chuairteachd aon uair; ma tha an dàth-chuairteachd fhathast mar dhearbhadh seach, thèid aithisg a-rithist is sgrìobhadh don chàch-dhiullachd. Bidh aon co-ghnìomhaiche sgan aig gach crois a' toirt air falbh aonadan a bheir ùine-thuirt a-staigh latha, a' cur aithisg air dearbhaidhean seach ceann-latha, is glanadh aonadan saor is a' chàch-dhiullachd.
- Tha dearbhaidhean fiolm a' còmhdach a h-uile fo-àireachd aon-ìre, is thèir àireachdan a-staigh an ùine a' dearbhadh fa leth; bidh dearbhaidhean raoin àbhaisteach a' freagairt do òstair sam bith, a' gabhail a-steach eòlraichean nach cuir SNI.
- Tha `resolve_tcp` agus `resolve_quic` a' co-roinn an aon set de naidheachdan, ach tha iad a' tilleadh rèiteachaidhean le liostaichean ALPN fa-leth; mus cuir crios eile a-mach teisteanas air a ùrachadh, faodar `invalidate` a chleachdadh gus an t-òsta sin, a fhreagairtean àicheil agus an naidheachd àbhaisteach cho-roinnte a chur às. Tha an naidheachd àbhaisteach a' frithealadh gach òsta, agus mar sin nì òstaichean eile a tha an urra ris ath-luchdachadh aig an ath phuing-lorgaidh.
- Thèir dualchas a' chòraidh-dhuilleig a leugh le leughadair DER Rust fìor, a' cur taic ri `UTCTime` is `GeneralizedTime` de RFC 5280; bidh sùil-fhorta an dearbhaidh-dhuilleig a' cleachdadh SHA-256 bho graviola.
- Leis `ExecClock` leugh gu dìreach an clog-balla gràineil a tha an gnìomhaiche `hio` a' cacheachadh an-dràsta (mura h-eil runtime ann, till chun chlog an t-siostaim), gus gairmean-siostaim tric air slighean làmh-shàbhaladh agus sgrùdadh a sheachnadh.
- Tha am fo-mhòdalan `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) agus `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) fosgailte, airson ath-chleachdadh le modalan sìos-sruth ann an parsadh teisteanasan, rèiteachadh frithealaiche kTLS, agus dearbhadh earbsa neach-cleachdaidh le `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Còmaidh

Poileasaidh toisich `CertStoreCfg::new`:

- Tha `EvictPolicy::S3Fifo` air a chleachdadh gu dìreach.
- Tha crìochan àireamh aig aonadan mionaideach is fiolm; chan eil beatha saor air a chur an gnìomh gu dìreach.
- Tha crìoch àireamh aig luchdadh anns an obair, is tha ùine-thuiris aig aon luchdadh.
- Tha beatha aig freagairtean diultach, bidh easbhaidhean fàn-taice a' cleachdadh beatha nas giorra, is tha crìochan àireamh aig gach aon.
- Dè cho fada 's a tha sgan a' toirt air falbh aonadan ro ùine-thuirt, is eadar-ama sgan cùl-fhons.
- Tha liostan ALPN TCP is QUIC falamh gu dìreach, feumach air an cur gu dearbhach.

## Cleachdadh

Tha an eisimplear gu h-ìosal a' freagairt ri `examples/static_cert.rs`.

```rust
//! A' seirbheiseachd an aon dhearbhadh seasmhach ris TCP is QUIC tro chàch.
//!
//! Bidh raoin àbhaisteach a' freagairt do òstair ainmichte is eòlraichean gun SNI aig an aon àm,
//! Bidh an càch a' togail còmaidhean an t-seirbheiseach TCP is QUIC le liostan ALPN fhèin aon luchdadh.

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
