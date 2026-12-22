[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Vereenvoudigd Chinees](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

De single-core dynamische certificaatcache van hio.

Een TLS-lyssener of QUIC-endpoint vraagt de serverconfiguratie per hostnaam op bij de cache. Een koude hostnaam triggert slechts één laadpoging, die wordt afgerond via de `CertLoader` van [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); gelijktijdige verzoeken voor dezelfde hostnaam delen deze laadpoging, en een wildcardcertificaat dekt met één kopie al zijn subdomeinen op het eerste niveau.

De cache bevat geen cross-core-primitieven: de status wordt opgeslagen in `Rc`, `RefCell` en `Cell`. Alleen de gedeelde configuratie die de rustls-constructor vereist, gebruikt `Arc`.

## Kernkenmerken

- SNI-laden op aanvraag: via het asynchrone `CertLoader`-contract van `hio_cert_trait` wordt geladen. Het certificaat wordt slechts één keer geparseerd; de privésleutel wordt door de graviola-provider aan het eindcertificaat gekoppeld, en elk item behoudt zowel een TCP- als een QUIC-serverconfiguratie.
- Bescherming tegen gelijktijdige doorbraken: bij gelijktijdige cache-misses voor dezelfde hostnaam wordt de lading slechts eenmaal uitgevoerd. Per host dient één `Notify` om alle wachtende processen te wekken. De tabel voor lopende ladingen is beperkt; bij het vrijgeven van slots worden alle wachtrijverzoeken gewekt, en elke lading heeft een timeout.
- Onafhankelijke negatieve cache: ontbrekende certificaten en certificaten die bij het laden al verlopen zijn, worden een minuut in de cache gehouden; momentane fouten van de loader gebruiken een kortere back-off en er wordt nooit `remove` aangeroepen.
- Standaard S3-FIFO-evictie: nieuwe items komen in de kleine wachtrij, hergebruikte items worden gepromoveerd naar de hoofdwachtrij en zuivere scans vervuilen de hoofdwachtrij niet; LRU is ook een optie, waarbij `max_cert_cnt` het aantal hostitems beperkt.
- Er zijn twee paden voor verlopende certificaten: wanneer een item met een verstreken `not_after` wordt geraakt, wordt het verwijderd, de loader op de hoogte gesteld en het één keer herladen; als het herladen certificaat nog steeds verlopen is, wordt de loader opnieuw geïnformeerd en wordt het in de negatieve cache geschreven. Per core is er een scantask die items verwijdert die binnen een dag verlopen, reeds verlopen certificaten rapporteert en inactieve items en de negatieve cache opruimt.
- Een wildcardcertificaat dekt alle subdomeinen op het eerste niveau; top-level domeinen worden afzonderlijk geparseerd. Certificaten met een standaardbereik reageren op elke hostnaam, inclusief clients die geen SNI hebben verzonden.
- `resolve_tcp` en `resolve_quic` delen dezelfde vermeldingen, maar geven elk hun eigen ALPN-lijstconfiguratie terug. Voordat andere cores verlengde certificaten publiceren, kan `invalidate` worden gebruikt om die host, het negatieve antwoord en de gedeelde standaardvermelding te verwerpen. De standaardvermelding bedient alle hosts, waardoor andere hosts die ervan afhankelijk zijn, deze bij de volgende resolutie opnieuw laden.
- De geldigheidsduur van het bladcertificaat wordt ontdekt door een puur-Rust DER-lezer die `UTCTime` en `GeneralizedTime` uit RFC 5280 ondersteunt; de vingerafdruk van het bladcertificaat gebruikt SHA-256 van graviola.
- Via `ExecClock` wordt de door de huidige `hio`-executor gecachete grofkornige wallclock rechtstreeks gelezen (met terugval op de systeemklok bij afwezigheid van een runtime), om frequente systeemopropen op de handshake- en scanpaden te vermijden.
- De openbare submodules `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) en `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) worden ter beschikking gesteld voor hergebruik door downstream van certificaat-parsing, kTLS-serverconfiguratie en client-trustverificatie via `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Configuratie

Het initiële beleid van `CertStoreCfg::new`:

- Standaard wordt `EvictPolicy::S3Fifo` gebruikt.
- Voor exacte en wildcard-domeinvermeldingen geldt een aantallimiet; de levensduur voor inactieve vermeldingen is standaard uitgeschakeld.
- Het aantal lopende laadacties is beperkt; per laadactie geldt een tijdslimiet.
- Negatieve antwoorden hebben een levensduur; tijdelijke fouten gebruiken een kortere levensduur. Voor beide geldt een aparte aantallimiet.
- Hoe lang vóór het verstrijken vermeldingen bij de scan worden verwijderd, en de tussenruimte van de achtergrondscan.
- De ALPN-lijsten voor TCP en QUIC zijn standaard leeg en moeten expliciet worden ingesteld.

## Gebruik

Het volgende voorbeeld komt overeen met `examples/static_cert.rs`.

```rust
//! Biedt via de cache hetzelfde testcertificaat aan voor zowel TCP als QUIC.
//!
//! Het standaardbereik beantwoordt zowel genaaamde hosts als clients die geen SNI hebben verzonden,
//! De cache bouwt met één laadactie de TCP- en QUIC-serverconfiguraties, elk met hun eigen ALPN-lijst.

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
