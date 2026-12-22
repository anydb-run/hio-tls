[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelska](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Förenklad kinesiska](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hios enkärniga dynamiska certifikatcache.

En TLS-lyssnare eller QUIC-slutpunkt hämtar serverkonfigurationer från cachen baserat på värdnamn. Ett nytt värdnamn utlöser endast en enda laddning, som slutförs via `CertLoader` i [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); samtidiga anrop för samma värdnamn delar denna laddning, och ett wildcard-certifikat täcker alla dess enstaka subdomäner med en enda kopia.

Cachen innehåller inga kärnövergripande primitiver: tillståndet lagras i `Rc`, `RefCell` och `Cell`. Endast den delade konfiguration som rustls-konstruktorn kräver använder `Arc`.

## Huvuddrag

- Laddning av SNI vid behov: laddas via den asynkrona `CertLoader`-kontrakten i `hio_cert_trait`. Certifikatet parsas endast en gång, den privata nyckeln matchas mot bladcertifikatet via graviola-leverantören, och varje post behåller både TCP- och QUIC-serverkonfigurationer.
- Skydd mot samtidiga genombrott: Samtidiga missar för samma värdnamn utför endast en laddning. Varje värd har en `Notify` som väcker alla väntande processer. Tabellen för pågående laddningar har en övre gräns; när en plats frigörs väcks alla köade förfrågningar. En enskild laddning har en tidsgräns.
- Oberoende negativ cache: saknade certifikat och certifikat som "redan är föråldrade vid laddning" cachas i en minut; omedelbara fel från laddaren använder kortare backoff och anropar aldrig `remove`.
- Standard S3-FIFO-ersättning: nya poster hamnar i en liten kö, återanvända poster flyttas till huvudkön, och rena skanningar påverkar inte huvudkön; LRU kan också väljas, och `max_cert_cnt` begränsar antalet värdposter.
- Det finns två vägar för utgång: när en post vars `not_after` har passerats träffas tas den bort, laddaren meddelas och en ny laddning utförs; om den nya laddningen fortfarande ger ett föråldrat certifikat meddelas laddaren igen och posten skrivs till den negativa cachen. En skanningskorutin per kärna tar bort poster som kommer att löpa ut inom en dag, meddelar om redan föråldrade certifikat samt rensar inaktiva poster och den negativa cachen.
- Wildcard-certifikat täcker alla enstaka subdomäner, medan toppdomäner parsas separat; certifikat med standardområde svarar på alla värdnamn, inklusive klienter som inte skickat SNI.
- `resolve_tcp` och `resolve_quic` delar samma uppsättning poster men returnerar var sin konfiguration med respektive ALPN-lista. Innan andra kärnor publicerar förnyade certifikat kan `invalidate` användas för att kassera värdens poster, dess negativa svar och den delade standardposten. Eftersom standardposten tjänar alla värdar kommer även andra värdar som är beroende av den att ladda om vid nästa uppslagning.
- Bladcertifikatets giltighetstid parsas av en ren Rust-DER-läsare som stöder `UTCTime` och `GeneralizedTime` enligt RFC 5280; bladcertifikatets fingeravtryck beräknas med graviolas SHA-256.
- Läs direkt, via `ExecClock`, den grovgranulära väggklockan som är cachelagd i den aktuella `hio`-exekveraren（faller tillbaka på systemuret vid frånvaro av körtidsmiljö）för att undvika frekventa systemanrop på handskaknings- och skanningssvägar.
- Offentliga delmoduler `bundle`（`prepare`、`chain_der`、`key_der`、`server_config_builder`、`build_server_config`、`build_ktls_server_cfg`、`build_cfg`）och `client`（`ClientVerifyMode`、`client_config_builder`、`load_system_root_store`、`load_pem_root_store`、`NoVerify`、`VerifyChain`、`client_config`、`tls_connector`），för nedströms återanvändning av certifikatparsning, kTLS-serverkonfiguration samt klientbaserad förtroendeverifiering via `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfiguration

Initial policy för `CertStoreCfg::new`:

- Som standard används `EvictPolicy::S3Fifo`.
- Antalet exakta och wildcard-poster är begränsat, och inaktivitetstid är som standard inaktiverad.
- Antalet pågående laddningar är begränsat och varje laddning har en tidsgräns.
- Negativa svar har en livslängd; omedelbara fel använder en kortare livslängd, och båda har egna antalgränser.
- Hur långt före utgång en post tas bort vid skanning, samt intervallet för bakgrundsskanningar.
- ALPN-listorna för TCP och QUIC är som standard tomma och måste ställas in explicit.

## Användning

Följande exempel motsvarar `examples/static_cert.rs`.

```rust
//! Tillhandahåll samma fästcertifikat för TCP och QUIC via cachen.
//!
//! Med standardområde svarar den både på namngivna värdar och klienter som inte skickat SNI,
//! cachen skapar med en enda laddning TCP- och QUIC-serverkonfigurationer med sina respektive ALPN-listor.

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
