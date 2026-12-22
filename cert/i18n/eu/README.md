[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Ingelesa](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Txinera sinplea](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio-ren nukleo bakarreko zertifikatu-cache dinamikoaren.

TLS entzuleek edo QUIC muturrek izenez eskatzen diote cache-ri zerbitzariaren konfigurazioa. Izen hotz bakoitzak kargaketa bakarra abiarazten du, kargaketa [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)-eko `CertLoader`-rik betetzen da; izen bereko eskaera paraleloek kargaketa horrekin partekatzen dute, eta malkarraren zertifikatuak kopia bakar batez estaltzen du bere subdominio unibidelikoenak guztiak.

Cache-ak ez du nuklo arteko primitiborik: egoera `Rc`, `RefCell` eta `Cell`-en gordetzen da. rustls-en eraikitzaileak eskatzen duen partekatutako konfigurazioa bakarrik erabiltzen du `Arc`.

## Ezaugarri nagusiak

- Behar adarazko SNI karga: `hio_cert_trait`-eko `CertLoader` asinkronoaren kontratuaren bidez kargatzen da. Zertifikatua behin bakarrik analizatzen da, gak pribatua graviolaren emakideak zertifikatu harkitzaarekin parekatzen du, eta sarrera bakoitzak TCP eta QUIC zerbitzari konfigurazio bikoak gordetzen ditu aldi berean.
- Konkurrentzia-hausteari aurre egiteko babesa: ostalari-izen bereko eskaera konkurrenteek huts egiten badute, kargatze bat bakarrik exekutatzen da. Ostalari bakoitzeko `Notify` batek itxaronean dauden guztiak esnatzen ditu; bidean dauden kargatzeen taulak muga bat du, eta atala libre geratzean ilaran dauden eskaera guztiak esnatzen dira. Kargatze bakoitzak denbora-muga bat du.
- Cache negatibo independentea: zertifikatu eza eta «kargatzean jada iraungita» minutu batez cache-tzen dira; kargatzailearen akats uniarrek atzerapen laburragoa erabiltzen dute, eta inoiz ez dute `remove` deitzen.
- S3-FIFO lehenetsitako ezabatzea: sarrera berriak lau txikian sartzen dira, berriz erabiltzen diren sarrerak lau nagusira bultzatzen dira, eskaneatze hutsak lau nagusia ez du kutsatzen; LRU ere aukera daiteke, eta `max_cert_cnt` ostalari-sarrera kopurua mugatzen du.
- Iraungitzeak bide bikoak ditu: `not_after`-a gainditu duen sarrera topatzean, ezabatzen da, kargatzaileari erreportatzen zaio eta berriz kargatzen da behin; berriz kargatutakoa iraungituta egoteko, berriro erreportatzen da eta cache negatiboan idazten da. Nuklo bakoitzeko eskaneatze korronte batek egun berean iraungituko diren sarrerak ezabatzen ditu, iraungituta dauden zertifikatuak erreportatzen ditu, eta sarrera inaktiboak eta cache negatiboa garbitzen ditu.
- Malkarraren zertifikatuak subdominio unibidelikoenak guztiak estaltzen ditu, goi-mailako dominioak bereizita deskribatzen dira; lehenetsitako eskualdeko zertifikatuek edozein ostalari erantzuten die, SNI bidali ez duen bezeroak ere barne.
- `resolve_tcp` eta `resolve_quic` funtzioek sarrera berbera partekatzen dute, baina bakoitzak bere ALPN zerrenda duen konfigurazioa itzultzen dute; beste nukleo batzuek ziurtagiri berrituak argitaratu aurretik, `invalidate` erabil daiteke ostalari hori, haren erantzun ezeztiarra eta partekatutako sarrera lehenetsia baztertzeko. Sarrera lehenetsiak ostalari guztiei zerbitzatzen die; beraz, haren mende dauden gainerako ostalariek ere berriz kargatuko dute hurrengo ebazpenaldian.
- Zertifikatu harkit baten balio-aldia Rust puruen DER irakurleak deskribatzen du, RFC 5280-ren `UTCTime` eta `GeneralizedTime` onartzen ditu; zertifikatu harkitaren hatz-marka graviolaren SHA-256 erabiltzen du.
- Zuzenean irakurri `hio` exekutzaileak kaxeatutako erloju zabala `ExecClock` bidez (exekuziorik ez badago, sistema-erlojura itzul), eskukada- eta eskaneamendu-bideetan sistema-deialdi maizak saihesteko.
- Argitaratu `bundle` azpimodua (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) eta `client` azpimodua (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), beheragoko erabiltzaileek ziurtagiri-analisia, kTLS zerbitzari-konfigurazioa eta `SSL_CERT_FILE`/`SSL_CERT_DIR` bezeroaren konfiantza-egiaztapena berrerabili ahal izateko.

## Konfigurazioa

`CertStoreCfg::new`-en lehenengo estrategia:

- `EvictPolicy::S3Fifo` erabiltzen da lehenetsita.
- Zehatzeko eta malkarraren sarrerak kopuru-muga dute, lehenetsita ez dute inaktibo bizi-denborarik.
- Kargatzen ari direnak kopuru-muga dute, eta kargaketa bakoitzak denbora-muga bat du.
- Erantzun negatiboek bizi-denbora dute, haietako akats uniarrek bizi-denbora laburragoa erabiltzen dute, eta biak kopuru-muga dute bereizi.
- Eskaneatzeak aurretik zenbat denboran ezabatzen du sarrerak, eta atzeko-planoaren eskaneatze-intervalua.
- TCP eta QUIC-ren ALPN zerrendak hutsik daude lehenetsita, espresuki ezarri behar dira.

## Erabilera

Hurrengo adibidea `examples/static_cert.rs`-i dagokio.

```rust
//! Cache-a bidez, TCP eta QUIC-ri zertifikatu finko bera eskaintzen da.
//!
//! Lehenetsitako eskualdeak ostalari izendatuak eta SNI bidali ez duen bezeroak batera erantzuten ditu,
//! cache-ak kargaketa bakarraren bidez ALPN zerrenda bakoitzeko TCP eta QUIC zerbitzari konfigurazioak eraikitzen ditu.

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
