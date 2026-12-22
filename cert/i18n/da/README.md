[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelsk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Simplificeret kinesisk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio's dynamiske certifikatcache på én kerne.

En TLS-lytter eller et QUIC-endepunkt anmoder cachen om serverkonfiguration baseret på værtsnavn. Et koldt værtsnavn udløser kun én indlæsning, som gennemføres via `CertLoader` i [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); samtidige anmodninger for det samme værtsnavn deler denne indlæsning, mens et wildcard-certifikat med én kopi dækker alle dets enkeltleddede subdomæner.

Cachen indeholder ingen kerneoverskridende primitiver: tilstanden lagres i `Rc`, `RefCell` og `Cell`. Kun den delte konfiguration, som rustls-konstruktoren kræver, bruger `Arc`.

## Kernegenskaber

- SNI-indlæsning efter behov: indlæses via den asynkrone `CertLoader`-kontrakt i `hio_cert_trait`. Certifikatet analyseres kun én gang, den private nøgle matches med bladcertifikatet via graviola-leverandøren, og hver post bevarer både TCP- og QUIC-serverkonfigurationer.
- Beskyttelse mod stamper-through: Samtidige cache-miss for samme værtsnavn udfører indlæsningen kun én gang. En `Notify` pr. vært vågner alle ventende, tabellen over igangværende indlæsninger har en øvre grænse, ved frigivelse af pladser vågnes alle køende forespørgsler, og en enkelt indlæsning har en tidsgrænse.
- Uafhængig negativ cache: manglende certifikater og certifikater, der er "udløbet umiddelbart efter indlæsning", lagres i ét minut; øjeblikkelige fejl i indlæseren bruger kortere backoff, og `remove` kaldes aldrig.
- Standardfjernelse med S3-FIFO: nye poster rykker ind i den lille kø, genbrugte poster promoveres til hovedkøen, og rene scanninger forurener ikke hovedkøen. LRU kan også vælges, og `max_cert_cnt` begrænser antallet af værtsposter.
- Der er to veje ved udløb: når en post, der allerede er efter `not_after`, træffes, fjernes den, indlæseren informeres, og den indlæses igen; hvis den genindlæste post stadig er udløbet, informeres indlæseren igen, og posten skrives til den negative cache. En scannegoroutine pr. kerne fjerner poster, der udløber inden for ét døgn, informerer om allerede udløbne certifikater og rydder inaktive poster samt den negative cache.
- Et wildcard-certifikat dækker alle enkeltleddede subdomæner, mens topdomæner analyseres separat; certifikater med standardområde besvarer ethvert værtsnavn, herunder klienter, der ikke har sendt SNI.
- `resolve_tcp` og `resolve_quic` deler den samme samling poster, men returnerer hver sin konfiguration med ALPN-liste; før andre kerner publicerer fornyede certifikater kan man med `invalidate` kassere værten, dens negative svar og den delte standardpost. Standardposten betjener alle værter, så andre værter, der afhænger af den, vil også genindlæse ved næste opløsning.
- Bladcertifikatets gyldighedsperiode analyseres af en ren Rust-DER-læser, der understøtter `UTCTime` og `GeneralizedTime` i RFC 5280; bladcertifikatets fingeraftryk beregnes med graviolas SHA-256.
- Læs den grovkornede vægur direkte fra den aktuelle `hio`-eksekutors cache via `ExecClock` (falder tilbage til systemuret ved fravær af køretid), undgå hyppige systemkald på håndtryks- og scanningsstier.
- Gør undermodulerne `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) og `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) offentligt tilgængelige, så nedstrømskomponenter kan genbruge certifikatparsning, kTLS-serverkonfiguration samt klientverifikation af tillid via `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfiguration

Initialpolitik for `CertStoreCfg::new`:

- Standarden er `EvictPolicy::S3Fifo`.
- Der er en øvre grænse for antallet af præcise og wildcard-poster; inaktiv levetid er som standard ikke aktiveret.
- Der er en øvre grænse for antallet af igangværende indlæsninger, og hver indlæsning har en tidsgrænse.
- Negative svar har en levetid; øjeblikkelige fejl bruger kortere levetid, og begge har hver sin øvre grænse for antal.
- Hvor tidligt før udløb scanninger fjerner poster samt intervallet mellem baggrundsscanninger.
- ALPN-listerne for TCP og QUIC er som standard tomme og skal indstilles eksplicit.

## Brug

Følgende eksempel svarer til `examples/static_cert.rs`.

```rust
//! Gennem cachen leveres samme fixture-certifikat til TCP og QUIC.
//!
//! Med standardområde besvares både navngivne værter og klienter uden SNI,
//! Cachen opretter TCP- og QUIC-serverkonfigurationer med respektive ALPN-lister gennem én indlæsning.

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
