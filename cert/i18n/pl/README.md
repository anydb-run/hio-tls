[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angielski](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Chiński uproszczony](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Jednordzeniowy, dynamiczny bufor certyfikatów hio.

Słuchacz TLS lub punkt końcowy QUIC pobiera konfigurację serwera z bufora na podstawie nazwy hosta. Nowa nazwa hosta uruchamia ładowanie tylko raz, realizowane przez `CertLoader` z [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); współbieżne żądania dla tej samej nazwy hosta współdzielą to ładowanie, a certyfikat wielodomenowy zastępuje wszystkie swoje subdomeny pierwszego poziomu jedną kopią.

Bufor nie przechowuje prymitywów między rdzeniami: stan jest trzymany w `Rc`, `RefCell` i `Cell`. Tylko konfiguracja współdzielona, wymagana przez konstruktor rustls, używa `Arc`.

## Główne cechy

- Ładowanie SNI na żądanie: ładowanie odbywa się za pomocą asynchronicznego kontraktu `CertLoader` z `hio_cert_trait`. Certyfikat jest analizowany tylko raz, klucz prywatny jest dopasowywany do certyfikatu końcowego przez dostawcę graviola, a każdy wpis zawiera zarówno konfigurację serwera TCP, jak i QUIC.
- Ochrona przed jednoczesnym przebiciem: równoczesne niepowodzenia cache dla tego samego hosta powodują wykonanie ładowania tylko raz. Każdy host posiada jeden `Notify`, który budzi wszystkich oczekujących; tabela bieżących ładowań ma górny limit, a zwolnienie slotu budzi wszystkie żądania w kolejce; pojedyncze ładowanie ma limit czasu.
- Niezależny bufor negatywny: brakujące certyfikaty oraz certyfikaty „już wygasłe po załadowaniu" są buforowane przez minutę; błędy chwilowe ładowarki wykorzystują krótszy okres wycofania i nigdy nie wywołuje się `remove`.
- Domyślna polityka usuwania S3-FIFO: nowe wpisy trafiają do małej kolejki, ponownie wykorzystywane wpisy są awansowane do głównej kolejki, a czyste skanowanie nie modyfikuje głównej kolejki; można również wybrać LRU, a `max_cert_cnt` ogranicza liczbę wpisów per host.
- Wygaśnięcie ma dwie ścieżki: gdy trafiony wpis ma przekroczoną datę `not_after`, jest usuwany, ładowarka jest informowana i wywołuje ponowne ładowanie; jeśli ponowne ładowanie nadal zwraca wygasły certyfikat, informacja jest ponownie przekazywana, a wpis zapisywany w buforze negatywnym. W każdym rdzeniu działa współbieżny skaner odpowiedzialny za usuwanie wpisów wygasających w ciągu doby, informowanie o już wygasłych certyfikatach oraz czyszczenie puste wpisów i bufora negatywnego.
- Certyfikat wielodomenowy obejmuje wszystkie subdomeny pierwszego poziomu, a domeny najwyższego poziomu są rozwiązywane oddzielnie; certyfikat o domyślnym zakresie odpowiada na dowolnego hosta, w tym klientów, którzy nie wysłali SNI.
- `resolve_tcp` i `resolve_quic` współdzielą ten sam wpis, ale zwracają konfiguracje z własnymi listami ALPN; przed opublikowaniem odnowionych certyfikatów przez inne rdzenie można użyć `invalidate`, aby odrzucić ten host, jego negatywne odpowiedzi oraz współdzielony wpis domyślny. Wpis domyślny obsługuje wszystkie hosty, dlatego inne hosty od niego zależne również ponownie załadują dane przy następnym rozstrzyganiu.
- Okres ważności certyfikatu końcowego jest analizowany przez czytnik DER w czystym Rust, obsługujący `UTCTime` i `GeneralizedTime` z RFC 5280; sygnatura certyfikatu końcowego wykorzystuje SHA-256 z graviola.
- Za pośrednictwem `ExecClock` bezpośrednio odczytywać gruboziarnisty zegar rzeczywisty buforowany przez bieżący executor `hio` (przy braku runtime – przejście na zegar systemowy), aby uniknąć częstych wywołań systemowych na ścieżkach handshake i skanowania.
- Eksponowane moduły podrzędne `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) oraz `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), służące modułom poślednim do ponownego wykorzystania analizy certyfikatów, konfiguracji serwera kTLS oraz weryfikacji zaufania po stronie klienta przy użyciu `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfiguracja

Początkowa strategia dla `CertStoreCfg::new`:

- Domyślnie używany jest `EvictPolicy::S3Fifo`.
- Wpisy domen dokładnych i dzikich mają limit liczbowy, a czas życia bezczynności jest domyślnie wyłączony.
- Liczba ładowań w toku jest ograniczona, a każde ładowanie ma limit czasu.
- Odpowiedzi negatywne mają czas życia, błędy chwilowe krótszy czas życia, a oba rodzaje wpisów mają osobne limity liczbowe.
- Próg czasu przed wygaśnięciem, przy którym skanowanie usuwa wpisy, oraz interwał skanowania w tle.
- Listy ALPN dla TCP i QUIC są domyślnie puste i wymagają jawnego ustawienia.

## Użycie

Poniższy przykład odpowiada plikowi `examples/static_cert.rs`.

```rust
//! Za pomocą pamięci podręcznej dostarcza ten sam certyfikat testowy dla TCP i QUIC.
//!
//! Domyślny zakres obsługuje jednocześnie hosty nazwane oraz klientów nie wysyłających SNI,
//! pamięć podręczna na jednym ładowaniu buduje konfiguracje serwerów TCP i QUIC z własnymi listami ALPN.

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
