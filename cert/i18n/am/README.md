[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![ቀላል ቺና](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

የhio የአንድ-ኮር ዳይናሚክ ሰርቲፌካት ካሽ።

የTLS ሊስነር ወይም የQUIC ኤንድፖይንት በሆስት ስም ከካሹ የሰርቨር ኮንፊገሬሽንን ይጠይቃል። ቡዴ ሆስት ስም አንድ ጊዜ ብቻ ማጭበርበርን ያነሳሳል፤ ማጭበርበሩም በ[hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) `CertLoader` አማካኝነት ይጠናቀቃል። በተመሳሳይ ሆስት ስም የሚመጡ ተመሳሳይ ጥያቄዎች ይህንን ማጭበርበር ይጋራሉ፤ የጄኔሪክ ዶሜይን ሰርቲፌካትም አንድ ቅጂ በሁሉም አንድ-ደረጃ ንዑስ ዶሜይኖች ላይ ይተካል።

ካሹ በኮሮች መካከል የሚሰራ ፕሪሚቲቭ አይይዝም፤ ሁኔታው በ`Rc`፣ `RefCell` እና `Cell` ውስጥ ይቀመጣል። የrustls ተገንቢ የሚፈልገውን የሚጋራ ኮንፊገሬሽን ብቻ `Arc` ይጠቀማል።

## ዋና ዋና ባህሪያት

- በፍላጎት SNI ማጭበርበር፦ በ`hio_cert_trait` የአሲንክሮኒስ `CertLoader` ኮንትራክት ይጫናል። ሰርቲፌካቱ አንድ ጊዜ ብቻ ይተነተናል፤ የግል ቁልፉም በgraviola አቅራቢ ከህጻጽ ሰርቲፌካት ጋር ይዛመዳል፣ እያንዳንዱ ኢንትሪም የTCP እና የQUIC የሰርቨር ኮንፊገሬሽኖችን ሁለቱን በአንድ ጊዜ ይይዛል።
- የተመሳሳይ ጊዜ ማፍነጫ መከላከል፦ በተመሳሳይ ሆስት ስም ላይ በተመሳሳይ ጊዜ ያልተገኙ ጥያቄዎች አንድ ጊዜ ብቻ ማጭበርበር ይከናወናል። ለእያንዳንዱ ሆስት አንድ `Notify` ሁሉንም ሲጠብቁ ያሉ ሰዎች ያነቃል፤ በመንገድ ላይ ያሉ ማጭበርበሮች የላይኛው ወሰን አለው፣ ቦታዎች ሲለቀቁ በመስመር ላይ ያሉ ሁሉንም ጥያቄዎች ያነቃል፤ እያንዳንዱ ማጭበርበር የጊዜ ገደብ አለው።
- በተናጠል የአሉታዊ ካሽ፦ ሰርቲፌካት የሌለበትን ሁኔታ እና "በተጫነ ቁጥር የገደበው" ለአንድ ደቂቃ ይቀመጣል፤ የማጭበርበሪያው ቅጽበታዊ ስህተት የበለጠ አጭር የመመለሻ ጊዜ ይጠቀማል፣ እንዲሁም `remove`ን ፈጽሞ አይጠራም።
- የመነሻ S3-FIFO ማስወገጃ፦ አዳዲስ ኢንትሪዎች ወደ ትንሹ ተራ ይገባሉ፤ እንደገና የተጠቀሙ ኢንትሪዎች ወደ ዋናው ተራ ይወጣሉ፣ ንጹሕ ማጥናትም ዋናውን ተራ አያበላሸውም፤ LRUንም መምረጥ ይቻላል፣ `max_cert_cnt` የሆስት ኢንትሪዎችን ብዛት ይገድባል።
- የጊዜ ገደብ ሁለት መንገዶች አሉት፦ `not_after`ን ካለፈ ኢንትሪ ሲደረስ ይሰረዛል፣ ማጭበርበሪያውም ይነገራል እና እንደገና ይጫናል፤ እንደገና ሲጫነው ግና የገደበው ሰርቲፌካት ከሆነ እንደገና ይነገራል እና ወደ አሉታዊ ካሹ ይጻፋል። በእያንዳንዱ ኮር አንድ የማጥናት ጥያቄ በአንድ ቀን ውስጥ ጊዜያቸው ሊያልቅ የሚችሉ ኢንትሪዎችን ለማስወገድ፣ የገደቡ ሰርቲፌካቶችን ለማሳወቅ እና ባለመጠቀም የቀሩ ኢንትሪዎችንና አሉታዊ ካሹን ለማጽዳት ይሰራል።
- የጄኔሪክ ዶሜይን ሰርቲፌካት ሁሉንም አንድ-ደረጃ ንዑስ ዶሜይኖች ይሸፍናል፤ የላይኛው ደረጃ ዶሜይን ግን በተናጠል ይተነተናል። የመነሻ ስፔስ ሰርቲፌካት ለማንኛውም ሆስት፣ SNI ያልላኩ ክላይንቶችንም ጨምሮ፣ ምላሽ ይሰጣል።
- `resolve_tcp` እና `resolve_quic` አንድን መዝገብ ይጋራሉ፣ ግን የየራሳቸውን የALPN ዝርዝር አወቃቀር ይመልሳሉ፤ በሌሎች ኮሮች የተሻሻሉ አረጋጊያዎችን ከመለጠፋቸው በፊት `invalidate`ን በመጠቀም ያንን ሆስት፣ የእሱን አሉታዊ መልስ እና የጋራውን መነሻ ግቤት መሰረዝ ይቻላል። መነሻ ግቤቱ ለሁሉም ሆስቶች ያገለግላል፣ ስለዚህ በእሱ ላይ የሚመረኮዙ ሌሎች ሆስቶችም በሚቀጥለው ጊዜ ሲተረጎሙ እንደገና ይጭበርባሉ።
- የህጻጽ ሰርቲፌካት የጊዜ ገደብ በንጹሕ Rust የተጻፈ DER አንባቢ ይተነተናል፤ የRFC 5280ን `UTCTime` እና `GeneralizedTime` ይደግፋል። የህጻጽ ሰርቲፌካት ፊንገርም የgraviolaን SHA-256 ይጠቀማል።
- በ`ExecClock` በቀጥታ የአሁኑን በ`hio` አፈጻጸም አሃድ የታሰረውን ሰፊ-ደረጃ የወቅት ሰዓት ያንብባል (የሥራ ጊዜ ከሌለ ወደ ሥርዓት ሰዓት ይመለሳል)፣ በማገጣጠምና በመመርመር መንገዶች ላይ ብዙ የሥርዓት ጥሪዎችን ያስወግዳል።
- የታችኛው ክፍል ሞዱሎችን `bundle` (`prepare`፣ `chain_der`፣ `key_der`፣ `server_config_builder`፣ `build_server_config`፣ `build_ktls_server_cfg`፣ `build_cfg`) እና `client` (`ClientVerifyMode`፣ `client_config_builder`፣ `load_system_root_store`፣ `load_pem_root_store`፣ `NoVerify`፣ `VerifyChain`፣ `client_config`፣ `tls_connector`) ለሌሎች ሥርዓቶች ሲጠቀሙባቸው ይገልጻል፤ እነሱም የምስክር ወረቀት ትንታኔ፣ የkTLS ሰርቨር አወቃቀር እና የ`SSL_CERT_FILE`/`SSL_CERT_DIR` ደንበኛ የእምነት ማረጋገጫን ያካትታሉ።

## ኮንፊገሬሽን

`CertStoreCfg::new` የመነሻ ፖሊሲዎች፦

- በመነሻ `EvictPolicy::S3Fifo`ን ይጠቀማል።
- ትክክለኛና ሰፊ የዶሜይን ምዕራፎች የቁጥር ወሰን አላቸው፤ በነባሪ የባዶ ጊዜ ሕይወት አይቀላቀልም።
- በመንገድ ላይ ያሉ የጭነት ጥያቄዎች የቁጥር ወሰን አላቸው፤ እያንዳንዱ ጭነትም የጊዜ ገደብ አለው።
- አሉታዊ መልሶች የሕይወት ጊዜ አላቸው፤ ወዲያውኑ የሚከሰት ስኬት አልባነት የበለጠ አጭር ሕይወት ይጠቀማል፤ ሁለቱም የየራሳቸው የቁጥር ወሰን አላቸው።
- ስካን ከሚያልቅ ቀደም ሲል ምዕራፎችን ለማስወገድ የሚወስደው ጊዜ፣ እንዲሁም የጀርባ ስካን ርቀት።
- የTCP እና QUIC ALPN ዝርዝሮች በነባሪ ባዶ ናቸው፤ በግልጽ መቀመጥ አለባቸው።

## አጠቃቀም

የሚከተለው ምሳሌ `examples/static_cert.rs`ን ይወክላል።

```rust
//! በካሽ አማካይነት ለTCP እና QUIC ተመሳሳይ የጽድቅ ምስክር ወረቀት ያቀርባል።
//!
//! በነባሪ የሥራ ወሰን ስሞችን ሆነ SNI ያልላኩ ደንበኞችን በአንድ ጊዜ ይመልሳል፣
//! ካሹ በአንድ ጭነት የየራሳቸውን ALPN ዝርዝሮች ለሚጠቀሙ የTCP እና QUIC ሰርቨር ኮንፊገሬሽኖችን ይገነባል።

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
