[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angol](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Egyszerűsített kínai](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

A hio egymagos dinamikus tanúsítványgyorsítótára.

A TLS-hallgató vagy a QUIC-végpont gazdanév alapján kér a gyorsítótárból kiszolgálói konfigurációt. Egy hideg gazdanév csak egyetlen betöltést indít; a betöltést a [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) `CertLoader`-e végzi. Az azonos gazdanévre érkező egyidejű kérések megosztják ezt a betöltést, a vadonatjelölős tanúsítvány pedig egyetlen példánnyal lefedi valamennyi egyutas aldomainjét.

A gyorsítótár nem tartalmaz magok közötti primitíveket: az állapot `Rc`, `RefCell` és `Cell` típusokban található. Kizárólag a rustls konstruktorai által igényelt megosztott konfiguráció használ `Arc`-ot.

## Főbb jellemzők

- Igény szerinti SNI-alapú betöltés: a `hio_cert_trait` aszinkron `CertLoader`-kontrakton keresztül történik. A tanúsítványt csak egyszer értelmezik, a privát kulcsot a graviola-szolgáltató párosítja a levéltanúsítvánnyal; minden bejegyzés egyszerre tárolja a TCP- és a QUIC-kiszolgáló konfigurációját.
- Párhuzamos áttörésvédelem: ugyanazon gazdanévnél a párhuzamos találatlan esetekből csak egyetlen betöltés fut le. Minden gazdagéphez egy `Notify` tartozik, amely az összes várakozót felébreszti; a folyamatban lévő betöltések táblájának felső korlátja van, és egy slot felszabadításakor a sorban álló összes kérést felébresztik; az egyedi betöltésnek időtúllépési határa van.
- Független negatív gyorsítótár: a nem található és a „betöltéskor már lejárt" bejegyzéseket egy percig őrzi; a betöltő azonnali hibái rövidebb visszakozási időt használnak, és a `remove` soha nem hívódik meg.
- Alapértelmezett S3-FIFO-kiváltás: az új bejegyzések a kis sorba kerülnek, az újrahasznosítottak a fő sorba léptek, a puszta vizsgálat nem szennyezi a fő sort; választható az LRU is, a `max_cert_cnt` pedig korlátozza a gazdanév-bejegyzések számát.
- A lejártnak két kezelési útvonala van: ha egy `not_after` időpontot már túllépő bejegyzésre találat történik, azt eltávolítják, a betöltőt értesítik, és újra betöltik; ha az újratöltés után is lejárt a tanúsítvány, ismét értesítik a betöltőt, majd a negatív gyorsítótárba írják. Minden magon fut egy vizsgálati korutin, amely eltávolítja az egy napon belül lejáró bejegyzéseket, értesít a már lejárt tanúsítványokról, valamint takarítja az inaktív bejegyzéseket és a negatív gyorsítótárat.
- A vadonatjelölős tanúsítvány valamennyi egy
- A `resolve_tcp` és a `resolve_quic` ugyanazokat a bejegyzéseket osztja meg, de mindegyik a saját ALPN-listájához tartozó konfigurációt adja vissza; mielőtt a többi mag közzétenné a megújított tanúsítványt, az `invalidate` paranccsal eldobható a gazdagép, annak tagadó válasza és a megosztott alapértelmezett bejegyzés. Mivel az alapértelmezett bejegyzés minden gazdagépet kiszolgál, az arra támaszkodó többi gazdagép is újra betölti azt a következő feloldáskor.
- A levéltanúsítvány érvényességi idejét egy tisztán Ruston implementált DER-olvasó elemzi, amely támogatja az RFC 5280 szerinti `UTCTime` és `GeneralizedTime` formátumot; a levéltanúsítvány ujjlenyomata a graviola SHA-256 algoritmusa alapján készül.
- Az `ExecClock` segítségével közvetlenül lekérhető a `hio` futtató által gyorsítótárazott durva szemcséjű falóra-érték (futásidő hiányában a rendszeróra adta értékére esik vissza), így elkerülhetők a kézfogás és a keresési útvonalakon végzett gyakori rendszerhívások.
- Nyilvánosságra hozza a `bundle` almodult (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`), valamint a `client` almodult (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), hogy a lefelé irányuló komponensek újrahasznosíthassák a tanúsítvány-feldolgozást, a kTLS-szerverkonfigurációt és az `SSL_CERT_FILE`/`SSL_CERT_DIR` szerinti ügyféloldali bizalmi ellenőrzést.

## Konfiguráció

A `CertStoreCfg::new` kezdőstratégiája:

- Alapértelmezetten az `EvictPolicy::S3Fifo` kerül felhasználásra.
- A pontos és a wildcard domain bejegyzések száma korlátozott, az inaktív élettartam alapértelmezetten nem engedélyezett.
- Az in-flight betöltések száma korlátozott, az egyes betöltéseknek pedig időkorlátjuk van.
- A tagadó válaszoknak élettartamuk van; az átmeneti hibák rövidebb élettartamot kapnak, mindkét típus bejegyzésszáma pedig külön-külön korlátozott.
- A bejegyzések kitörlésének időpontja a lejárathoz képest, valamint a háttérben futó beolvasások időköze.
- A TCP és a QUIC ALPN-listája alapértelmezetten üres, kifejezetten be kell állítani.

## Használat

Az alábbi példa a `examples/static_cert.rs` fájlhoz tartozik.

```rust
//! Ugyanazon rögzített tanúsítványt biztosítja a TCP és a QUIC számára gyorsítótár révén.
//!
//! Az alapértelmezett hatókör egyszerre válaszol a névvel azonosított gazdagépekre és az SNI-t nem küldő kliensekre,
//! a gyorsítótár egyetlen betöltéssel készül el a saját ALPN-listájú TCP- és QUIC-kiszolgálói konfigurációkkal.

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
