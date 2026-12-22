[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Kiingereza](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Kichina Rahisi](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Kakakio cha cheti cha dinamikiki cha kiini kimoja cha hio.

Kipokezi cha TLS au ncha ya QUIC huiomba sanaa ya matumizi ya seva kutoka kwenye kakakio kwa jina la host. Jina la host ambalo halijapakiwa hapo awali huanzisha upakuaji mara moja tu; upakuaji huo hufanywa kupitia `CertLoader` ya [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md). Maombi yanayoingia kwa wakati mmoja kwa jina lilojengwa hushiriki upakuaji huo, huku cheti cha jina la jumla kikitumia kilemba moja kufunika vichaguo vyote vya kiwango kimoja.

Kakakio halishiki vitu vya msingi vya kati ya viini: hali zimefungwa kwenye `Rc`, `RefCell` na `Cell`. Ni sanaa ya pamoja inayohitajika na kijenzi cha rustls tu inayotumia `Arc`.

## Sifa kuu

- Upakuaji wa SNI kwa mahitaji: hupakuliwa kupitia mkataba wa asinkroni wa `CertLoader` wa `hio_cert_trait`. Cheti huchanganuliwa mara moja tu; ufunguo binafsi hulinganishwa na cheti cha mche kupitia mtoaji wa graviola, kila kilele hushikilia sanaa mbili za matumizi ya seva—ya TCP na ya QUIC.
- Ulinzi dhidi ya kupenya kwa pamoja: kwa jina moja la hosti, makosa ya kukosa yanayoingia kwa pamoja yatafanya upakuaji mara moja tu. Kila hosti ina `Notify` moja inayowashtua wote wanaosubiri; jedwali la upakuaji uliokwenda kwenye njia lina kikomo, na nakati ya kutoa nafasi, maombi yote yaliyokuwa safini huamshwa; upakuaji mmoja una muda wa kutarajiwa.
- Kesheni hasiri bora: "hakuna cheti" na "imepakuliwa na imeisha muda" huhifadhiwa dakika moja; makosa ya muda mfupi ya mchapisha hutumia kurejea kwa muda mfupi zaidi, na hautumi `remove` kamili.
- Utundishaji wa msingi S3-FIFO: virekodi vipya huingia kwenye wingu mdogo, virekodi vilivyorejea kutumiwa hupandishwa kwenye wingu mkuu, ukaguzi wa msingi hauchafyi wingu mkuu; LRU pia inawezekana, `max_cert_cnt` inaweka kikomo cha idadi ya virekodi vya mwenyeji.
- Kuisha muda kuna njia mbili: unapotikwa kirekodi kilichopita `not_after`, kinafutwa, kuripoti kwa mchapisha na kupa usawa tena mara moja; ikiwa upa usawa tena bado ni cheti iliyokwisha muda, kuripoti tena na kuandika kwenye kesheni hasiri. Koritini moja ya ukaguzi kwa kila kiini inashughulikia kufuta virekodi vitakayokwisha muda siku moja, kuripoti cheti zilizokwisha muda, na kusafisha virekodi visivoruhusi na kesheni hasiri.
- Cheti ya jeni inasonga visa vyote vya ndani ya nguzo moja, mandhari ya kiwango cha juu huchambuliwa peke yake; cheti ya mzunguko wa msingi inajibu mwenyeji yeyote, ikiwemo wateja wasiwasilisha SNI.
- `resolve_tcp` na `resolve_quic` zinaushiriki orodha ileile ya vigezo, lakini kila moja hurudisha usanidi wake wenye orodha ya ALPN; kabla ya kiini kingine kuchapisha vyeti vilivyotajirishwa, `invalidate` inaweza kutumika kufuta hosti hiyo, majibu yake ya kukataa, na vigezo vya kawaida vinavyoshirikiwa. Vigezo vya kawaida hutumikia hosti zote, hivyo hosti nyingine zinazotegemea zikao pia zitapakuaji upya wakati wa utafutaji ujao.
- Muda wa cheti ya mizizi huchambuliwa na msomaji wa DER wa Rust safi, unaosonga `UTCTime` na `GeneralizedTime` za RFC 5280; alama ya kiungo ya cheti ya mizizi hutumia SHA-256 ya graviola.
- Kwa kutumia `ExecClock` soma moja kwa moja saa halisi ya kiwango cha jumla iliyo hifadhiwa kwenye kashé ya mteule wa `hio` (ikiwa hakuna muda wa uendeshaji, rudia saa ya mfumo), ili kuepuka kuita mfumo mara nyingi kwenye njia za kushakamika na kuchunguza.
- Fungua moduli ndogo `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) na `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), ili kuruhusu matumizi tena tofauti ya uchanganuzi wa vyeti, usanifu wa kioti wa kTLS, na uthibitishaji wa imani ya mteja wa `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Mipangilio

Mbinu ya kwanza ya `CertStoreCfg::new`:

- Kwa msingi hutumia `EvictPolicy::S3Fifo`.
- Virekodi vya jina kamili na vya jeni vina kikomo cha idadi, muda wa kuruhusu hauweziwa kwa msingi.
- Chapisho zinaendelea zina kikomo cha idadi, chapisho moja kuna muda wa kuisha.
- Majibu ya ukufuzi yana muda wa kuishi, makosa ya muda mfupi hutumia muda mfupi zaidi, vyote viwili vina vikomo vya idadi.
- Ukaguzi hufuta virekodi muda gani kabla ya kuisha, na mzunguko wa ukaguzi wa mandhari.
- Orodha za ALPN za TCP na QUIC kwa msingi ni tupu, lazima ziwekezwe wazi.

## Matumizi

Mfano zifuatao unalingana na `examples/static_cert.rs`.

```rust
//! Inatoa cheti ya mizigo moja kwa TCP na QUIC kupitia kesheni.
//!
//! Mzunguko wa msingi unajibu wengineji wenye jina na wateja wasiwasilisha SNI,
//! Kesheni huunda mipangilio ya wasimulizi wa TCP na QUIC yenye orodha za ALPN zake mwenyewe kwa upakaji mmoja.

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
