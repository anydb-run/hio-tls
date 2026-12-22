[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ඉංග්‍රීසි](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![සරල චීන](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio හි ඒක-කෝර් ගතික සහතික කැෂ් එක.

TLS ශ්‍රවකයෙක් හෝ QUIC අන්තයක්, ව්‍යාපාරික නාමය අනුව කැෂ් එකෙන් සේවාදායක වින්‍යාසය ඉල්ලාගනී. නව ව්‍යාපාරික නාමයක් එක් වරක් පමණක් බාගත කිරීමක් ආරම්භ කරයි; එය [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) හි `CertLoader` මඟින් සම්පූර්ණ කරයි. එකම ව්‍යාපාරික නාමයකට එල්ල වන සමකාලීන ඉල්ලීම් මෙම බාගත කිරීම බෙදාගනී; වයිල්ඩ්කාඩ් සහතිකය එක් පිටපතක් ලෙස එහි සියලුම එක-පරස්තර උප-ව්‍යාපාරික නාම ආවරණය කරයි.

කැෂ් එක කෝර් අතර මූලික ඒකක රඳාගනී නැත: තත්ත්වය `Rc`, `RefCell` සහ `Cell` තුළ තබා ඇත. rustls නිර්මාපකයාට අවශ්‍ය බෙදාගත හැකි වින්‍යාසයට පමණක් `Arc` භාවිතා වේ.

## ප්‍රධාන ලක්ෂණ

- අවශ්‍යතාව අනුව SNI බාගත කිරීම: `hio_cert_trait` හි අසමකාලීන `CertLoader` ගිවිසුම මඟින් බාගත කරයි. සහතිකය එක් වරක් පමණක් විශ්ලේෂණය කරන අතර, පෞද්ගලික යතුර graviola සැපයුම්කරු විසින් අගස් සහතිකය සමඟ ගැලපේ. සෑම ප්‍රවේශයකම TCP සහ QUIC සඳහා සේවාදායක වින්‍යාස දෙකම එකවර සංරක්ෂණය වේ.
- සමකාලීන භේදන ආරක්ෂාව: එකම හෝස්ට් නාමය සඳහා සමකාලීන මිස් එකක් සඳහා ප්‍රවේශනය එක් වරක් පමණි. හෝස්ට් එකකට `Notify` එකක් මඟින් බලා සිටින සියල්ලන් අවදි කරයි; ප්‍රවේශනය පිළිවෙලට උපරිම සීමාවක් ඇති අතර, ස්ලොට් නිදහස් කළ විට පෝලිමේ ඉල්ලීම් සියල්ල අවදි කරයි. එක් ප්‍රවේශනයකට කාලසීමාවක් ද ඇත.
- ස්වාධීන ඍණ කැෂ් එක: සහතිකයක් නොමැති අවස්ථා සහ "බාගත කළ විගස කල් ඉකුත් වූ" අවස්ථා මිනිත්තුවක් පුරා කැෂ් කරයි. බාගතකරුගේ තත්කාලීන දෝෂ සඳහා වඩා කෙටි ප්‍රමාද කාලයක් භාවිතා කරන අතර, `remove` කිසිදා කැඳවනු නොලැබේ.
- පෙරනිමි S3-FIFO ඉවත් කිරීම: නව ප්‍රවේශ කුඩා පෝලිමට ඇතුළත් වන අතර, නැවත භාවිතා කළ ප්‍රවේශ ප්‍රධාන පෝලිමට ඉහළ නංවනු ලැබේ. පිරිසිදු ස්කෑන් කිරීම් ප්‍රධාන පෝලිමට බලපෑමක් නොකරයි. LRU ද තෝරාගත හැකි අතර, `max_cert_cnt` මඟින් ව්‍යාපාරික නාම ප්‍රවේශ සංඛ්‍යාව සීමා කරයි.
- කල් ඉකුත් වීමට මාර්ග දෙකක් ඇත: `not_after` ඉක්මවා ඇ
- සම්භාර්තිත ඩොමේන් සහතිකය සියලුම එක්-තලය උප-ඩොමේන් ආවරණය කරන අතර, ඉහළම-තලය ඩොමේන් වෙන්ව විසඳවේ; අඩෝල්ට් පරාස සහතිකය SNI යොවින ඉතින් පාරිභෝගිකයන් ඇතුළුව ඕනෑම මායිමට පිළිතුරු දෙයි.
- `resolve_tcp` සහ `resolve_quic` එකම ඇතුළත් කිරීම් කට්ටලය බෙදාගන්නා නමුත්, ඒවායේ ස්වයං ALPN ලැයිස්තු වින්‍යාස ආපසු ලබා දෙයි; වෙනත් කෝර්වලින් නැවත නිකුත් කළ සහතික ප්‍රකාශයට පත් කිරීමට පෙර `invalidate` භාවිතයෙන් එම හෝස්ටය, එහි ඍණ ප්‍රතිචාර සහ බෙදාගත් පෙරනිමි ඇතුළත් කිරීම අවලංගු කළ හැකිය. පෙරනිමි ඇතුළත් කිරීම සියලු හෝස්ට් සඳහා සේවය සපයන බැවින්, එය මත රඳා පවතින අනෙකුත් හෝස්ට් ද ප්‍රතිවිශ්ලේෂණයේදී නැවත ප්‍රවේශනය කරයි.
- අතු සහතිකයේ වලංගු කාලය පිරිසුදු Rust DER කියවිකකක් විසින් විශ්ලේෂණය කරන අතර, එය RFC 5280 හි `UTCTime` සහ `GeneralizedTime` ද සහාය දක්වයි; අතු සහතිකයේ ෆිංගර්ප්‍රින්ට් සඳහා graviola හි SHA-256 භාවිතා වේ.
- `ExecClock` හරහා වත්මන් `hio` ඉග්නීක්යුටරයේ කැෂ් කර ඇති ස්ථූල-ආකාරයේ වෝල්-ක්ලොක් කාලය කෙළින්ම කියවනු ලැබේ (රන්ටයිම් නොමැති විට පද්ධති ඔරලෝසුවට පසුබසේ); එමඟින් හැන්ඩ්ෂේක් සහ ස්කෑන් මාර්ගවලදී නිරන්තර පද්ධති කැල් වළක්වයි.
- ප්‍රසිද්ධ උප-මොඩියුල `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) සහ `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) පහළ-පෙළ භාවිතයට සහතික විශ්ලේෂණය, kTLS සේවාදායක වින්‍යාසය සහ `SSL_CERT_FILE`/`SSL_CERT_DIR` පාරිභෝගික විශ්වාසනීයතා පරීක්ෂාව යළි-භාවිත කිරීමට අරුප්‍රකාශ කර ඇත.

## වින්‍යාසය

`CertStoreCfg::new` හි ආරම්භක ප්‍රතිපත්තිය:

- අඩෝල්ට්වಾಗಿ `EvictPolicy::S3Fifo` භාවිතා කෙරේ.
- නිශ්චිත සහ සම්භාර්තිත ඩොමේන් ඇතුල් කිරීම් සඳහා සංඛ්‍යා ඉහළම සීමාවක් ඇති අතර, අඩෝල්ට්වಾಗಿ නිෂ්ක්‍රීය ජීවිත කාලය සක්‍රිය නොකෙරේ.
- ප්‍රගතියේ ඇති බාගැනීම් සඳහා සංඛ්‍යා ඉහළම සීමාවක් ඇති අතර, එක් බාගැනීමකට කාල මර්දනයක් ඇත.
- නිෂේධාත්මක පිළිතුරු සඳහා ජීවිත කාලයක් ඇති අතර, තාවකාලික අසාර්ථකතා සඳහා කෙටි ජීවිත කාලයක් භාවිතා වන අතර, දෙපැතම තම ඔබ්බ සංඛ්‍යා ඉහළම සීමා ඇත.
- යුක්තියේ ඛණ්ඩනයට පෙර කොපමණ කාලයකින් ඇතුල් කිරීම් ඉවත් කළ යුතුද යන්න, සහ පසුබිම් යුක්තියේ අව්‍රුත්තේ.
- TCP සහ QUIC සඳහා ALPN ලැයිස්තු අඩෝල්ට්වා හිස් වන අතර, ඒවා පැහැදිලිව සකස් කළ යුතුය.

## භාවිතය

පහත නිදර්ශනය `examples/static_cert.rs` ට අනුරූප වේ.

```rust
//! කැෂය මගින් TCP සහ QUIC සඳහා එකම fixture සහතිකය සපයයි.
//!
//! අඩෝල්ට් පරාසය නම් කරන ලද පුරුෂයන්ට සහ SNI නොයවන පාරිභෝගිකයන්ට ද එකවර පිළිතුරු දෙයි,
//! කැෂය එක් බාගැනීමකින් තම තම ALPN ලැයිස්තු සහිත TCP සහ QUIC සේවාදායක වින්‍යාස ගොඩනඟයි.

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
