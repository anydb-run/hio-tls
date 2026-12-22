[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engleză](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Chineză simplificată](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Cache-ul dinamic de certificate pe un singur nucleu al hio.

Un listener TLS sau un endpoint QUIC solicită configurația de server din cache în funcție de numele de gazdă. Un nume de gazdă rece declanșează o singură încărcare, efectuată prin `CertLoader` din [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); cererile concurente pentru același nume de gazdă partajează această încărcare, iar un certificat wildcard acoperă cu o singură copie toate subdomeniile sale de nivel unic.

Cache-ul nu deține primitive inter-nucleu: starea este păstrată în `Rc`, `RefCell` și `Cell`. Doar configurația partajată cerută de constructorul rustls folosește `Arc`.

## Caracteristici principale

- Încărcare SNI la cerere: se încarcă prin contractul asincron `CertLoader` din `hio_cert_trait`. Certificatul se analizează o singură dată, cheia privată este asociată cu certificatul frunză de furnizorul graviola, iar fiecare intrare păstrează simultan configurații de server atât pentru TCP, cât și pentru QUIC.
- Protecție anti-concurență: la o lipsire concurentă pentru același nume de gazdă se execută o singură încărcare. Un `Notify` per gazdă trezește toți așteptătorii; tabelul de încărcări în curs este limitat, iar la eliberarea unui slot se trezește întreaga coadă de cereri; fiecare încărcare individuală are un timeout.
- Cache negativ independent: certificatele lipsă și cele „încărcate, dar deja expirate" se cachează un minut; erorile tranzitorii ale încărcătorului folosesc o perioadă de backoff mai scurtă și nu se apelează niciodată `remove`.
- Eliminarea implicită S3-FIFO: intrările noi intră într-o coadă mică, intrările refolosite sunt promovate în coada principală, iar scanările pure nu poluează coada principală; se poate alege și LRU, `max_cert_cnt` limitând numărul de intrări pe gazdă.
- Expirarea are două căi: la accesarea unei intrări al cărei `not_after` a trecut, aceasta se elimină, se notifică încărcătorul și se reîncarcă o dată; dacă reîncărcarea returnează tot un certificat expirat, se notifică din nou și se scrie în cache-ul negativ. Fiecare nucleu are o corutină de scanare responsabilă cu eliminarea intrărilor care vor expira în decurs de o zi, notificarea certificatelor deja expirate și curățarea intrărilor inactive și a cache-ului negativ.
- Un certificat wildcard acoperă toate subdomeniile de nivel unic, iar domeniul de nivel superior se analizează separat; certificatele cu domeniu implicit răspund pentru orice gazdă, inclusiv pentru clienții care nu au trimis SNI.
- `resolve_tcp` și `resolve_quic` împărtășesc aceeași intrare, dar returnează configurația cu listele respective de ALPN; înainte ca alte nuclee să publice certificatul reînnoit, se poate folosi `invalidate` pentru a discărca gazda respectivă, răspunsul său negativ și intrarea implicită partajată. Intrarea implicită servește toate gazdele, astfel încât celelalte gazde care depind de ea vor fi reîncărcate la următoarea rezolvare.
- Validitatea certificatului de frunze este analizată de un cititor DER scris în Rust pur, cu suport pentru `UTCTime` și `GeneralizedTime` din RFC 5280; amprenta certificatului de frunze folosește SHA-256 din graviola.
- Prin `ExecClock` se citește direct ceasul de perete de granularitate grosieră din cache-ul executorului `hio` (în absența unui runtime, se revine la ceasul sistemului), evitând apeluri de sistem frecvente pe căile de handshake și scanare.
- Submodulele publice `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) și `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) permit reutilizarea în aval a analizei certificatelor, a configurării serverului kTLS și a verificării încrederii clientului pe baza `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Configurare

Strategia inițială a `CertStoreCfg::new`:

- Se folosește implicit `EvictPolicy::S3Fifo`.
- Intrările pentru domenii exacte și wildcard au un prag maxim de număr, iar durata de inactivitate este dezactivată implicit.
- Încărcările în curs au un prag maxim de număr, iar fiecare încărcare are un timeout.
- Răspunsurile negative au o durată de viață, eșecurile tranzitorii folosesc o durată mai scurtă, iar ambele au praguri maxime de număr.
- Cât de înainte de expirare se elimină intrările la scanare și intervalul scanării în fundal.
- Listele ALPN pentru TCP și QUIC sunt goale implicit, trebuie setate explicit.

## Utilizare

Exemplul de mai jos corespunde fișierului `examples/static_cert.rs`.

```rust
//! Oferă același certificat fixture pentru TCP și QUIC prin intermediul memoriei cache.
//!
//! Domeniul implicit răspunde atât la gazdele denumite, cât și la clienții care nu trimit SNI,
//! memoria cache construiește configurații de server TCP și QUIC cu listele ALPN proprii printr-o singură încărcare.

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
