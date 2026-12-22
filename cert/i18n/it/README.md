[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Inglese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Cinese semplificato](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Cache dinamica dei certificati single-core di hio.

I listener TLS o gli endpoint QUIC richiedono alla cache la configurazione del server in base al nome host. Un nome host freddo attiva un solo caricamento, eseguito tramite `CertLoader` di [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); le richieste concorrenti per lo stesso nome host condividono questo caricamento, mentre un certificato wildcard copre con una sola copia tutti i suoi sottodomini di primo livello.

La cache non detiene primitive cross-core: lo stato risiede in `Rc`, `RefCell` e `Cell`. Solo la configurazione condivisa richiesta dal costruttore di rustls usa `Arc`.

## Caratteristiche principali

- Caricamento SNI on demand: avviene tramite il contratto asincrono `CertLoader` di `hio_cert_trait`. Il certificato viene analizzato una sola volta, la chiave privata viene abbinata al certificato foglia dal provider graviola, e ogni voce conserva sia la configurazione server TCP sia quella QUIC.
- Protezione da picchi di concorrenza: per lo stesso hostname, le richieste concorrenti che non trovano una risposta memorizzata eseguono il caricamento una sola volta. Per ogni host, un `Notify` risveglia tutti i processi in attesa; la tabella dei caricamenti in corso ha un limite massimo e, al rilascio degli slot, vengono risvegliate tutte le richieste in coda. Ogni caricamento è soggetto a timeout.
- Cache negativa separata: l'assenza di certificato e il caso "scaduto al momento del caricamento" vengono memorizzati per un minuto; gli errori transitori del loader usano un backoff più breve e non viene mai chiamato `remove`.
- Espulsione S3-FIFO predefinita: le nuove voci entrano nella coda piccola, le voci riutilizzate vengono promosse alla coda principale e una scansione pura non inquina la coda principale; è anche possibile scegliere LRU, con `max_cert_cnt` che limita il numero di voci host.
- La scadenza ha due percorsi: quando si incontra una voce con `not_after` superato, la si rimuove, si segnala al loader e si ricarica una volta; se anche il ricaricamento restituisce un certificato scaduto, si segnala di nuovo e si scrive nella cache negativa. Una coroutine di scansione per core si occupa di eliminare le voci che scadranno entro un giorno, segnalare i certificati già scaduti e ripulire le voci inattive e la cache negativa.
- Un certificato wildcard copre tutti i sottodomini di primo livello, mentre il dominio di primo livello viene risolto separatamente; il certificato con ambito predefinito risponde a qualsiasi host, compresi i client che non inviano SNI.
- `resolve_tcp` e `resolve_quic` condividono la stessa voce, ma restituiscono configurazioni con le rispettive liste ALPN; prima che altri core pubblichino i certificati rinnovati, è possibile utilizzare `invalidate` per scartare tale host, le sue risposte negative e la voce predefinita condivisa. La voce predefinita serve tutti i host, pertanto anche gli altri host che ne dipendono la ricaricheranno alla successiva risoluzione.
- La validità del certificato foglia viene analizzata da un lettore DER interamente in Rust, che supporta `UTCTime` e `GeneralizedTime` di RFC 5280; l'impronta del certificato foglia usa SHA-256 di graviola.
- Lettura diretta dell'orologio a grana grossa (wall clock) attualmente in cache nell'esecutore `hio`, tramite `ExecClock` (in assenza di runtime, si fa riferimento all'orologio di sistema), per evitare frequenti chiamate di sistema nei percorsi di handshake e scansione.
- Esposizione dei sottomoduli pubblici `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) e `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), destinati al riutilizzo a valle per la risoluzione dei certificati, la configurazione del server kTLS e la verifica della fiducia del client tramite `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Configurazione

Politica iniziale di `CertStoreCfg::new`:

- Per impostazione predefinita usa `EvictPolicy::S3Fifo`.
- Le voci esatte e quelle wildcard hanno un limite di quantità; per impostazione predefinita la durata di inattività non è abilitata.
- I caricamenti in corso hanno un limite di quantità e ogni singolo caricamento ha un timeout.
- Le risposte negative hanno una durata, i fallimenti istantanei usano una durata più breve e entrambi hanno un proprio limite di quantità.
- Quanto tempo prima della scadenza la scansione elimina le voci, e l'intervallo della scansione in background.
- Le liste ALPN per TCP e QUIC sono vuote per impostazione predefinita e vanno impostate esplicitamente.

## Utilizzo

L'esempio seguente corrisponde a `examples/static_cert.rs`.

```rust
//! Fornisce tramite la cache lo stesso certificato di fixture a TCP e QUIC.
//!
//! L'ambito predefinito risponde sia agli host con nome sia ai client che non inviano SNI,
//! e la cache costruisce con un solo caricamento le configurazioni server TCP e QUIC con le rispettive liste ALPN.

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
