[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Anglès](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![xinès simplificat](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

La memòria cau dinàmica de certificats mononuclei de hio.

El receptor TLS o el punt final QUIC sol·licita la configuració del servidor a la memòria cau segons el nom d'hoste. Un nom d'hoste nou només activa una càrrega, que es completa mitjançant el `CertLoader` de [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); les sol·licituds simultànies al mateix nom d'hoste comparteixen aquesta càrrega, i els certificats de domini genèric cobreixen tots els seus subdominis d'un sol nivell amb una única còpia.

La memòria cau no reté primitives entre nuclis: l'estat es guarda en `Rc`, `RefCell` i `Cell`. Només la configuració compartida que requereix el constructor de rustls utilitza `Arc`.

## Característiques principals

- Càrrega SNI sota demanda: es carrega mitjançant el contracte asíncron `CertLoader` de `hio_cert_trait`. El certificat només s'analitza una vegada, la clau privada s'associa amb el certificat fulla gràcies al proveïdor graviola i cada entrada conserva tant la configuració del servidor TCP com la QUIC.
- Protecció contra l'esfondrament concurrent: les fallades concurrents per al mateix nom d'amfitrió només executen una càrrega. Cada amfitió disposa d'un `Notify` que desperta tots els esperants; la taula de càrregues en curs té un límit màxim i, en alliberar un lloc, es desperten totes les peticions en cua; cada càrrega individual té un temps límit.
- Memòria cau negativa independent: els certificats inexistents i els «ja caducats en carregar-los» es conserven durant un minut; els errors transitoris del carregador utilitzen un retrocés més curt, i mai no es crida `remove`.
- Eliminació S3-FIFO per defecte: les entrades noves entren en una cua petita, les reutilitzades es promouen a la cua principal i els escanejos purs no contaminen la cua principal; també es pot triar LRU, i `max_cert_cnt` limita el nombre d'entrades per hoste.
- L'expiració té dos camins: quan es troba una entrada que ja ha superat `not_after`, es elimina, se'n notifica al carregador i es torna a carregar; si la nova càrrega continua donant un certificat caducat, es torna a notificar i s'escriu a la memòria cau negativa. Cada nucli disposa d'una corutina d'escaneig encarregada d'eliminar les entrades que caducaran dins d'un dia, notificar els certificats ja caducats i netejar les entrades inactives i la memòria cau negativa.
- Els certificats de domini genèric cobreixen tots els subdominis d'un sol nivell, mentre que els dominis de primer nivell s'analitzen per separat; els certificats d'àmbit per defecte responen a qualsevol hoste, inclosos els clients que no han enviat SNI.
- `resolve_tcp` i `resolve_quic` comparteixen el mateix conjunt d'entrades, però retornen configuracions amb les seves pròpies llistes ALPN; abans que altres nuclis emetin certificats renovats, es pot utilitzar `invalidate` per descartar aquest amfitió, la seva resposta negativa i l'entrada predeterminada compartida. Com que l'entrada predeterminada serveix tots els amfitions, els altres amfitions que en depenen també la tornaran a carregar en la propera resolució.
- L'interval de validesa del certificat fulla l'analitza un lector DER escrit íntegrament en Rust, compatible amb `UTCTime` i `GeneralizedTime` de l'RFC 5280; la empremta digital del certificat fulla utilitza SHA-256 de graviola.
- Mitjançant `ExecClock`, es llegeix directament el rellotge de paret de granularitat gruixuda emmagatzemat en memòria cau per l'executador `hio` actual (si no hi ha temps d'execució, es retrocedeix al rellotge del sistema), evitant així crides al sistema freqüents a les rutes de protocol de mà i d'escaneig.
- Es publiquen els submòduls `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) i `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), per permetre als consumidors avalats reutilitzar l'anàlisi de certificats, la configuració del servidor kTLS i la verificació de confiança del client per a `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Configuració

Estratègia inicial de `CertStoreCfg::new`:

- Per defecte, s'utilitza `EvictPolicy::S3Fifo`.
- Les entrades exactes i les de domini genèric tenen un límit de quantitat; per defecte, no s'activa el temps de vida en inactivitat.
- El nombre de càrregues en curs està limitat i cada càrrega individual té un temps d'espera màxim.
- Les respostes negatives tenen una vida útil; els errors transitoris utilitzen una vida útil més curta, i ambdós tipus tenen límits de quantitat propis.
- Quant abans de l'expiració s'eliminen les entrades durant l'escaneig, i l'interval entre escanejos en segon pla.
- Per defecte, les llistes ALPN de TCP i QUIC són buides i cal configurar-les explícitament.

## Ús

L'exemple següent correspon a `examples/static_cert.rs`.

```rust
//! Proporciona el mateix certificat d'assaig a TCP i QUIC mitjançant la memòria cau.
//!
//! L'àmbit per defecte respon tant a hosts nomenats com a clients que no han enviat SNI,
//! La memòria cau construeix, amb una única càrrega, les configuracions del servidor TCP i QUIC amb les seves respectives llistes ALPN.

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
