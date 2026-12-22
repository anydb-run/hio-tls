# hio_tls

Το TLS στρώμα του hio. Τροφοδοτεί απευθείας τη μη αποθηκευτική μηχανή καταστάσεων του [rustls](https://docs.rs/rustls), εκτελούμενο πάνω σε οποιοδήποτε ρεύμα `AsyncReadRentVec + AsyncWriteRentVec`, χωρίς πλέον να διατηρεί μόνιμα αποθηκευτικούς χώρους 16 KB για κάθε σύνδεση.

Μόλις το κρυπτογράφημα διαβαστεί σε ένα blok του pool buffer, παραδίδεται ως έχει στο rustls για επεξεργασία· το αποκρυπτογραφημένο καθαρό κείμενο γράφεται απευθείας στο buffer του καλούντος. Μόλις ένα blok εξαντληθεί, επιστρέφει αμέσως στο pool. Συνδέσεις keepalive σε αδράνεια δεν καταλαμβάνουν κανένα blok. Το μηχάνημα καταστάσεων στο επίπεδο χρήστη είναι περίπου 1,2 KB.

Από προεπιλογή, το χαρακτηριστικό δεν ενεργοποιείται. Σε Linux, μετά την ενεργοποίηση του `ktls`, μόλις ολοκληρωθεί η χειραψία, τα κλειδιά εισόδου και εξόδου παραδίδονται στον πυρήνα: η προστασία των καταγραφών μεταφέρεται στο socket, η μνήμη TLS στη λειτουργική κατάσταση του χρήστη μειώνεται στο 0, και αποστολείς μηδενικής αντιγραφής όπως το `send_file` μπορούν να λειτουργούν απευθείας πάνω στη συνδεδεμένη σύνδεση που έχει ήδη κρυπτογραφηθεί. Το `ktls_compiled()` αναφέρει κατά τη μεταγλώττιση αν η τρέχουσα κατασκευή διαθέτει αυτή τη δυνατότητα, χωρίς να πραγματοποιεί ανίχνευση στον πυρήνα.

## Αξιολόγηση επιδόσεων

${ ./bench.md }

## Βασικά χαρακτηριστικά

- Μη-επενδεδυμένο μηχάνημα καταστάσεων (χωρίς buffer): η σύνδεση διατηρεί μόνο την κατάσταση και τον πίνακα κλειδιών του rustls, χωρίς διπλό buffer εγγραφών με δυνατότητα επέκτασης.
- Μηδενική κατανάλωση σε αδράνεια: το παράθυρο κρυπτογράφηματος (`rx_buf`) και το προσωρινό buffer καθαρού κειμένου (`PlainBuf`) είναι δύο ανεξάρτητα bloks που απαιτούνται κατά τη χρήση (on-demand). Όταν ciascuno εξαντληθεί ή βρεθεί σε αδράνεια, επιστρέφει αμέσως στο `BufPool` και το `live_block_cnt` επιστρέφει στο 0. Το παράθυρο κρυπτογράφηματος αρχίζει από 4 KB και μεγεθύνεται κατά τη χρήση.
- Καταγραφή ροής ανάγνωσης/γραφής ανά επίπεδο καταγραφής: κάθε ανάγνωση επεξεργάζεται μία καταγραφή· οι μεγάλες εγγραφές με buffer χωρίζονται αυτόματα σε πολλαπλές καταγραφές και αποστέλλονται μαζικά μέσα σε μία κλήση, έως 64 KB. Το συσσωρευμένο κρυπτογραφημένο κείμενο γράφεται ως ένα ενιαίο μπλοκ pool μέσω μίας κλήσης `write_all`, ενώ το υπόλοιπο καθαρό κείμενο από μικρά buffer αποθηκεύεται προσωρινά για την επόμενη ανάγνωση. Όταν γεμίσει και το παράθυρο προσωρινής αποθήκευσης, οι ήδη αποκρυπτογραφημένες καταγραφές του rustls παραμένουν επίσης για την επόμενη ανάγνωση και δεν περιμένουν να σταλούν.
- Καθαρός μερικός κλείσιμο (half-close): το `shutdown` στο επίπεδο χρήστη στέλνει πρώτα `close_notify` και στη συνέχεια κλείνει την κατεύθυνση εγγραφής στο κάτω επίπεδο. Μετά το κλείσιμο από την απέναντι πλευρά, η ανάγνωση επιστρέφει 0· σε τριμμένο δεδομένο αναφέρεται `UnexpectedEof`.
- Απαλλαγή στον πυρήνα: υπό το χαρακτηριστικό `ktls`, το `AsKtlsFd` που μεταδίδεται αναφέρει το `ktls_supported()` και τον απλό περιγραφέα· όταν η χειραψία ολοκληρωθεί και δεν υπάρχουν υπόλοιπα δεδομένα, τα κλειδιά παραδίδονται στο `install_ktls` του προγράμματος οδήγησης, το οποίο εγκαθιστά το kTLS. Αν η μεταφορά ή ο πυρήνας δεν το υποστηρίζουν, η λειτουργία παραμένει ομαλά στη λειτουργική κατάσταση του χρήστη. Αυτό το crate δεν εξαρτάται άμεσα από το `hio_linux_sys`.
- Διαπερατότητα και μηδενική σύζευξη: το `TlsStream` προωθεί το `AsDriverSock`, ενώ το `hio_fs::send_file` μπορεί να γράφει απευθείας στο ρεύμα TLS· αυτό το crate δεν συνδέεται άμεσα με το χαρακτηριστικό ανίχνευσης αδράνειας και μαζικής επεξεργασίας. Ο καλών μπορεί, κατά την αδράνεια, να ανακτά μέσω των `into_parts` / `from_parts` το υποκείμενο `TcpStream` και το `TlsState` και να τα αναθέσει στο `hio_tcp::idle::IdleTcpSet` για διαχείριση.
- Διαπραγμάτευση ALPN: το `alpn_protocol` επιστρέφει το επιλεγμένο πρωτόκολλο εφαρμογής κατά τη χειραψία· τα συνηθισμένα πρωτόκολλα και τα προσαρμοσμένα πρωτόκολλα μήκους έως 14 χαρακτήρων αποθηκεύονται ενσωματωμένα σε 16 byte, ενώ τα υπερβολικά μακριά πρωτόκολλα επιστρέφονται αυτόματα σε αποθηκευτικό χώρο τύπου «λεπτού κουτιού». Τα `TlsStream`, `TlsSplit` και `TlsState` παραμένουν πλήρη ακόμη και μετά την απαλλαγή στον πυρήνα.
- Ακεραιότητα σφαλμάτων: η `TlsError::Io` φέρει απευθείας το `hio_trait::IoError`· ο τύπος και ο αρχικός κωδικός του υποκείμενου σφάλματος δεν χάνονται κατά τον αντιστοιχισμό στο `io::Error`, και ο μετασχηματισμός δεν πραγματοποιεί κατανομή μνήμης.
- Πλήρως διπλής κατεύθυνσης διαχωρισμός: το `into_split_with` χωρίζει τη σύνδεση σε `TlsReadHalf` και `TlsWriteHalf` σύμφωνα με το κλείσιμο που παρέχει ο καλών· αμφότερα αναφέρονται στο `TlsSplit<R, W>`, μοιράζονται την ίδια κατάσταση TLS και διαθέτουν από μία πύλη μονής πυρήνας για κάθε κατεύθυνση, ώστε η ανάγνωση και η εγγραφή να προχωρούν ταυτόχρονα. Το `TlsSplit` παρέχει τα `is_ktls_offloaded`, `user_tls_size` και `alpn_protocol`.

## Σημασιολογία μετά τη μεταφόρτωση στον πυρήνα

Μετά τη μεταβίβαση της προστασίας εγγραφών στον πυρήνα, το επίπεδο χρήστη δεν εξετάζει πλέον καμία εγγραφή TLS, με αποτέλεσμα τρεις διαφορές:

- Η διαδρομή Linux kTLS αναγνωρίζει και καταναλώνει το 2-byte συναγερμό TLS `close_notify`, μετατρέποντας καθαρά το `EIO` που προκαλείται από την κανονική κλείσιμο του απομακρυσμένου άκρου σε EOF `Ok(0)`, ενώ διατηρεί τους υπόλοιπους πραγματικούς κωδικούς `EIO`. Τα υπόλοιπα μη επεξεργασμένα καταγραφικά ελέγχου (όπως το `NewSessionTicket` του TLS 1.3) εξακολουθούν να εκτίθενται μέσω `EIO`. Αν ο εξυπηρετητής μετά την απαλλαγή διαπιστώσει ότι το απομακρυσμένο άκρο διαβάζει με συνηθισμένα `recv`/`read`, πρέπει να ορίσει το `send_tls13_tickets = 0`.
- Ο πυρήνας δεν μπορεί να στείλει ενεργά `close_notify`. Το `shutdown` μετά τη μεταφόρτωση εκτελεί μόνο μερικό κλείσιμο TCP (TCP half-close).
- Οι ενημερώσεις κλειδιού και η προσωρινή αποθήκευση εισιτηρίων συνεδρίας απελευθερώνονται μαζί με τη μηχανή καταστάσεων της λειτουργικής κατάστασης του χρήστη. Ο πυρήνας αποκρυπτογραφεί τις καταγραφές· οι `KeyUpdate` και `NewSessionTicket` δεν επιστρέφουν στη λειτουργική κατάσταση του χρήστη, ενώ το kTLS δεν διαθέτει διεπαφή για την εγκατάσταση νέων κλειδιών. Επομένως, η σύνδεση μετά την απαλλαγή δεν ακολουθεί τις `KeyUpdate` ούτε παρακολουθεί το όριο εμπιστευτικότητας των συνόλων κρυπτογράφησης· οι μακροχρόνιες συνδέσεις πρέπει να επανασυνδέονται μόνες τους πριν φτάσουν σε αυτό το όριο ή να παραμένουν στο TLS της λειτουργικής κατάστασης του χρήστη.

## Διάταξη αρχείων

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` και `KtlsState`. Τα αρχεία είναι χωρισμένα ανά αρμοδιότητα σε `connector.rs` (σημεία εισόδου για πελάτη και εξυπηρετητή), `state.rs` (μηχανή καταστάσεων και παράθυρο καταγραφών), `record/` (κρυπτογράφηση και αποκρυπτογράφηση καταγραφών: `mod.rs` για κατανομή, `decrypt.rs` για αποκρυπτογράφηση, `encrypt.rs` για κρυπτογράφηση), `drive.rs` (οδηγός μεταφοράς), `rw.rs` (μεταφορά ανάγνωσης και εγγραφής), `handshake.rs` (χειραψία, ανανέωση και κλείσιμο), `split.rs` (`TlsSplit` και τα δύο ημίμέρη ανάγνωσης και εγγραφής), `sni.rs` (σταδιακή ανίχνευση SNI στο ClientHello και αναλυτής φέτας), `ktls.rs` (απαλλαγή στον πυρήνα), `idle.rs` (σημεία εισόδου για `TlsState` και αποσύνδεση/επανασύνδεση).
- `src/ktls.rs`: καθαρή μετατροπή σε Rust του κλειδιού κίνησης σε `KtlsKey`· η ανίχνευση απαλλαγής και η εγκατάσταση στο socket ανήκουν στη σύμβαση μεταφοράς `AsKtlsFd`, και αυτό το crate δεν ονομάζει πακέτα πλατφόρμας.
- `src/error.rs`: το `TlsError` και ο αντιστοιχισμός του στο `io::Error`· η παραλλαγή `Io` διατηρεί αυτούσια το `hio_trait::IoError`.
- `examples/tls_echo.rs`: πλήρης επίδειξη χειραψίας, ανάκρουσης και κλεισίματος· το `examples/sni_resolver.rs` επιδεικνύει χειραψία με διαμόρφωση που παρέχεται μέσω κλήσης επιστροφής ανάλυσης SNI.

## Χρήση και διεπαφές

Ο πελάτης χρησιμοποιεί το `TlsConnector::connect`, ενώ ο εξυπηρετητής το `TlsAcceptor::accept`. Και οι δύο δέχονται οποιοδήποτε ρεύμα που υλοποιεί το `TlsIo` και μπορούν να αντιγραφούν· το `Rc<BufPool>` που παρέχεται κατά τη δημιουργία διαθέτει ένα παράθυρο για κάθε ρεύμα και μοιράζεται το ίδιο σύστημα ανάκτησης κάθε 1 Hz με τον κύριο αποθηκευτικό χώρο.

Σε συνηθισμένη κατασκευή, το `TlsIo` ισοδυναμεί με `AsyncReadRentVec + AsyncWriteRentVec`· σε Linux και με ενεργοποιημένο το `ktls`, απαιτείται επίσης το `AsKtlsFd`. Το `TlsStream::get_ref` δανείζεται το υποκείμενο μέσο μεταφοράς.

Όταν το πιστοποιητικό διαφέρει ανά SNI, χρησιμοποιήστε το `TlsAcceptor::accept_with_resolver`. Διαβάζει το πρώτο ClientHello σε έναν πολωμένο μπλοκ, περιμένει την απόκριση ανάλυσης με το όνομα κεντρικού υπολογιστή που παρέχει ο πελάτης και στη συνέχεια παραδίδει το ίδιο μπλοκ στη χειραψία, ώστε να μην επαναλαμβάνεται η ανάγνωση κρυπτοκειμένου. Όταν η απόκριση επιστρέφει `None`, η σύνδεση τερματίζεται με `TlsError::NoCertificate`.

Το παρακάτω παράδειγμα αντιστοιχεί στο `examples/sni_resolver.rs`:

```rust
//! Ανάλυση διαμόρφωσης διακομιστή από το SNI μιας προσομοιωμένης σύνδεσης TLS.
//!
//! Το πιστοποιητικό δημιουργείται εντός της διεργασίας, η απόκριση ανάλυσης βλέπει το όνομα κεντρικού υπολογιστή του πελάτη, ο διακομιστής διαβάζει ένα φορτίο και
//! κλείνει τη σύνδεση. Όλη η διαδικασία εκτελείται σε ντετερμινιστικό υποκείμενο μνήμης.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// Το όνομα διακομιστή που φέρει το αυτουπογεγραμμένο πιστοποιητικό.
const SERVER_NAME: &str = "tenant.example.com";

/// Τα byte που στέλνει ο πελάτης.
const PAYLOAD: &[u8] = b"ping";

/// Δημιουργία διαμορφώσεων πελάτη και διακομιστή για το ίδιο αυτουπογεγραμμένο πιστοποιητικό.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let client_pool = Rc::clone(&pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = TlsAcceptor::accept_with_resolver(&pool, stream, async |sni| {
        assert_eq!(sni, Some(SERVER_NAME), "the client presented a host name");
        Some(server_cfg.clone())
      })
      .await?;
      let (res, _payload) = tls.read_exact(vec![0u8; PAYLOAD.len()]).await;
      res?;
      println!("resolved {SERVER_NAME} from SNI");
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(())
    });

    let stream = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
      .connect(addr)
      .await?;
    let mut tls = TlsConnector::new(client_cfg, client_pool)
      .connect(SERVER_NAME, stream)
      .await?;
    let (res, _sent) = tls.write_all(PAYLOAD.to_vec()).await;
    res?;
    tls.shutdown().await?;
    server.await??;
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

Το `parse_client_hello_sni` εκθέτει τον ίδιο αναλυτή φέτας, ώστε να επαναχρησιμοποιηθεί από τη ροή `CRYPTO` του QUIC: δέχεται το σώμα χειραψίας του ClientHello (χωρίς το byte τύπου και τα τρία byte μήκους) και διαβάζει το πρώτο όνομα DNS.

Η στρατηγική προσωρινής αποθήκευσης υπεύθυνη ο καλώντας, το [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) παρέχει πάνω από αυτό το hook προσωρινή αποθήκευση πιστοποιητικών για έναν πυρήνα.

Για να ενεργοποιηθεί η μεταφόρτωση στον πυρήνα, πρώτα ενεργοποιήστε την εξαγωγή κλειδιών (secret extraction) και στη συνέχεια ενεργοποιήστε το χαρακτηριστικό `ktls` στη δομή Linux:

```rust
use std::sync::Arc;

use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
  rustls_graviola_quic::default_provider(),
))
.with_safe_default_protocol_versions()
.expect("safe protocol versions")
.with_root_certificates(root_store)
.with_no_client_auth();
cfg.enable_secret_extraction();
```

## Κατάσταση απελευθέρωσης από τον πυρήνα

Το `TlsStream::ktls_state()` δείχνει σε ποιο στάδιο έχει φτάσει αυτή η σύνδεση, ενώ το `is_ktls_offloaded()` ισοδυναμεί με `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: η σύνδεση εξακολουθεί να χρησιμοποιεί TLS σε επίπεδο χρήστη — η κατασκευή δεν περιλαμβάνει το `ktls`, η μεταφορά δεν μπορεί να αποκτήσει ακατέργαστο διακριτικό, ο πυρήνας δεν διαθέτει το mod `tls` ή η μηχανή κατάστασης επιπέδου χρήστη εξακολουθεί να συγκρατεί μη εκκαθαρισμένα αρχεία·
- `CipherUnsupported`: το συμφωνημένο σύνολο κρυπτογράφησης δεν διαθέτει μορφή αρχείου στον πυρήνα· ακόμη κι αν ο πυρήνας μπορεί να απελευθερώσει άλλα σύνολα, η σύνδεση παραμένει σε επίπεδο χρήστη·
- `Offloaded`: ο πυρήνας έχει αναλάβει την προστασία των αρχείων και η μηχανή κατάστασης επιπέδου χρήστη έχει απελευθερωθεί·
- `Failed`: η παράδοση των κλειδιών έχει ήδη αφαιρέσει τη μηχανή κατάστασης επιπέδου χρήστη αλλά η εγκατάσταση απέτυχε· από εδώ και πέρα η σύνδεση αναφέρει σφάλμα `ConnectionAborted`.

Το `hio_trait::Cap::ktls` περιγράφει «διαθέσιμο κατά τη μεταγλώττιση και την ανίχνευση», ενώ το `KtlsState` περιγράφει «σε ποιο στάδιο έχει φτάσει πραγματικά αυτή η ροή»· τα δύο δεν πρέπει να συγχέονται. Το `USER_TLS_SIZE` είναι το ανώτατο όριο byte για τη μηχανή κατάστασης σύνδεσης επιπέδου χρήστη, ενώ το `user_tls_size` επιστρέφει την τρέχουσα καταναλισκόμενη μνήμη της ροής· μετά την απελευθέρωση είναι 0.

Τα `ktls_version`, `ktls_cipher`, `ktls_key_of_secret` και `ktls_key_of_raw` εκθέτουν τη μετατροπή της έκδοσης rustls, του συνόλου κρυπτογράφησης και των κλειδιών κίνησης στις αντιπροσωπεύσεις kTLS· χρησιμοποιούνται μόνο κατά τη δημιουργία των παραμέτρων εγκατάστασης στην πλευρά του προωθητή.

Μετά τη ρύθμιση `alpn_protocols` στις ρυθμίσεις rustls, μόλις ολοκληρωθεί η χειραψία μπορείτε να ερευνήστε το αποτέλεσμα διαπραγμάτευσης:

```rust
let proto = tls.alpn_protocol();
```

## Διαίρεση ανάγνωσης/εγγραφής

Μετά την ολοκλήρωση της χειραψίας, το `TlsStream` μπορεί να διασπαστεί σε δύο μισά, ώστε ανάγνωση και εγγραφή να προοδεύουν ανεξάρτητα:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Το `into_split_with` αποδέχεται μόνο ένα `FnOnce(S) -> (R, W)`, οπότε το επίπεδο TLS δεν εξαρτάται από συγκεκριμένο τύπο socket. Οποιοδήποτε κλείσιμο (closure) που μπορεί να διαχωρίσει τη μεταφορά είναι αποδεκτό.

Τα δύο μισά μοιράζονται την κατάσταση TLS και μονοπύρηνους φράκτες και στις δύο κατευθύνσεις: η ανάγνωση κρυπτογράφηματος καταλαμβάνει μόνο τον φράκτη ανάγνωσης, η αποστολή εγγραφών μόνο τον φράκτη εγγραφής, και ενώ το ένα μισό περιμένει το δίκτυο, το άλλο μπορεί ακόμα να στείλει. Κάθε μισό παρέχει `is_ktls_offloaded`, `user_tls_size` και `alpn_protocol`. Μετά τη διάσπαση, το ALPN απαντάται από προσωρινή αποθήκη ενός byte. Πρωτόκολλα εκτός `h2` και `http/1.1` αναφέρονται μόνο από το `TlsStream` πριν τη διάσπαση.

Το παρακάτω πλήρες και εκτελέσιμο παράδειγμα αντιστοιχεί στο `examples/tls_echo.rs`:

```rust
//! Ανταπόδοση ενός φορτίου μέσω ακροατή TLS και πελάτη TLS.
//!
//! Το πρόγραμμα εκτελείται σε ντετερμινιστικό υποκείμενο μνήμης: το πιστοποιητικό δημιουργείται εντός της διεργασίας και η χειραψία και στις δύο πλευρές προωθείται από έναν εκτελεστή
//! με polling· κατά συνέπεια, το εκτυπωμένο μήκος του φορτίου είναι ίδιο σε όλες τις πλατφόρμες.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// Το όνομα διακομιστή που φέρει το αυτουπογεγραμμένο πιστοποιητικό.
const SERVER_NAME: &str = "localhost";

/// Ο αριθμός των byte που στέλνει ο πελάτης και αναμένει να λάβει πίσω.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Δημιουργία διαμορφώσεων πελάτη και διακομιστή για το ίδιο αυτουπογεγραμμένο πιστοποιητικό.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let acceptor = TlsAcceptor::new(server_cfg, pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // Ο διακομιστής δέχεται μία σύνδεση, διαβάζει ένα φορτίο και το ανταποδίδει αυτούσιο.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Ο πελάτης κλείνει πρώτος· μέχρι τότε τα ανταποδιδόμενα δεδομένα παραμένουν αναγνώσιμα.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(PAYLOAD_LEN)
    });

    let bound = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true));
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // Η ειδοποίηση κλεισίματος του πελάτη τερματίζει την ανάγνωση του διακομιστή, ο οποίος, πριν από το κλείσιμο της μεταφοράς,
    // στέλνει τη δική του ειδοποίηση κλεισίματος.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Λεπτομερή στοιχεία αξιολόγησης επιδόσεων

${ ./bench/detail.md }
