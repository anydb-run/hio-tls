[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Englisch](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Vereinfachtes Chinesisch](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Der dynamische Einzelkern-Zertifikatsspeicher von hio.

Ein TLS-Listener oder QUIC-Endpunkt ruft die Serverkonfiguration für einen Hostnamen aus dem Cache ab. Ein kalter Hostname löst nur einmal den Ladevorgang aus, der über den `CertLoader` von [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) erfolgt; gleichzeitige Anfragen für denselben Hostnamen teilen sich diesen Ladevorgang, ein Wildcard-Zertifikat überschreibt mit einer einzigen Kopie sämtliche einstufigen Subdomains.

Der Cache verwendet keine kernübergreifenden Primitiven: Der Zustand wird in `Rc`, `RefCell` und `Cell` gehalten. Nur die gemeinsam genutzte Konfiguration, die der rustls-Konstruktor verlangt, nutzt `Arc`.

## Kernmerkmale

- Bedarfsgesteuertes SNI-Laden: Das Zertifikat wird über den asynchronen `CertLoader`-Vertrag von `hio_cert_trait` geladen. Es wird nur einmal geparst; der private Schlüssel wird vom Graviola-Anbieter mit dem Endzertifikat abgeglichen. Jeder Eintrag behält sowohl die TCP- als auch die QUIC-Serverkonfiguration.
- Schutz gegen parallele Cache-Throughs: Bei gleichzeitigen Cache-Misses für denselben Hostnamen wird die Ladeoperation nur einmal ausgeführt. Pro Host gibt es einen `Notify`, der alle wartenden Prozesse aufweckt. Die Tabelle für laufende Ladevorgänge ist begrenzt; bei Freigabe eines Slots werden alle wartenden Anfragen aufgeweckt, und jeder einzelne Ladevorgang unterliegt einem Timeout.
- Unabhängiger Negativ-Cache: Fehlende Zertifikate sowie Zertifikate, die „beim Laden bereits abgelaufen" sind, werden für eine Minute gecacht. Sofortige Fehler des Loaders führen zu einer kürzeren Backoff-Zeit, und `remove` wird niemals aufgerufen.
- Standardmäßig S3-FIFO-Eviction: Neue Einträge gelangen in die kleine Warteschlange; wiederverwendete Einträge werden in die Hauptwarteschlange befördert, und reine Scans beeinträchtigen diese nicht. Alternativ kann LRU gewählt werden; `max_cert_cnt` begrenzt die Anzahl der Host-Einträge.
- Das Ablaufdatum hat zwei Pfade: Wird ein Eintrag abgerufen, dessen `not_after` bereits überschritten ist, wird er entfernt, der Loader benachrichtigt und einmal neu geladen. Bleibt das Zertifikat auch nach dem erneuten Laden abgelaufen, wird erneut benachrichtigt und der Eintrag in den Negativ-Cache geschrieben. Pro Kern läuft eine Scan-Koroutine, die Einträge entfernt, die innerhalb eines Tages ablaufen, bereits abgelaufene Zertifikate meldet sowie inaktive Einträge und Negativ-Cache-Einträge bereinigt.
- Wildcard-Zertifikate decken alle einstufigen Subdomains ab; Top-Level-Domains werden separat geparst. Zertifikate mit Standardbereich beantworten beliebige Hostnamen, einschließlich Clients, die kein SNI gesendet haben.
- `resolve_tcp` und `resolve_quic` teilen sich dieselben Einträge, geben jedoch jeweils die Konfiguration mit der eigenen ALPN-Liste zurück. Vor der Veröffentlichung erneuerter Zertifikate durch andere Kerne kann `invalidate` verwendet werden, um den Host, dessen negative Antworten sowie den gemeinsam genutzten Standardeintrag zu verwerfen. Der Standardeintrag dient allen Hosts, weshalb auch andere Hosts, die von ihm abhängen, ihn bei der nächsten Auflösung erneut laden.
- Die Gültigkeitsdauer des Endzertifikats wird von einem reinen Rust-DER-Parser geparst, der `UTCTime` und `GeneralizedTime` gemäß RFC 5280 unterstützt. Der Fingerabdruck des Endzertifikats wird mit Graviolas SHA-256 berechnet.
- Über `ExecClock` wird der grobgranulare Wandzeitwert direkt aus dem Cache des aktuellen `hio`-Executors abgelesen (bei Abwesenheit einer Runtime wird auf die Systemuhr zurückgefallen), um häufige Systemaufrufe auf Handshake- und Scan-Pfaden zu vermeiden.
- Öffentliche Unter-Module `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) und `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), die nachgelagerten Modulen die Wiederverwendung von Zertifikatsanalyse, kTLS-Serverkonfiguration sowie der `SSL_CERT_FILE`/`SSL_CERT_DIR`-basierten Client-Trust-Validierung ermöglichen.

## Konfiguration

Initialstrategie von `CertStoreCfg::new`:

- Standardmäßig wird `EvictPolicy::S3Fifo` verwendet.
- Für präzise und Wildcard-Einträge gibt es eine Obergrenze; die Lebensdauer inaktiver Einträge ist standardmäßig nicht aktiviert.
- Die Anzahl der laufenden Ladevorgänge ist begrenzt, und jeder Ladevorgang unterliegt einem Timeout.
- Negative Antworten haben eine Lebensdauer; bei sofortigen Fehlern ist diese kürzer. Für beide Arten gibt es jeweils eine Obergrenze.
- Wie lange vor dem Ablaufdatum Einträge entfernt werden sowie das Intervall der Hintergrundscans.
- Die ALPN-Listen für TCP und QUIC sind standardmäßig leer und müssen explizit festgelegt werden.

## Verwendung

Das folgende Beispiel entspricht `examples/static_cert.rs`.

```rust
//! Stellt über den Cache für TCP und QUIC dasselbe Testzertifikat bereit.
//!
//! Der Standardbereich beantwortet sowohl benannte Hostnamen als auch Clients, die kein SNI gesendet haben;
//! der Cache erstellt mit einem einzigen Ladevorgang die TCP- und QUIC-Serverkonfigurationen für die jeweiligen ALPN-Listen.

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
