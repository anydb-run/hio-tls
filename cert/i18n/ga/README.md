[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Béarla](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Sínis Shimplí](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Stóras taisce deimhniúch dinimiciúil aonchroí do hio.

Iarrann éisteachtóir TLS nó críochphointe QUIC an tsocrú freastalaí ón stóras taisce de réir ainm óstach. Ní dhéanann ainm óstach fuar an luchtú ach uair amháin; déantar an luchtú trí `CertLoader` de [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) a chomhlánú; roinneann iarratais chomhthráthacha don ainm óstach céanna an luchtú sin, agus cumhdaíonn deimhniúch réigiúin gach fo-ainm aonleibhéil le cóp amháin.

Ní choinníonn an stóras taisce bunphrimitíbe idir gach coirm: coinnítear an staid i `Rc`, `RefCell` agus `Cell`. Úsáidtear `Arc` amháin don tsocrú comhroinnte a éilíonn tógálaí rustls.

## Príomhthréithe

- Luchtú SNI de réir riachtanais: déantar an luchtú trí chonradh asiontrach `CertLoader` de `hio_cert_trait`. Ní anailísítear an deimhniúch ach uair amháin; déanann soláthraí graviola an eochair phríobháideach a mheaitseáil leis an gceart duilleoige, agus coinnítear socruithe freastalaí TCP agus QUIC araon i ngach eintreas.
- Cosaint in aghaidh titim chomhuaineach: nuair a tharlaíonn mífheidhm chomhuaineach don ainm óstáin chéanna, ní ndéantar an t-íoschur ach uair amháin. Dúisíonn `Notify` amháin in aghaidh an óstáin gach oireacach; tá teorainn le líon na n-íoscur atá ar siúl, agus nuair a scaoiltear spásanna, dúisítear gach iarratas atá sa chos; tá srian ama leagtha síos ar gach íoscar aonair.
- Stóras taisce diúltach neamhspleách: coinnítear "gan deimhniúch" agus "luchtaithe ach éagtha cheana féin" ar feadh nóiméid; úsáidtear tréimhse sceite níos giorra do mhíbhuntáistí láithreacha an luchtaitheora, agus ní ghlaofar ar `remove` riamh.
- Scaoileadh S3-FIFO mar rogha réamhshocraithe: téann eintreas nua isteach sa scuaine bheag, ardófar eintreas atá á athúsáid go dtí an phríomhscuaine, agus ní dhéanann scanadh glan dochar don phríomhscuaine; is féidir LRU a roghnú freisin, agus cuireann `max_cert_cnt` srian le líon na n-eintreas óstach.
- Tá dhá bhealach ann don éag: nuair a thiteann ar eintreas atá caite thar `not_after`, baintear é, tugtar rabhdú don luchtaitheoir agus déantar athluchtú; má fhanann an deimhniúch éagtha tar éis an athluchtaithe, tugtar rabhdú arís agus scríobhtar sa stóras taisce diúltach. Freagraíonn comhphróiseas scanadh amháin i ngach coirm as eintreas a bheidh éagtha laistigh de lá a bhaint, deimhniúchta éagtha a thuairisciú, agus eintreas neamhghníomhacha agus an stóras taisce diúltach a ghlanadh.
- Cumhdaíonn deimhniúch réigiúin gach fo-ainm aonleibhéil, agus déantar an fearann uachtarach a réiteach ar leith; freagraíonn deimhniúch an réimse réamhshocraithe do gach óstach, lena n-áirítear cliant nach bhfuil SNI seolta acu.
- Roinneann `resolve_tcp` agus `resolve_quic` an tsraith chéanna iontrálacha, ach tugann siad ar ais socrúcháin lena liostaí ALPN féin; sula bhfoilsíonn croíthe eile deisc athnuachta, is féidir `invalidate` a úsáid chun an t-óstán sin, a fhreagra diúltach agus an t-iontráil réamhshocraithe choiteann a dhiúscairt. Seirbheálann an t-iontráil réamhshocraithe do gach óstán, agus mar sin déanfaidh óstáin eile a bhfuil siad ag brath uirthi an t-íoscur a athdhéanamh ag an gcéad réiteach eile.
- Anailísítear tréimhse bailíocht an deimhniúch duilleoige le léitheoir DER Rust glan, agus tacaitear le `UTCTime` agus `GeneralizedTime` de RFC 5280; úsáidtear SHA-256 de graviola mar mhéarloirg don deimhniúch duilleoige.
- Léigh go díreach am uaireadóir an bhalla gránach atá i gcache an t-íocadóra `hio` faoi láthair trí `ExecClock` (mura bhfuil am rite ann, téigh ar ais go n-uaireadóir an chórais), chun glaonna córais miníocha ar bhealaigh láimhdeachais agus scanaidh a sheachaint.
- Nochtaíonn an fho-mhodúl `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) agus `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), chun anailís teastais, socrú freastalaí kTLS, agus seiceáil muiníne cliant `SSL_CERT_FILE`/`SSL_CERT_DIR` a chur ar fáil do leibhéil íochtaracha.

## Socruithe

Straitéis thosaigh `CertStoreCfg::new`:

- Úsáidtear `EvictPolicy::S3Fifo` mar réamhshocruithe.
- Tá srian uimhriúil ar eintreas beachta agus réigiúna, agus ní chuirear saol neamhghníomhach i ngníomh mar réamhshocruithe.
- Tá srian uimhriúil ar luchtuithe ar siúl, agus tá srian ama le gach luchtú.
- Tá saol ag freagraí diúltacha, agus úsáidtear saol níos giorra do theipeanna láithreacha; tá srian uimhriúil ar leith ar gach ceann acu.
- Cad é an t-am roimh éag a bhaintear eintreas ag scanadh, agus an mullacht idir scanadh cúlra.
- Is liostaí folmha iad liostaí ALPN do TCP agus QUIC mar réamhshocruithe; caithfear iad a shocrú go soiléir.

## Úsáid

Freagraíonn an sampla seo do `examples/static_cert.rs`.

```rust
//! Soláthraítear an deimhniúch clampa céanna do TCP agus QUIC trína stóras taisce.
//!
//! Freagraíonn an réimse réamhshocraithe do óstáin ainmnithe agus do chliaint gan SNI araon,
//! Tógann an stóras taisce socruithe freastalaí TCP agus QUIC le liostaí ALPN gach ceann acu ó luchtú amháin.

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
