[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angielski](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Chiński uproszczony](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Umowa ładowania certyfikatów między dynamiczną pamięcią podręczną certyfikatów a warstwą magazynowania.

Ten crate definiuje, co pamięć podręczna żąda od magazynu oraz co jest zwracane po wygaśnięciu rekordu certyfikatu. Zależy wyłącznie od biblioteki standardowej – adaptatory dla baz danych, Redis, S3 lub ACME mogą wdrożyć tę umowę bez wprowadzania stosu TLS ani runtime'u hio.

## Typy

- `CertBundle` niesie zakodowany łańcuch certyfikatów i klucz prywatny; może być zbudowany z tekstu PEM lub po jednym certyfikacie DER na pozycję. Metoda `with_scope` deklaruje nazwę hosta objętą certyfikatem.
- Pole `Exact` w `CertScope` oznacza dokładny host z żądania, `Wildcard` oznacza wszystkie jednopoziomowe subdomeny wyprowadzone z domeny generycznej żądania, a `Default` oznacza dowolny host, w tym klientów nie wysyłających SNI.
- `ExpiredCert` zwraca host, dla którego załadowano wygasły certyfikat, moment `not_after` oraz skrót SHA-256 DER certyfikatu liściowego – na tej podstawie magazyn może warunkowo usunąć certyfikat, nie ryzykując przypadkowego usunięcia nowego certyfikatu odnowionego właśnie na innym rdzeniu.
- `CertLoader` ładuje certyfikaty według opcjonalnego hosta i usuwa wygasłe certyfikaty; obie metody zwracają native futury bez ograniczenia `Send`, zgodne z runtime'em opartym na jednym wątku na rdzeń.

Pusty wynik to jednoznaczna odpowiedź negatywna i jest krótkotrwale buforowany; błąd oznacza awarię przejściową, co wywołuje wcześniejszą ponowną próbę.

## Użycie

Poniższy przykład odpowiada plikowi `examples/file_loader.rs`.

```rust
//! Ładowanie certyfikatu i klucza prywatnego z katalogu nazwanego po hoste.
//!
//! Adaptator ilustruje dwa wywołania, które musi zrealizować magazyn: odczytanie `<host>.crt` i
//! `<host>.key` przy przebraknięciu bufora oraz usunięcie tych dwóch plików po wygaśnięciu certyfikatu w buforze. Futury tutaj nie wymagają runtime'u,
//! aby się zakończyć – przykład napędza je pętlą minimalnego opytywania.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Katalogowy magazyn certyfikatów, w którym kluczem jest nazwa hosta.
struct FileLoader {
  /// Główny katalog przechowujący pliki PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Użycie `dir` jako głównego katalogu certyfikatów.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Ścieżka pliku odpowiadająca hostowi `host` i rozszerzeniu.
  fn path_of(&self, host: &str, ext: &str) -> PathBuf {
    self.dir.join(format!("{host}.{ext}"))
  }
}

impl CertLoader for FileLoader {
  type Err = io::Error;

  fn load(
    &self,
    host: Option<&str>,
  ) -> impl Future<Output = Result<Option<CertBundle>, io::Error>> {
    let Some(host) = host else {
      return ready(Ok(None));
    };
    let chain = fs::read_to_string(self.path_of(host, "crt"));
    let key = fs::read_to_string(self.path_of(host, "key"));
    ready(match (chain, key) {
      (Ok(chain), Ok(key)) => Ok(Some(CertBundle::pem(chain, key))),
      (Err(err), _) | (_, Err(err)) if err.kind() == io::ErrorKind::NotFound => Ok(None),
      (Err(err), _) | (_, Err(err)) => Err(err),
    })
  }

  fn remove(&self, cert: &ExpiredCert<'_>) -> impl Future<Output = Result<(), io::Error>> {
    let Some(host) = cert.host else {
      return ready(Ok(()));
    };
    // Jeśli plik nie istnieje, usunięcie jest uznane za zakończone; pozostałe błędy przekazywane są do bufora.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Jeśli plik nie istnieje, usunięcie jest uznane za zakończone.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Napędza natychmiast gotową futurowi aż do zakończenia.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

fn main() -> io::Result<()> {
  let loader = FileLoader::new("certs");
  // Gdy katalog nie zawiera danego hosta, ładowanie zwraca `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Zgłoszenie wygaśnięcia usuwa certyfikat i klucz prywatny załadowane dla tego hosta do bufora.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
