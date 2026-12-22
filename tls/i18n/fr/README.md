# hio_tls

Couche TLS de hio. Pilote directement la machine à états sans tampon de [rustls](https://docs.rs/rustls), fonctionne sur n'importe quel flux `AsyncReadRentVec + AsyncWriteRentVec`, et n'impose plus de tampons permanents d'envoi/réception de 16 Ko par connexion.

Le texte chiffré est lu dans un bloc du pool de tampons puis traité sur place par rustls ; le texte en clair déchiffré est écrit directement dans le tampon de l'appelant. Un bloc est immédiatement restitué au pool dès qu'il est entièrement consommé. Les connexions en veille avec keep-alive n'occupent aucun bloc de tampon, et la machine à états en espace utilisateur fait environ 1,2 Ko.

Cette fonctionnalité n'est pas activée par défaut. Sur Linux, une fois `ktls` activé, les clés d'envoi et de réception sont remises au noyau dès l'achèvement de la négociation : la protection des enregistrements est déplacée dans le socket, la mémoire TLS en espace utilisateur tombe à 0, et les expéditeurs sans copie comme `send_file` peuvent agir directement sur la connexion déjà chiffrée. `ktls_compiled()` indique à la compilation si la construction courante dispose de cette capacité, sans sonder le noyau.

## Évaluation des performances

${ ./bench.md }

## Caractéristiques principales

- Machine à états sans tampon : la connexion ne conserve que l'état et la table de clés de rustls, sans double tampon d'enregistrements extensible.
- Occupation nulle en veille : la fenêtre de texte chiffré (`rx_buf`) et le texte en clair mis en attente (`PlainBuf`) sont deux blocs alloués à la demande, indépendants ; chacun est immédiatement restitué au `BufPool` lorsqu'il est vidé ou en veille, `live_block_cnt` retombe à 0 ; la fenêtre de texte chiffré grandit à la demande à partir de 4 Ko.
- Lecture/écriture en flux au niveau de l'enregistrement : chaque lecture traite un seul enregistrement ; les écritures avec un grand tampon sont automatiquement divisées en plusieurs enregistrements et envoyées en lot lors d'un seul appel, jusqu'à 64 Ko. Le texte chiffré regroupé est alors écrit en tant que bloc unique du pool via un seul `write_all`. Le texte clair résiduel d'un petit tampon est conservé pour la lecture suivante ; lorsque la fenêtre de stockage temporaire est également pleine, les enregistrements déjà déchiffrés par rustls restent également en attente pour la lecture suivante, sans passer à l'attente de la transmission.
- Fermeture demi-paire propre : en espace utilisateur, `shutdown` envoie d'abord `close_notify` avant de fermer la direction d'écriture sous-jacente ; après fermeture par l'autre partie, la lecture renvoie 0, et une troncature renvoie `UnexpectedEof`.
- Délégation au noyau : sous la fonctionnalité `ktls`, le `AsKtlsFd` du transport signale `ktls_supported()` ainsi que le descripteur brut ; une fois la négociation terminée et sans données résiduelles, les clés sont remises à `install_ktls` du pilote, qui installe kTLS. Si le transport ou le noyau ne le prend pas en charge, le fonctionnement reste transparentement en espace utilisateur. Ce crate ne dépend pas directement de `hio_linux_sys`.
- Transparence et découplage total : `TlsStream` transmet `AsDriverSock`, et `hio_fs::send_file` peut s'écrire directement sur le flux TLS ; ce crate n'est pas directement couplé à la fonctionnalité d'écoute par lots en période d'inactivité. L'appelant peut, en période inactive, récupérer le `TcpStream` sous-jacent et le `TlsState` via `into_parts` / `from_parts` pour les confier à `hio_tcp::idle::IdleTcpSet`.
- Négociation ALPN : `alpn_protocol` renvoie le protocole d'application sélectionné lors de la négociation ; le stockage compact de 16 octets inclut en ligne les protocoles courants et les protocoles personnalisés de 14 octets au plus, tandis que les protocoles plus longs basculent automatiquement vers un stockage externe. `TlsStream`, `TlsSplit` et `TlsState` restent entièrement conservés même après la délégation au noyau.
- Fidélité des erreurs : `TlsError::Io` porte directement `hio_trait::IoError` ; le type d'erreur sous-jacent et le code d'origine ne sont pas perdus lors du mappage vers `io::Error`, et la conversion n'effectue aucune allocation.
- Division duplex intégrale : `into_split_with` divise la connexion en `TlsReadHalf` et `TlsWriteHalf` selon la fermeture fournie par l'appelant ; les deux se déréférencent vers `TlsSplit<R, W>`, partagent le même état TLS et disposent chacun d'un verrou monocœur, permettant à la lecture et à l'écriture d'avancer simultanément. `TlsSplit` fournit `is_ktls_offloaded`, `user_tls_size` et `alpn_protocol`.

## Sémantique après délégation au noyau

Une fois la protection des enregistrements déportée dans le noyau, l'espace utilisateur n'analyse plus aucun enregistrement TLS, d'où trois différences :

- Le chemin Linux kTLS reconnaît et consomme l'alerte TLS `close_notify` de 2 octets, ramenant proprement l'`EIO` généré par une fermeture normale du pair en un EOF `Ok(0)`, tout en conservant les autres `EIO` réels. Les autres enregistrements de contrôle non traités (tels que `NewSessionTicket` de TLS 1.3) restent exposés via `EIO`. Si, après la délégation, le serveur subit une lecture ordinaire via `recv`/`read` du pair, il doit définir `send_tls13_tickets = 0`.
- Le noyau ne peut pas émettre `close_notify` de manière proactive ; après délégation, `shutdown` ne réalise qu'une fermeture demi-paire TCP.
- Les mises à jour de clé (`KeyUpdate`) et le cache de tickets de session sont libérés avec la machine à états en espace utilisateur. Le noyau déchiffre les enregistrements ; `KeyUpdate` et `NewSessionTicket` ne reviennent donc pas en espace utilisateur, et kTLS ne dispose pas d'interface pour installer de nouvelles clés. Une connexion déléguée ne suit donc pas les `KeyUpdate` et ne suit pas non plus la limite de confidentialité des suites cryptographiques. Les connexions longues doivent être reconstruites avant d'atteindre cette limite, ou rester en TLS en espace utilisateur.

## Organisation des fichiers

- `src/stream/` : `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` et `KtlsState`. Répartis selon les responsabilités dans `connector.rs` (points d'entrée client et serveur), `state.rs` (machine à états et fenêtre d'enregistrements), `record/` (chiffrement et déchiffrement des enregistrements : `mod.rs` pour la répartition, `decrypt.rs` pour le déchiffrement, `encrypt.rs` pour le chiffrement), `drive.rs` (pilote de transport), `rw.rs` (transfert de lecture-écriture), `handshake.rs` (négociation, rafraîchissement et fermeture), `split.rs` (`TlsSplit` et demi-flux de lecture-écriture), `sni.rs` (détection incrémentielle du SNI dans le ClientHello et analyse par tranchage), `ktls.rs` (délégation au noyau) et `idle.rs` (points d'entrée pour `TlsState` et son assemblage/désassemblage).
- `src/ktls.rs` : conversion purement Rust des clés de flux vers `KtlsKey` ; la détection de la délégation et l'installation sur le socket relèvent du contrat de transport `AsKtlsFd`, et ce crate ne nomme aucun paquet spécifique à une plateforme.
- `src/error.rs` : `TlsError` et son mappage vers `io::Error` ; la variante `Io` conserve intégralement `hio_trait::IoError`.
- `examples/tls_echo.rs` : démonstration complète de la négociation, de l'écho et de la fermeture ; `examples/sni_resolver.rs` montre une négociation dont la configuration est fournie par une fonction de rappel d'analyse du SNI.

## Utilisation et interfaces

Le client utilise `TlsConnector::connect`, le serveur utilise `TlsAcceptor::accept`. Les deux acceptent tout flux implémentant `TlsIo` et peuvent être clonés ; le `Rc<BufPool>` transmis lors de la construction fournit la fenêtre de chaque flux et partage avec le tampon central le même cycle de recyclage d'1 Hz.

Dans une construction ordinaire, `TlsIo` équivaut à `AsyncReadRentVec + AsyncWriteRentVec` ; sur Linux, si `ktls` est activé, il exige également `AsKtlsFd`. `TlsStream::get_ref` emprunte le transport sous-jacent.

Lorsqu'un certificat varie en fonction du SNI, utilisez `TlsAcceptor::accept_with_resolver`. Celui-ci lit le premier ClientHello dans un bloc mis en pool, attend le rappel de résolution en utilisant le nom d'hôte fourni par le client, puis transmet le même bloc à la poignée de main, évitant ainsi toute relecture du texte chiffré. Si le rappel renvoie `None`, la connexion est terminée avec `TlsError::NoCertificate`.

L'exemple suivant correspond à `examples/sni_resolver.rs` :

```rust
//! Analyse la configuration du serveur à partir du SNI d'une connexion TLS simulée.
//!
//! Le certificat est généré au sein du processus ; le rappel de résolution peut accéder au nom d'hôte fourni par le client. Le serveur lit une charge utile avant
//! de fermer la connexion. L'ensemble du processus s'exécute sur un backend mémoire déterministe.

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

/// Nom du serveur contenu dans le certificat auto-signé.
const SERVER_NAME: &str = "tenant.example.com";

/// Octets envoyés par le client.
const PAYLOAD: &[u8] = b"ping";

/// Configuration du client et du serveur utilisant le même certificat auto-signé.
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

`parse_client_hello_sni` expose le même analyseur de tranches, réutilisable par le flux `CRYPTO` de QUIC : il reçoit le corps de poignée de main du ClientHello (sans l'octet de type ni les trois octets de longueur) et en extrait le premier nom DNS.

La stratégie de mise en cache est gérée par l'appelant ; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) fournit, au-dessus de ce hook, un cache de certificats mono-cœur.

Pour activer la délégation au noyau, d'abord activer l'extraction des clés, puis activer la fonctionnalité `ktls` dans la compilation Linux :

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

## États de décharge du noyau

`TlsStream::ktls_state()` indique à quelle étape en est cette connexion ; `is_ktls_offloaded()` équivaut à `ktls_state() == KtlsState::Offloaded` :

- `Unsupported` : le TLS est encore en mode utilisateur — la construction n'inclut pas `ktls`, le transport ne fournit pas de descripteur brut, le noyau ne charge pas le module `tls`, ou la machine à états en mode utilisateur retient encore des enregistrements non vidés ;
- `CipherUnsupported` : la suite cryptographique négociée ne dispose pas de format d'enregistrement noyau ; même si le noyau peut décharger d'autres suites, la connexion reste en mode utilisateur ;
- `Offloaded` : le noyau prend en charge la protection des enregistrements, et la machine à états en mode utilisateur a été libérée ;
- `Failed` : l'échange de clés a retiré la machine à états en mode utilisateur mais l'installation a échoué ; la connexion génère désormais une erreur `ConnectionAborted`.

`hio_trait::Cap::ktls` décrit ce qui est « disponible à la compilation et lors de la détection », tandis que `KtlsState` décrit « l'état réel atteint par ce flux » : ne confondez pas les deux. `USER_TLS_SIZE` correspond à la taille maximale en octets d'une machine à états TLS en mode utilisateur ; `user_tls_size` renvoie l'occupation actuelle de ce flux, qui est 0 après la décharge.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` et `ktls_key_of_raw` exposent la conversion de la version rustls, de la suite cryptographique et des clés de flux vers leurs représentations kTLS ; ils ne sont utilisés que lors de la construction des paramètres d'installation côté pilote.

Après avoir défini `alpn_protocols` dans la configuration rustls, le résultat de la négociation est consultable à la fin de la poignée de main :

```rust
let proto = tls.alpn_protocol();
```

## Séparation lecture/écriture

Une fois la poignée de main terminée, `TlsStream` peut être découpé en deux moitiés, permettant à la lecture et à l'écriture de progresser indépendamment :

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` n'accepte qu'un `FnOnce(S) -> (R, W)` ; la couche TLS ne dépend donc d'aucun type de socket concret, n'importe quel closure capable de séparer le transport convient.

Les deux moitiés partagent l'état TLS et les verrous mono-cœur des deux directions : la lecture du texte chiffré n'occupe que le verrou de lecture, l'envoi d'un enregistrement n'occupe que le verrou d'écriture ; si un côté attend le réseau, l'autre peut toujours envoyer. Chaque moitié expose `is_ktls_offloaded`, `user_tls_size` et `alpn_protocol`. Après séparation, le résultat ALPN est fourni par un octet de cache ; les protocoles autres que `h2` et `http/1.1` ne sont signalés que par `TlsStream` avant la séparation.

L'exemple complet et exécutable ci-dessous correspond à `examples/tls_echo.rs` :

```rust
//! Écho d'une charge utile via un écouteur TLS et un client TLS.
//!
//! Le programme s'exécute sur un backend mémoire déterministe : le certificat est généré au sein du processus, et les poignées de main des deux côtés sont
//! avancées par un exécuteur mono-cœur en sondage ; la longueur de charge utile affichée est donc identique sur toutes les plateformes.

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

/// Nom du serveur contenu dans le certificat auto-signé.
const SERVER_NAME: &str = "localhost";

/// Nombre d'octets envoyés par le client et attendus en retour.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Configuration du client et du serveur utilisant le même certificat auto-signé.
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
    // Le serveur accepte une connexion, lit une charge utile et la renvoie telle quelle.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Le client se ferme en premier ; les données écho restent toutefois lisibles jusqu'à ce moment.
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

    // La notification de fermeture du client met fin à la lecture côté serveur ; le serveur envoie alors
    // sa propre notification de fermeture avant de terminer le transport.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Détails de l'évaluation des performances

${ ./bench/detail.md }
