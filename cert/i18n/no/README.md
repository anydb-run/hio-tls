[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelsk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Forenklet kinesisk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Den enkeltkjernede dynamiske sertifikathurtigbufferen til hio.

En TLS-lytter eller QUIC-endepunkt henter serverkonfigurasjon fra hurtigbufferen basert på vertsnavn. Et kaldt vertsnavn utløser kun én lasting, som fullføres via `CertLoader` i [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); samtidige forespørsler for samme vertsnavn deler denne lastingen, mens et wildcardsertifikat dekker alle enkeltunderdomener med én kopi.

Hurtigbufferen holder ingen kjernegrensende primitiver: tilstand lagres i `Rc`, `RefCell` og `Cell`. Kun den delte konfigurasjonen som rustls-konstruktoren krever, bruker `Arc`.

## Hovedegenskaper

- SNI-lasting etter behov: lastes via den asynkrone `CertLoader`-kontrakten i `hio_cert_trait`. Sertifikatet tolkes kun én gang, den private nøkkelen matcher mot bladsertifikatet via graviola-leverandøren, og hver oppføring beholder både TCP- og QUIC-serverkonfigurasjon.
- Beskyttelse mot samtidige treffmangler: Ved samtidige treffmangler for samme vertsnavn utføres bare én innlasting. Hvert vertsnavn har én `Notify` som vekker alle ventende prosesser. Tabellen for pågående innlastinger har en øvre grense, og når en plass frigjøres, vekkes alle forespørsler i køen. Hver enkelt innlasting har en tidsavbruddsgrense.
- Uavhengig negativ hurtigbuffer: fravær av sertifikat og «lastet, men allerede utløpt» lagres i ett minutt; midlertidige feil fra lasteren bruker kortere backoff, og `remove` kalles aldri.
- Standard S3-FIFO-utskifting: nye oppføringer går inn i den lille køen, gjenbrukte oppføringer rykkes opp i hovedkøen, og ren skanning forurenser ikke hovedkøen; LRU kan også velges, og `max_cert_cnt` begrenser antallet vertsuppføringer.
- Det finnes to veier for utløp: når en oppføring som har passert `not_after` treffes, fjernes den, lasteren varsles og den lastes på nytt én gang; dersom den nye lastingen fortsatt er et utløpt sertifikat, varsles lasteren igjen og den skrives til den negative hurtigbufferen. Én skanningskoroutine per kjerne fjerner oppføringer som skal utløpe innen én dag, varsler om allerede utløpte sertifikater, og rydder inaktive oppføringer og den negative hurtigbufferen.
- Et wildcards
- `resolve_tcp` og `resolve_quic` deler de samme oppføringene, men returnerer konfigurasjoner med sine respektive ALPN-lister. Før andre kjerner publiserer fornyede sertifikater kan `invalidate` brukes til å kassere vertsnavnet, dets negative svar og den delte standardoppføringen. Standardoppføringen tjener alle vertsnavn, så andre vertsnavn som er avhengige av den, lastes også på nytt ved neste oppslag.
- Utløpstid for bladsertifikat tolkes av en ren Rust-basert DER-leser som støtter `UTCTime` og `GeneralizedTime` fra RFC 5280; fingeravtrykk for bladsertifikat bruker graviolas SHA-256.
- Les den grovkornede vegghora direkte fra hurtigbufferen til den gjeldende `hio`-eksekutoren via `ExecClock` (fall tilbake på systemklokken hvis det ikke finnes kjøreramme), for å unngå hyppige systemkall i håndtrykks- og skanningsruter.
- Eksponerer undermodulene `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) og `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) for nedstrøms gjenbruk av sertifikatanalyse, kTLS-serverkonfigurasjon og klientbasert tillitsverifisering via `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurasjon

Startpolicy for `CertStoreCfg::new`:

- Bruker `EvictPolicy::S3Fifo` som standard.
- Oppføringer for eksakte og villekortsdomener har antallsgrenser; inaktiv levetid er ikke aktivert som standard.
- Pågående lastinger har en antallsgrense; hver enkelt last har en tidsbegrensing.
- Negative svar har en levetid; forbigående feil bruker kortere levetid; begge har hver sin antallsgrense.
- Hvor lenge før utløp oppføringer skal fjernes ved skanning, samt intervall for bakgrunnsskanning.
- ALPN-listene for TCP og QUIC er tomme som standard og må settes eksplisitt.

## Bruk

Følgende eksempel samsvarer med `examples/static_cert.rs`.

```rust
//! Leverer samme fixture-sertifikat til TCP og QUIC via cache.
//!
//! Default-område svarer både på navngitte verter og klienter som ikke sender SNI,
//! Cache bygger TCP- og QUIC-tjenerkonfigurasjoner med hver sin ALPN-liste i én last.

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
