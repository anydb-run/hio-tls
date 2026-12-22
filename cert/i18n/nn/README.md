[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![engelsk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![forenkla kinesisk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Den einkjerna dynamiske sertifikatlaginga til hio.

Ein TLS-lyttar eller ein QUIC-endepunkt hentar tenarkonfigurasjonen frå laginga basert på vertsnamn. Eit kaldt vertsnamn utløyser berre éi lasing, som blir fullført med `CertLoader` frå [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); samtidige førespurnader for same vertsnamn deler denne lasinga, medan eit wildcardsertifikat dekkjer alle éinnivå-underdomenane med éi kopi.

Laginga held ikkje på tverrkjerne-primitive: Tilstanden blir lagd i `Rc`, `RefCell` og `Cell`. Berre dei delte konfigurasjonane som rustls-konstruktoren krev, bruker `Arc`.

## Hovudtrekk

- SNI-lasing ved behov: Lasta inn gjennom den asynkrone `CertLoader`-kontrakten i `hio_cert_trait`. Sertifikatet blir berre analysert éin gong, den private nøkkelen blir matcha med bladsertifikatet via graviola-leverandøren, og kvar post inneheld både TCP- og QUIC-tenarkonfigurasjon.
- Vern mot samtidig gjengjeng: Samtidige trefflaussøk for same vertsnamn utfører berre éin innlasting. Kvar vert har eitt `Notify`-objekt som vekjar alle som ventar. Tabellen for pågåande innlastingar har ein øvre grense; når ein plass frigjerd, vekjast alle køande førespurnadar. Kvart innlasting har ein timeout.
- Uavhengig negativ laging: Manglande sertifikat og «allereie utgått ved lasing» lagast i éin minutt; momentane feil hos lastaren bruker kortare tilbakekøyring, og `remove` blir aldri kalla.
- Standardutskifting med S3-FIFO: Nye postar går inn i den vesle køen, medan postar som blir brukte på nytt, blir flytta opp i hovudkøen; rein skanning forurenser ikkje hovudkøen. LRU kan òg veljast, og `max_cert_cnt` avgrensar talet på postar per vert.
- Utgåing har to vegar: Når ein post som har passert `not_after` treffast, blir han fjerna, lastaren blir informert, og posten lastast på nytt; om den nye lasinga framleis er eit utgått sertifikat, blir lastaren informert på nytt og posten skrivast til den negative laginga. Éin skanningskoroutine per kjerne fjernar postar som kjem til å gå ut innan eitt døgn, informer om utgåtte sertifikat og ryddar inaktive postar og den negative laginga.
- Eit wildcardsertifikat dekkjer alle éinnivå-underdomenar, medan
- `resolve_tcp` og `resolve_quic` deler same oppføring, men returnerer kvar sin konfigurasjon med eigen ALPN-liste; før andre kjerner publiserer fornyde sertifikatar, kan ein bruke `invalidate` til å kassere verten, det negative svaret og den delte standardoppføringa. Standardoppføringa er tenestelysande for alle vertar, så andre vertar som er avhengige av ho, vil òg laste ho på nytt ved neste oppslag.
- Gjøldstida for bladsertifikatet blir tolka av ein rein Rust-DER-lesar, med støtte for `UTCTime` og `GeneralizedTime` frå RFC 5280; fingeravtrykket til bladsertifikatet bruker SHA-256 frå graviola.
- Les den grovkorna veggklokka i bufferen til den gjeldande `hio`-eksekutoren direkte via `ExecClock` (fell tilbake på systemklokka dersom det ikkje finst nokon køyringsmiljø), for å unngå hyppige systemkall på handhelsing- og skanningsvegane.
- Gjer undermodulane `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) og `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) offentlege, slik at nedstraums komponentar kan gjenbruke sertifikatanalyse, kTLS-serverkonfigurasjon og klient-tillitsvalidering med `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurasjon

Startstrategien for `CertStoreCfg::new`:

- Som standard blir `EvictPolicy::S3Fifo` brukt.
- Oppføringar for eksakte og generiske domene har ein øvre talgrense, og inaktivitetstid er ikkje aktivert som standard.
- Pågåande lastingar har ein øvre talgrense, og kvar enkel lasting har ein tidsavgrensing.
- Negative svar har ein levetid, midlertidige feil brukar ein kortare levetid, og begge har kvar sin øvre talgrense.
- Kor lenge før utløpet skanninga fjernar oppføringar, og intervallet for bakgrunnsskanning.
- ALPN-listene for TCP og QUIC er tomme som standard og må setjast eksplisitt.

## Bruk

Dømet nedanfor svarer til `examples/static_cert.rs`.

```rust
//! Gjev TCP og QUIC same testsertifikat gjennom hurtigbufringa.
//!
//! Som standard svarer omfanget både til namngjevne vertar og klientar som ikkje sender SNI,
//! Hurtigbufringa byggjer med éin lasting opp serverkonfigurasjonar for TCP og QUIC med kvar sin ALPN-liste.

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
