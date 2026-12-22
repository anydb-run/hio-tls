[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![અંગ્રેજી](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![સરળ ચીની](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hioનું સિંગલ-કોર ડાયનેમિક સર્ટિફિકેટ કૅશ.

TLS લિસનર અથવા QUIC એન્ડપોઇન્ટ હોસ્ટનામ પ્રમાણે કૅશમાંથી સર્વર કન્ફિગરેશન માંગે છે. કોલ્ડ હોસ્ટનામ ફક્ત એકવાર લોડિંગ ત્રિગર કરે છે, અને લોડિંગ [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) ના `CertLoader` દ્વારા પૂર્ણ થાય છે; એક જ હોસ્ટનામની સમાંતર રિક્વેસ્ટ્સ આ લોડ શેર કરે છે, અને વાઇલ્ડકાર્ડ ડોમેન સર્ટિફિકેટ એક જ નકલથી તેની બધી એક-સ્તરની સબ-ડોમેનને કવર કરે છે.

કૅશ કોઈ ક્રોસ-કોર પ્રિમિટિવ ધરાવતું નથી: સ્ટેટ `Rc`, `RefCell` અને `Cell` માં રાખવામાં આવે છે. ફક્ત rustls કન્સ્ટ્રક્ટર જે શેર કરેલી કન્ફિગરેશન માંગે છે તે માટે `Arc` વપરાય છે.

## મુખ્ય લક્ષણો

- જરૂરત મુજબનું SNI લોડિંગ: `hio_cert_trait` ના એસિંક્રનસ `CertLoader` કોન્ટ્રાક્ટ દ્વારા લોડ થાય છે. સર્ટિફિકેટ ફક્ત એકવાર પાર્સ થાય છે, પ્રાઇવેટ કી graviola પ્રોવાઇડર દ્વારા લીફ સર્ટિફિકેટ સાથે મેચ થાય છે, અને દરેક એન્ટ્રીમાં TCP અને QUIC બંને માટેની સર્વર કન્ફિગરેશન સત્તે રાખવામાં આવે છે.
- સમકાલીન ક્રેશ-થ્રૂ સુરક્ષા: એક જ હોસ્ટનામના સમકાલીન મિસ હિટ્સમાંથી ફક્ત એક જ લોડ અમલમાં મૂકવામાં આવે છે. દરેક હોસ્ટ માટે એક `Notify` બધા રાહ જોઈ રહેલાઓને જગાવે છે; ચાલુ લોડ ટેબલની મર્યાદા હોય છે, અને સ્લોટ મુક્ત થાય ત્યારે કતારમાં રહેલા તમામ રિક્વેસ્ટ જગાવવામાં આવે છે. દરેક લોડ માટે ટાઇમઆઉટ પણ હોય છે.
- અલગ નેગેટિવ કૅશ: સર્ટિફિકેટ ન મળવું અને "લોડ થતાં જ અવકાલે" એન્ટ્રી એક મિનિટ માટે કૅશ કરવામાં આવે છે; લોડરની તાત્કાલિક ભૂલો માટે ટૂંકા બેકઓફ વપરાય છે, અને `remove` ક્યારેય કૉલ થતું નથી.
- ડિફૉલ્ટ S3-FIFO ઇવિક્શન: નવી એન્ટ્રી નાની ક્યૂમાં જાય છે, પુનઃ વપરાયેલી એન્ટ્રી મુખ્ય ક્યૂમાં પ્રમોટ થાય છે, અને શુદ્ધ સ્કેનિંગથી મુખ્ય ક્યૂ દૂષિત થતી નથી; LRU પણ પસંદ કરી શકાય છે, `max_cert_cnt` હોસ્ટ એન્ટ્રીઓની સંખ્યા મર્યાદિત કરે છે.
- અવકાલે થવાના બે માર્ગ છે: `not_after` પસાર થયેલી એન્ટ્રી મળતાં તેને દૂર કરી, લોડરને જાણ કરી અને એકવાર ફરી લોડ કરવામાં આવે છે; ફરી લોડ થયેલું સર્ટિફિકેટ પણ અવકાલે હોય તો ફરી જાણ કરી નેગેટિવ કૅશમાં લખવામાં આવે છે. દરેક કોરમાં એક સ્કેનિંગ કોરિયુટીન દિવસની અંદર અવકાલે થવાવાળી એન્ટ્રીઓ દૂર કરે છે, પહેલેથી અવકાલે થયેલા સર્ટિફિકેટની જાણ કરે છે, અને ખાલી એન્ટ્રીઓ અને નેગેટિવ કૅશ સાફ કરે છે.
- વાઇલ્ડકાર્ડ ડોમેન સર્ટિફિકેટ બધી એક-સ્તરની સબ-ડોમેનને કવર કરે છે, ટોપ-લેવલ ડોમેન અલગથી રિઝોલ્વ થાય છે; ડિફૉલ્ટ સ્કોપ સર્ટિફિકેટ કોઈપણ હોસ્ટને જવાબ આપે છે, જેમાં SNI મોકલ્યા વગરના ક્લાયન્ટ પણ સામેલ છે.
- `resolve_tcp` અને `resolve_quic` એક જ એન્ટ્રી શેર કરે છે, પરંતુ પોતાની પોતાની ALPN યાદીની કૉન્ફિગરેશન પાછી આપે છે; અન્ય કોર્સ દ્વારા નવીનીકરણ કરાયેલ સર્ટિફિકેટ જારી કરાયા પહેલાં, `invalidate` વડે આ હોસ્ટ, તેના નકારાત્મક જવાબો અને શેર કરાયેલી ડિફૉલ્ટ એન્ટ્રી દૂર કરી શકાય છે. ડિફૉલ્ટ એન્ટ્રી તમામ હોસ્ટને સેવા આપે છે, તેથી તેના પર નિર્ભર અન્ય હોસ્ટ પણ આગામી રિઝોલ્યુશન વખતે ફરીથી લોડ કરશે.
- લીફ સર્ટિફિકેટની અવધિ શુદ્ધ Rust DER રીડર દ્વારા પાર્સ થાય છે, જે RFC 5280 ના `UTCTime` અને `GeneralizedTime` ને સપોર્ટ કરે છે; લીફ સર્ટિફિકેટનો ફિંગરપ્રિન્ટ graviola ના SHA-256 નો ઉપયોગ કરે છે.
- `ExecClock` દ્વારા વર્તમાન `hio` એક્ઝિક્યુટરના કેશમાં સંગ્રહિત કોસ-ગ્રેન્યુલિટી વોલ-ક્લોક સીધું વાંચો (રનટાઇમ ન હોય તો સિસ્ટમ ક્લોક પર ફિલબેક કરો), જેથી હેન્ડશેક અને સ્કેન પાથ પર વારંવાર સિસ્ટમ કૉલ થાય તે ટાળાય.
- સબમોડ્યુલ `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) અને `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) જાહેર કરવામાં આવે છે, જેથી ડાઉનસ્ટ્રીમ કોડ સર્ટિફિકેટ પાર્સિંગ, kTLS સર્વર કોન્ફિગરેશન અને `SSL_CERT_FILE`/`SSL_CERT_DIR` ક્લાયન્ટ ટ્રસ્ટ વેરિફિકેશનનું પુનઃઉપયોગ કરી શકે.

## કન્ફિગરેશન

`CertStoreCfg::new` ની પ્રારંભિક નીતિ:

- ડિફૉલ્ટ રીતે `EvictPolicy::S3Fifo` વપરાય છે.
- સચોટ અને વાઇલ્ડકાર્ડ ડોમેન એન્ટ્રીઓની સંખ્યા મર્યાદિત છે; ડિફૉલ્ટ રીતે ઇડલ લાઇફટાઇમ સક્રિય નથી.
- ઓન-ફ્લાઇટ લોડિંગની સંખ્યા મર્યાદિત છે અને દરેક લોડિંગમાં ટાઇમઆઉટ છે.
- નેગેટિવ જવાબોની અવધિ છે; તાત્કાલિક નિષ્ફળતા માટે ટૂંકી અવધિ વપરાય છે, અને બંનેની પોતાની સંખ્યા મર્યાદા છે.
- સ્કેનિંગ અવકાલે થવાના કેટલા સમય પહેલાં એન્ટ્રીઓ દૂર કરે છે અને બેકગ્રાઉન્ડ સ્કેનિંગનો અંતર.
- TCP અને QUIC ની ALPN યાદીઓ ડિફૉલ્ટ રીતે ખાલી હોય છે અને તેમને સ્પષ્ટપણે સેટ કરવી પડે છે.

## ઉપયોગ

નીચેનું ઉદાહરણ `examples/static_cert.rs` ને અનુરૂપ છે.

```rust
//! કૅશ દ્વારા TCP અને QUIC માટે એક જ ફિક્ચર સર્ટિફિકેટ પૂરું પાડો.
//!
//! ડિફૉલ્ટ સ્કોપ નામવાળા હોસ્ટ અને SNI મોકલ્યા વગરના ક્લાયન્ટ બંનેને જવાબ આપે છે,
//! કૅશ એક જ લોડિંગથી પોતાની પોતાની ALPN યાદીવાળી TCP અને QUIC સર્વર કન્ફિગરેશન બનાવે છે.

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
