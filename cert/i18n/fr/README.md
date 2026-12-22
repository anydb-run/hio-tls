[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglais](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Chinois simplifié](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Cache de certificats dynamique monocœur de hio.

Le listener TLS ou le point de terminaison QUIC demande la configuration serveur au cache en fonction du nom d'hôte. Un nom d'hôte absent du cache ne déclenche qu'un seul chargement, effectué via le `CertLoader` de [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) ; les requêtes concurrentes pour le même nom d'hôte partagent ce chargement, et un certificat générique couvre l'ensemble de ses sous-domaines de premier niveau par une seule copie.

Le cache ne conserve aucune primitive inter-cœurs : l'état est stocké dans des `Rc`, `RefCell` et `Cell`. Seule la configuration partagée exigée par le constructeur de rustls utilise `Arc`.

## Caractéristiques principales

- Chargement SNI à la demande : effectué via le contrat asynchrone `CertLoader` de `hio_cert_trait`. Le certificat n'est analysé qu'une seule fois ; la clé privée est associée au certificat feuille par le fournisseur graviola, et chaque entrée conserve deux configurations serveur, l'une pour TCP et l'autre pour QUIC.
- Protection contre l'avalanche concurrente : pour un même nom d'hôte, les manquements simultanés ne déclenchent qu'un seul chargement. Un `Notify` par hôte réveille tous les processus en attente ; la table des chargements en cours a une capacité limitée, et la libération d'un emplacement réveille toutes les requêtes en file. Chaque chargement est soumis à un délai d'attente.
- Cache négatif indépendant : l'absence de certificat et l'« expiré dès le chargement » sont conservés pendant une minute ; les erreurs instantanées du chargeur utilisent un délai de réessai plus court et n'appellent jamais `remove`.
- Éviction S3-FIFO par défaut : les nouvelles entrées rejoignent une petite file, celles réutilisées sont promues dans la file principale, et un simple scan ne la pollue pas ; l'option LRU est également disponible, `max_cert_cnt` limitant le nombre d'entrées par nom d'hôte.
- Deux chemins pour l'expiration : si une entrée dont la date `not_after` est dépassée est trouvée, elle est supprimée, le chargeur est notifié et un nouveau chargement est effectué ; si le certificat rechargé est toujours expiré, il est à nouveau notifié et inscrit dans le cache négatif. Une coroutine de scan par cœur supprime les entrées devant expirer sous vingt-quatre heures, notifie les certificats déjà expirés, et purge les entr
- Les certificats génériques couvrent tous les sous-domaines de premier niveau, tandis que le domaine de plus haut niveau est résolu séparément ; un certificat de portée par défaut répond à tout hôte, y compris aux clients n'ayant pas envoyé de SNI.
- `resolve_tcp` et `resolve_quic` partagent la même entrée, mais renvoient la configuration de leur liste ALPN respective. Avant que d'autres cœurs ne publient des certificats renouvelés, `invalidate` permet de supprimer cet hôte, sa réponse négative et l'entrée par défaut partagée. L'entrée par défaut sert à tous les hôtes ; par conséquent, les autres hôtes qui en dépendent rechargeront également lors de la prochaine résolution.
- La date d'expiration des certificats feuilles est analysée par un lecteur DER écrit en Rust pur, prenant en charge `UTCTime` et `GeneralizedTime` de la RFC 5280 ; l'empreinte du certificat feuille utilise SHA-256 de graviola.
- Via `ExecClock`, lire directement l'horloge murale à granularité grossière mise en cache par l'exécuteur `hio` courant (repli sur l'horloge système en l'absence de runtime), afin d'éviter les appels système fréquents sur les chemins de handshake et de scan.
- Exposer les sous-modules `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) et `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), pour permettre aux modules aval de réutiliser l'analyse des certificats, la configuration du serveur kTLS et la vérification de confiance côté client via `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Configuration

Politique initiale de `CertStoreCfg::new` :

- `EvictPolicy::S3Fifo` est utilisé par défaut.
- Les entrées exactes et génériques sont soumises à un plafond de quantité ; la durée de vie à l'état d'inactivité n'est pas activée par défaut.
- Le nombre de chargements en cours est plafonné, et chaque chargement est soumis à un délai d'expiration.
- Les réponses négatives ont une durée de vie ; les échecs transitoires utilisent une durée plus courte, et les deux sont soumis à des plafonds de quantité respectifs.
- Délai avant expiration à partir duquel le balayage écarte les entrées, et intervalle des balayages en arrière-plan.
- Les listes ALPN pour TCP et QUIC sont vides par défaut et doivent être définies explicitement.

## Utilisation

L'exemple ci-dessous correspond à `examples/static_cert.rs`.

```rust
//! Fournit à TCP et QUIC le même certificat de test via le cache.
//!
//! La portée par défaut répond à la fois aux hôtes nommés et aux clients n'ayant pas envoyé de SNI,
//! Le cache construit, en un seul chargement, les configurations serveur TCP et QUIC avec leurs listes ALPN respectives.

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
