[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglais](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Chinois simplifié](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Contrat de chargement des certificats entre le cache dynamique de certificats et le stockage sous-jacent.

Ce crate définit ce que le cache demande au stockage, ainsi que ce qu'il renvoie lorsqu'un enregistrement de certificat expire. Il ne dépend que de la bibliothèque standard ; les adaptateurs pour bases de données, Redis, S3 ou ACME peuvent implémenter ce contrat sans introduire de pile TLS ni de runtime hio.

## Types

- `CertBundle` contient la chaîne de certificats encodée et la clé privée, et peut être construit à partir de texte PEM ou d'un certificat DER par élément ; `with_scope` déclare les noms d'hôte couverts par le certificat.
- `CertScope` : `Exact` désigne l'hôte exact de la requête, `Wildcard` désigne tous les sous-domaines de premier niveau sous le domaine générique déduit de la requête, et `Default` désigne n'importe quel hôte, y compris les clients n'ayant pas envoyé de SNI.
- `ExpiredCert` renvoie l'hôte ayant chargé le certificat expiré, l'instant `not_after` et le résumé SHA-256 du certificat feuille au format DER ; le stockage peut alors effectuer une suppression conditionnée, sans risquer de supprimer à tort un nouveau certificat fraîchement renouvelé par un autre cœur.
- `CertLoader` charge les certificats en fonction d'un hôte optionnel et supprime les certificats expirés ; les deux méthodes renvoient des futures natifs sans contrainte `Send`, cohérent avec un runtime thread par cœur.

Un résultat vide est une réponse négative explicite, mise en cache brièvement ; les erreurs sont des échecs transitoires, qui font l'objet de nouvelles tentatives plus tôt.

## Utilisation

L'exemple ci-dessous correspond à `examples/file_loader.rs`.

```rust
//! Charge un certificat et une clé privée depuis un répertoire nommé d'après l'hôte.
//!
//! L'adaptateur illustre les deux appels que le stockage doit implémenter : en cas de défaut de cache, lire `<host>.crt` et
//! `<host>.key` ; lorsque le certificat en cache expire, supprimer ces deux fichiers. Les futures ici n'ont pas besoin
//! de runtime pour s'achever ; l'exemple les exécute au moyen d'une boucle de sondage minimale.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Stockage de certificats par répertoire, indexé par nom d'hôte.
struct FileLoader {
  /// Répertoire racine contenant les fichiers PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// Utilise `dir` comme répertoire racine des certificats.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// Chemin du fichier correspondant à l'hôte `host` et à l'extension.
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
    // Si le fichier n'existe plus, la suppression est considérée comme terminée ; les autres erreurs sont laissées au cache.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Si le fichier n'existe plus, la suppression est considérée comme terminée.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Exécute un future immédiatement prêt jusqu'à son achèvement.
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
  // Si l'hôte n'existe pas dans le répertoire, le chargement renvoie `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Le rapport d'expiration supprime le certificat et la clé privée chargés pour cet hôte dans le cache.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
