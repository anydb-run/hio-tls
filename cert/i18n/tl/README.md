[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Tsino](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Ang single-core dynamic na certificate cache ng hio.

Kinukuha ng mga TLS listener o QUIC endpoint ang server configuration mula sa cache batay sa hostname. Ang isang hindi pa naka-cache na hostname ay magtiti-trigger lamang ng isang pag-load, na isinasagawa ng `CertLoader` ng [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); ang sabay-sabay na request para sa parehong hostname ay magbabahagi sa pag-load na iyan, habang ang wildcard certificate naman ay magagamit ang iisang kopya para saklawin ang lahat ng single-level subdomain nito.

Hindi nagtataglay ang cache ng cross-core primitives: ang estado ay nasa `Rc`, `RefCell`, at `Cell`. Tanging ang shared configuration na kinakailangan ng rustls constructor ang gumagamit ng `Arc`.

## Mga Pangunahing Tampok

- On-demand na pag-load ng SNI: ini-load sa pamamagitan ng asynchronous `CertLoader` contract ng `hio_cert_trait`. Isang beses lamang sinusuri ang certificate; itinatugma ng graviola provider ang private key sa leaf certificate; at pinapanatili ng bawat entry ang magkahiwalay na server configuration para sa TCP at QUIC.
- Proteksyon laban sa concurrent stampede: Para sa iisang hostname, ang mga concurrent na hindi pagtugon ay isang beses lamang ang gagawing pag-load. Bawat host ay may isang `Notify` na nagpapagising sa lahat ng naghuhintay; may limitasyon ang talaan ng mga in-flight na pag-load, at kapag napalaya ang isang slot, gugisingin ang lahat ng nasa pila na request; mayroon ding timeout ang bawat pag-load.
- Hiwalay na negative cache: ang mga entry na walang certificate at ang mga "na-load pero expired na agad" ay naka-cache nang isang minuto; ang mga panandaliang error sa loader ay gumagamit ng mas maikling backoff, at hindi kailanman tinatawag ang `remove`.
- Default na S3-FIFO eviction: ang mga bagong entry ay pumapasok sa maliit na queue; ang mga muling ginamit na entry ay itinataas sa pangunahing queue; hindi nakakaapekto sa pangunahing queue ang purong pag-scan. Pwede ring piliin ang LRU, at kinokontrol ng `max_cert_cnt` ang bilang ng mga entry bawat hostname.
- May dalawang landas para sa expiration: kapag natamaan ang isang entry na lampas na sa `not_after`, inaalis ito, ipinapaalam sa loader, at muling ini-load; kung expired pa rin ang muling na-load na certificate, ipinapaalam itong muli at isinusulat sa negative cache. Isang scan coroutine bawat core ang responsable sa pag-alis ng mga entry na mag-Expire sa loob ng isang araw, pag-uulat sa mga expired na certificate, at paglilinis ng mga idle entry at negative cache.
- Sinasaklaw ng wildcard certificate ang lahat ng single-level subdomain, habang hiwalay na sinusuri ang top-level domain; ang default-scoped certificate ay tumutugon sa anumang hostname, kabilang ang mga client na hindi nagpadala ng SNI.
- Ang `resolve_tcp` at `resolve_quic` ay nagbabahagi ng iisang set ng mga entry, ngunit binabalik ang sariling configuration ng ALPN list; bago ilabas ng ibang core ang mga renewed na certificate, maaaring gamitan ang `invalidate` para itapon ang hostname na iyon, ang negatibong sagot nito, at ang shared na default entry. Ang default entry ay nagsisilbi sa lahat ng host, kaya ang ibang host na umaasa rito ay muling ilolo-load din sa susunod na resolusyon.
- Ang validity period ng leaf certificate ay sinusuri ng isang purong Rust na DER reader, na sumusuporta sa `UTCTime` at `GeneralizedTime` ng RFC 5280; ang fingerprint ng leaf certificate ay gumagamit ng SHA-256 ng graviola.
- Gamitin ang `ExecClock` para direktang mabasa ang coarse-grained wall clock na naka-cache sa kasalukuyang `hio` executor (kung walang runtime, bumabalik sa system clock), upang maiwasan ang maraming system call sa handshake at scan path.
- Ilanang ang mga sub-module na `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) at `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), para magamit ng downstream components ang certificate parsing, kTLS server configuration, at client trust validation gamit ang `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurasyon

Paunang policy ng `CertStoreCfg::new`:

- Default na gumagamit ng `EvictPolicy::S3Fifo`.
- May limitasyon sa bilang ng mga exact at wildcard na entry; hindi naka-enable ang idle lifetime sa default.
- May limitasyon sa bilang ng mga kasalukuyang pag-load, at may timeout ang bawat pag-load.
- May lifetime ang mga negatibong sagot; mas maikli ang lifetime para sa mga panandaliang failure, at may hiwalay na limitasyon sa bilang ang dalawa.
- Gaano katagal bago mag-expire ang isang entry bago ito alisin ng scan, at ang interval ng background scan.
- Default na walang laman ang ALPN list para sa TCP at QUIC, kaya kailangan itong itakda nang hayagan.

## Paggamit

Ang sumusunod na halimbawa ay tumutugma sa `examples/static_cert.rs`.

```rust
//! Nagbibigay ng parehong fixture certificate para sa TCP at QUIC sa pamamagitan ng cache.
//!
//! Ang default scope ay tumutugon sa parehong mga named host at mga client na hindi nagpadala ng SNI,
//! at bumubuo ang cache ng magkahiwalay na TCP at QUIC server configuration na may kani-kanilang ALPN list sa pamamagitan ng isang beses na pag-load.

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
