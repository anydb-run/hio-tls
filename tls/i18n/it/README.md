# hio_tls

Lo strato TLS di hio. Gestisce direttamente la macchina a stati senza buffer di [rustls](https://docs.rs/rustls) e opera su qualsiasi flusso che implementi `AsyncReadRentVec + AsyncWriteRentVec`, eliminando la necessità di buffer di ricezione e trasmissione permanenti da 16 KB per ogni connessione.

Il ciphertext, letto in un blocco del pool di buffer, viene elaborato in loco da rustls; il plaintext decriptato viene scritto direttamente nel buffer del chiamante; il blocco, una volta esaurito, viene restituito immediatamente al pool. Le connessioni keepalive inattive non occupano alcun blocco di buffer; la macchina a stati in user-space è di circa 1,2 KB.

Per impostazione predefinita questa funzionalità non è abilitata. Su Linux, dopo aver attivato `ktls`, al completamento dell'handshake le chiavi di ricezione e trasmissione vengono passate al kernel: la protezione dei record viene spostata nel socket, la memoria TLS in user space scende a 0 e trasmettitori zero-copy come `send_file` possono operare direttamente sulla connessione già crittografata. `ktls_compiled()` indica a tempo di compilazione se la build corrente supporta questa funzionalità, senza effettuare alcun rilevamento del kernel.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Macchina a stati senza buffer: la connessione mantiene solo lo stato e la tabella delle chiavi di rustls, senza un doppio buffer di record espandibile.
- Zero occupazione inattiva: la finestra del ciphertext (`rx_buf`) e il plaintext temporaneo (`PlainBuf`) sono due blocchi indipendenti allocati on-demand; quando vengono svuotati o risultano inattivi, vengono restituiti immediatamente a `BufPool` e `live_block_cnt` torna a 0; la finestra del ciphertext cresce on-demand a partire da 4 KB.
- Letture/scritture in streaming a livello di record: ogni operazione di lettura elabora un singolo record; le scritture con buffer di grandi dimensioni vengono automaticamente suddivise in più record e inviate in batch entro una singola chiamata, fino a un massimo di 64 KB. Il testo cifrato risultante dal batch viene scritto come un unico blocco di pool tramite una sola chiamata a `write_all`. Il testo in chiaro residuo proveniente da buffer di piccole dimensioni viene temporaneamente conservato in attesa della lettura successiva; anche quando la finestra di memorizzazione temporanea si riempie, i record già decifrati internamente da rustls rimangono in attesa della lettura successiva, senza passare all'attesa della trasmissione.
- Chiusura pulita in modalità half-close: il percorso user-space di `shutdown` invia prima `close_notify` e poi chiude la direzione di scrittura sottostante; dopo la chiusura del lato remoto la lettura restituisce 0, in caso di troncamento viene segnalato `UnexpectedEof`.
- Scarico al kernel: con la funzionalità `ktls` abilitata, `AsKtlsFd` riportato dal trasporto restituisce `ktls_supported()` e il descrittore nudo; una volta completato l'handshake e assente dati residui, le chiavi vengono passate a `install_ktls` del driver, che installa kTLS. Se il trasporto o il kernel non lo supportano, il sistema rimane transparentemente in user space. Questa crate non dipende direttamente da `hio_linux_sys`.
- Trasparenza e disaccoppiamento: `TlsStream` inoltra `AsDriverSock`, consentendo a `hio_fs::send_file` di scrivere direttamente sul flusso TLS; questa crate non è direttamente accoppiata alla funzionalità di ascolto in batch in condizioni di inattività. Il chiamante può, in condizioni di inattività, recuperare il `TcpStream` sottostante e lo `TlsState` tramite `into_parts` / `from_parts` e affidarli a `hio_tcp::idle::IdleTcpSet` per la gestione.
- Negoziazione ALPN: `alpn_protocol` restituisce il protocollo applicativo selezionato durante l'handshake. I protocolli comuni e quelli personalizzati fino a 14 byte vengono archiviati inline in uno spazio compatto di 16 byte; i protocolli più lunghi vengono automaticamente spostati in uno storage esterno. `TlsStream`, `TlsSplit` e `TlsState` rimangono completamente disponibili anche dopo lo scarico al kernel.
- Fedeltà degli errori: `TlsError::Io` riporta direttamente `hio_trait::IoError`. Il tipo e il codice originale dell'errore sottostante non vengono persi durante la conversione in `io::Error`, e tale conversione non comporta allocazioni.
- Divisione full-duplex: `into_split_with` divide la connessione in `TlsReadHalf` e `TlsWriteHalf` secondo una closure fornita dal chiamante. Entrambi dereferenziano a `TlsSplit<R, W>`, condividendo lo stesso stato TLS; ogni direzione dispone di un lock single-core, consentendo a lettura e scrittura di avanzare contemporaneamente. `TlsSplit` fornisce `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`.

## Semantica dopo l'offloading al kernel

Una volta delegata al kernel la protezione dei record, il user-space non analizza più alcun record TLS; ne derivano tre differenze:

- Il percorso Linux kTLS riconosce e consuma l'allarme TLS `close_notify` di 2 byte, convertendo pulitamente l'`EIO` generato dalla chiusura normale del peer in un EOF `Ok(0)`, pur conservando gli altri `EIO` autentici. Gli altri record di controllo non gestiti (come `NewSessionTicket` di TLS 1.3) vengono ancora esposti tramite `EIO`. Se, dopo lo scarico, un server riceve una lettura dal peer tramite `recv`/`read` ordinari, deve impostare `send_tls13_tickets = 0`.
- Il kernel non può emettere attivamente `close_notify`; il `shutdown` offloaded esegue solo una half-close TCP.
- KeyUpdate e la cache dei ticket di sessione vengono rilasciati insieme alla macchina a stati in user space. Il kernel decifra i record; `KeyUpdate` e `NewSessionTicket` non tornano in user space e kTLS non fornisce alcuna interfaccia per installare nuove chiavi. Pertanto una connessione scaricata non segue i `KeyUpdate` né tiene traccia del limite di segretezza delle suite crittografiche. Le connessioni a lungo termine devono essere ricostruite autonomamente prima di raggiungere tale limite, oppure rimanere in TLS user space.

## Struttura dei file

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` e `KtlsState`. I file sono suddivisi per responsabilità in `connector.rs` (punti di ingresso client e server), `state.rs` (macchina a stati e finestre di record), `record/` (crittografia e decrittografia dei record: `mod.rs` per il dispatch, `decrypt.rs` per la decrittografia, `encrypt.rs` per la crittografia), `drive.rs` (driver di trasporto), `rw.rs` (trasporto di lettura/scrittura), `handshake.rs` (handshake, refresh e chiusura), `split.rs` (`TlsSplit` e metà di lettura/scrittura), `sni.rs` (rilevamento incrementale di SNI in ClientHello e parser a slice), `ktls.rs` (scarico al kernel) e `idle.rs` (punti di ingresso per `TlsState` e smontaggio).
- `src/ktls.rs`: conversione in puro Rust delle chiavi di traffico in `KtlsKey`; il rilevamento dello scarico e l'installazione nel socket rientrano nel contratto di trasporto `AsKtlsFd`. Questa crate non nomina alcun pacchetto specifico per la piattaforma.
- `src/error.rs`: `TlsError` e la sua mappatura in `io::Error`; la variante `Io` conserva integralmente `hio_trait::IoError`.
- `examples/tls_echo.rs`: esempio completo di handshake, echo e chiusura; `examples/sni_resolver.rs`: esempio di handshake con configurazione fornita tramite callback di risoluzione SNI.

## Utilizzo e interfacce

I client utilizzano `TlsConnector::connect`, i server `TlsAcceptor::accept`. Entrambi accettano qualsiasi flusso che implementi `TlsIo` e possono essere clonati; il `Rc<BufPool>` passato durante la costruzione fornisce le finestre per ogni flusso, condividendo con il buffer principale lo stesso meccanismo di riciclo a 1 Hz.

`TlsIo` equivale a `AsyncReadRentVec + AsyncWriteRentVec` nelle build standard; su Linux, con `ktls` abilitato, richiede inoltre `AsKtlsFd`. `TlsStream::get_ref` restituisce un riferimento al trasporto sottostante.

Quando il certificato varia in base all'SNI, si utilizza `TlsAcceptor::accept_with_resolver`. Questo legge il primo ClientHello in un blocco dalla pool, attende la callback di risoluzione con il nome host fornito dal client e passa poi lo stesso blocco all'handshake, evitando una rilettura dei dati cifrati. Se la callback restituisce `None`, la connessione viene terminata con `TlsError::NoCertificate`.

L'esempio seguente corrisponde a `examples/sni_resolver.rs`:

```rust
//! Risolve la configurazione del server a partire dall'SNI di una connessione TLS simulata.
//!
//! Il certificato viene generato all'interno del processo; la callback di risoluzione può visualizzare il nome host fornito dal client e il server, dopo aver letto un payload,
//! chiude la connessione. L'intero processo si esegue su un backend a memoria deterministica.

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

/// Nome del server incluso nel certificato auto-firmato.
const SERVER_NAME: &str = "tenant.example.com";

/// Byte inviati dal client.
const PAYLOAD: &[u8] = b"ping";

/// Configura le impostazioni del client e del server per lo stesso certificato auto-firmato.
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

`parse_client_hello_sni` espone lo stesso parser a slice, riutilizzabile dal flusso `CRYPTO` di QUIC: accetta il corpo dell'handshake del ClientHello (escluso il byte del tipo e i tre byte della lunghezza) e ne estrae il primo nome DNS.

La strategia di caching è gestita dal chiamante; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) fornisce, su questo hook, una cache dei certificati single-core.

Per abilitare l'offloading al kernel, si attiva prima l'estrazione delle chiavi e poi si abilita la feature `ktls` nella build Linux:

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

## Stato di offloading del kernel

`TlsStream::ktls_state()` indica a quale punto è arrivata questa connessione; `is_ktls_offloaded()` equivale a `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: la connessione utilizza ancora TLS in user-space — la build non include `ktls`, il trasporto non fornisce un descrittore nudo, il kernel non dispone del modulo `tls`, oppure la macchina a stati in user-space ha ancora record non svuotati;
- `CipherUnsupported`: il cifrario negoziato non dispone di un formato di record supportato dal kernel; anche se il kernel può effettuare l'offloading di altri cifrari, la connessione rimane in user-space;
- `Offloaded`: il kernel ha assunto la protezione dei record e la macchina a stati in user-space è stata rilasciata;
- `Failed`: lo scambio delle chiavi ha sottratto la macchina a stati in user-space ma l'installazione è fallita; da quel momento la connessione genera un errore `ConnectionAborted`.

`hio_trait::Cap::ktls` descrive ciò che è "disponibile in fase di compilazione e rilevamento", mentre `KtlsState` descrive "a quale punto è effettivamente arrivato questo flusso": i due concetti non vanno confusi. `USER_TLS_SIZE` indica il limite massimo in byte per la macchina a stati di una connessione in user-space; `user_tls_size` restituisce lo spazio attualmente occupato dal flusso, che diventa 0 dopo l'offloading.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` e `ktls_key_of_raw` espongono la conversione tra la versione di rustls, il cifrario e le chiavi di traffico nella rappresentazione kTLS; vengono utilizzati solo durante la costruzione dei parametri di installazione lato driver.

Dopo aver impostato `alpn_protocols` nella configurazione di rustls, al termine della handshake è possibile interrogare il risultato della negoziazione:

```rust
let proto = tls.alpn_protocol();
```

## Split della lettura e scrittura

Al termine della handshake è possibile suddividere `TlsStream` in due metà, consentendo a lettura e scrittura di procedere indipendentemente:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` accetta una sola `FnOnce(S) -> (R, W)`, per cui il livello TLS non dipende dal tipo di socket specifico; è sufficiente qualsiasi closure in grado di suddividere il trasporto.

Le due metà condividono lo stato TLS e i cancelli mononucleo bidirezionali: la lettura del ciphertext occupa solo il cancello di lettura, l'invio dei record solo il cancello di scrittura; quando un lato è in attesa della rete, l'altro può comunque trasmettere. Ogni metà espone `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`. Dopo lo split, l'ALPN viene risposto da una cache di un byte; i protocolli diversi da `h2` e `http/1.1` sono segnalati solo da `TlsStream` prima dello split.

Il seguente esempio completo ed eseguibile corrisponde a `examples/tls_echo.rs`:

```rust
//! Ecosse un payload tramite un listener TLS e un client TLS.
//!
//! Il programma si esegue su un backend a memoria deterministica: il certificato viene generato all'interno del processo e l'handshake di entrambi i lati viene avanzato tramite polling da un esecutore single-core,
//! garantendo che la lunghezza del payload stampata sia identica su qualsiasi piattaforma.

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

/// Nome del server incluso nel certificato auto-firmato.
const SERVER_NAME: &str = "localhost";

/// Numero di byte inviati dal client e attesi in risposta.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Configura le impostazioni del client e del server per lo stesso certificato auto-firmato.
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
    // Il server accetta una connessione, legge un payload e lo rispedisce invariato.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Il client chiude per primo; prima di allora, i dati echeggiati rimangono leggibili.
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

    // La notifica di chiusura del client termina la lettura del server, che, prima di chiudere il trasporto,
    // invia la propria notifica di chiusura.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
