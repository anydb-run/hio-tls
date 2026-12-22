[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Αγγλικά](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Απλοποιημένα κινεζικά](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Συμβόλαιο φόρτωσης πιστοποιητικών μεταξύ της δυναμικής προσωρινής μνήμης πιστοποιητικών και της υποκείμενης αποθήκευσης.

Αυτό το crate ορίζει τι ζητά η προσωρινή μνήμη από την αποθήκευση και τι επιστρέφει μετά τη λήξη μιας εγγραφής πιστοποιητικού. Εξαρτάται μόνο από τη βιβλιοθήκη προτύπου· οι προσαρμογείς βάσεων δεδομένων, Redis, S3 ή ACME μπορούν να υλοποιήσουν αυτό το συμβόλαιο χωρίς να εισάγουν στοίβα TLS ή το περιβάλλον εκτέλεσης hio.

## Τύποι

- Το `CertBundle` περιέχει μια κωδικοποιημένη αλυσίδα πιστοποιητικών και ένα ιδιωτικό κλειδί, και μπορεί να κατασκευαστεί είτε από κείμενο PEM είτε από ένα πιστοποιητικό DER ανά καταχώριση· το `with_scope` δηλώνει το κεντρικό όνομα που καλύπτει το πιστοποιητικό.
- Στο `CertScope`, το `Exact` δηλώνει το ακριβές κεντρικό όνομα που ζητήθηκε, το `Wildcard` δηλώνει όλους τους υποτομείς ενός επιπέδου κάτω από το γενικό όνομα που προκύπτει από το αίτημα, ενώ το `Default` δηλώνει οποιοδήποτε κεντρικό όνομα, συμπεριλαμβανομένων πελατών που δεν έστειλαν SNI.
- Το `ExpiredCert` επιστρέφει το κεντρικό όνομα από το οποίο φορτώθηκε το ληγμένο πιστοποιητικό, τη χρονική στιγμή `not_after` και το αποτύπωμα SHA-256 του DER του φύλλου πιστοποιητικού. Η αποθήκευση μπορεί να τα διαγράψει βάσει αυτών των προϋποθέσεων χωρίς να διαγράψει κατά λάθος ένα νέο πιστοποιητικό που μόλις ανανεώθηκε από άλλον πυρήνα.
- Το `CertLoader` φορτώνει πιστοποιητικά ανά προαιρετικό κεντρικό όνομα και διαγράφει ληγμένα πιστοποιητικά. Και οι δύο μέθοδοι επιστρέφουν εγγενή future χωρίς περιορισμό `Send`, συμβατά με το περιβάλλον εκτέλεσης ανά πυρήνα και νήμα.

Το κενό αποτέλεσμα αποτελεί σαφή αρνητική απάντηση και αποθηκεύεται προσωρινά· τα σφάλματα θεωρούνται στιγμιαίες αποτυχίες και επαναλαμβάνονται νωρίτερα.

## Χρήση

Το ακόλουθο παράδειγμα αντιστοιχεί στο `examples/file_loader.rs`.

```rust
//! Φόρτωση ενός πιστοποιητικού και ενός ιδιωτικού κλειδιού από κατάλογο που ονομάστηκε με το κεντρικό όνομα.
//!
//! Ο προσαρμογέας παρουσιάζει τις δύο κλήσεις που απαιτεί η αποθήκευση: όταν δεν υπάρχει αντικείμενο στην προσωρινή μνήμη, διαβάζει τα `<host>.crt` και
//! `<host>.key`· όταν λήξει το πιστοποιητικό στην προσωρινή μνήμη, διαγράφει αυτά τα δύο αρχεία. Τα παρακάτω future δεν χρειάζονται περιβάλλον εκτέλεσης για να
//! ολοκληρωθούν· το παράδειγμα τα εκτελεί μέσω ελάχιστου κύκλου διερεύνησης.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Αποθήκευση πιστοποιητικών σε κατάλογο με κλειδί το κεντρικό όνομα.
struct FileLoader {
  /// Ριζικός κατάλογος αποθήκευσης αρχείων PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Χρήση του `dir` ως ριζικού καταλόγου πιστοποιητικών.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Διαδρομή αρχείου για το κεντρικό όνομα `host` και την επέκταση.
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
    // Αν το αρχείο δεν υπάρχει πλέον, η διαγραφή θεωρείται ολοκληρωμένη· τα υπόλοιπα σφάλματα παραχωρούνται στην προσωρινή μνήμη.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Αν το αρχείο δεν υπάρχει πλέον, η διαγραφή θεωρείται ολοκληρωμένη.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Εκτέλεση ενός άμεσα έτοιμου future μέχρι την ολοκλήρωσή του.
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
  // Όταν το κεντρικό όνομα δεν υπάρχει στον κατάλογο, η φόρτωση επιστρέφει `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Η αναφορά λήξης διαγράφει από την προσωρινή μνήμη το πιστοποιητικό και το ιδιωτικό κλειδί που φορτώθηκαν για αυτό το κεντρικό όνομα.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
