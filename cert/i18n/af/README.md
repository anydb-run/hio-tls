[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engels](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Simplifiseerde Chinees](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio se enkern-dinamiese sertifikaatkas.

'n TLS-luisteraar of QUIC-einde haal die bedienerkonfigurasie vir 'n hostnaam by die kas op. 'n Koue hostnaam aktiveer slegs een laai-operasie, wat deur die `CertLoader` van [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) voltooi word; gelyktydige versoeke vir dieselfde hostnaam deel hierdie laai-operasie, terwyl 'n wildkardsertifikaat al sy enkellaag-subdomeine met een kopie oorskryf.

Die kas hou geen tussenkernprimitiewe nie: status word in `Rc`, `RefCell` en `Cell` gestoor. Slegs die gedeelde konfigurasie wat deur die rustls-konstruktuer vereis word, gebruik `Arc`.

## Kernkenmerke

- SNI-laai op aanvraag: word gelaai deur die asynchrone `CertLoader`-kontrak van `hio_cert_trait`. Die sertifikaat word slegs een keer ontleed, die private sleutel word deur die graviola-verskaffer met die eindsertifikaat gekoppel, en elke item behou sowel TCP- as QUIC-bedienerkonfigurasies.
- Beskerming teen mededingende deurslae: vir dieselfde hostnaam word slegs een laai uitgevoer vir mededingende mislukkings. Elke host het een `Notify` wat al die wagters ontwaak; die tabel vir laaie onderweg het 'n limiet, en wanneer 'n sleutel vrygestel word, word al die gevraagdes in die waglyn ontwaak. 'n Enkele laai het 'n tydperklimiet.
- Onafhanklike negatiewe kas: sertifikaatloos gevalle en gevalle waar "die sertifikaat reeds verval het by laai" word vir een minuut gekas; oombliklike laaifoute gebruik 'n korter terugtrekkingstyd en roep nooit `remove` aan nie.
- Standaard-S3-FIFO-uitskakelbeleid: nuwe items gaan na die klein ry; items wat hergebruik word, word na die hoofry bevorder, en suiwer skandering besmet nie die hoofry nie. LRU kan ook gekies word, met `max_cert_cnt` wat die aantal hostitems beperk.
- Daar is twee paaie vir verval: wanneer 'n item wat reeds ná `not_after` is getref word, word dit verwyder, die laaier word ingelig en die sertifikaat word weer gelaai; as die herlaai-operasie steeds 'n vervalde sertifikaat lewer, word die laaier weer ingelig en die item in die negatiewe kas geskryf. Een skanderingskorutien per kern is verantwoordelik om items wat binne een dag sal verval uit te skakel, reeds vervalde sertifikate terug te meld, en leë items en die negatiewe kas op te ruim.
- 'n Wildkardsertifikaat dek al die enkellaag-subdomeine, terwyl die topvlakdomein afsonderlik ontleed word; standaardomvang-sertifikaate reageer op enige host, insluitend kliënte wat geen SNI gestuur het nie.
- `resolve_tcp` en `resolve_quic` deel dieselfde stel inskrywings, maar keer elk hul eie ALPN-lys-konfigurasie terug; voordat ander kerne hernuwde sertifikate publiseer, kan `invalidate` gebruik word om dié host, sy negatiewe antwoord en die gedeelde verstekinskrywing te verwerp. Die verstekinskrywing bedien alle hosts, dus sal ander hosts wat daarvan afhanklik is, dit ook by die volgende resolusie herlaai.
- Die geldigheidsduur van die eindsertifikaat word deur 'n suiwer Rust-DER-lezer ontleed, wat RFC 5280 se `UTCTime` en `GeneralizedTime` ondersteun; die eindsertifikaat se vingerafdruk gebruik graviola se SHA-256.
- Lees direk via `ExecClock` die growwekorrel-wandklok wat tans deur die `hio`-uitvoerder se kas geheue word (indien geen runtime beskikbaar is, val dit terug na die stelselklok), om herhaalde stelseloproepings op die handskakel- en skandeerpad te vermy.
- Mak die submodules `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) en `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) openbaar, sodat afstroomkomponente sertifikaatontleding, kTLS-bedienerskonfigurasie en die kliëntevertrouenskontrole van `SSL_CERT_FILE`/`SSL_CERT_DIR` kan hergebruik.

## Konfigurasie

Die aanvanklike beleid van `CertStoreCfg::new`:

- Gebruik standaard `EvictPolicy::S3Fifo`.
- Daar is 'n limiet op die aantal presiese en wildkard-items; die leë-item-lewensduur is standaard nie ingeskakel nie.
- Daar is 'n limiet op die aantal laaie onderweg, en elke laai-operasie het 'n tydperklimiet.
- Negatiewe antwoorde het 'n lewensduur; oombliklike mislukking gebruik 'n korter lewensduur, en albei het hul eie aantalbeperking.
- Hoe vroeg voor verval die skandering items uitskakel, asook die interval van agtergrondskandering.
- Die ALPN-lyste vir TCP en QUIC is standaard leeg en moet eksplisiet ingestel word.

## Gebruik

Die volgende voorbeeld stem ooreen met `examples/static_cert.rs`.

```rust
//! Verskaf dieselfde toetsklem-sertifikaat aan TCP en QUIC deur die kas.
//!
//! Die standaardomvang reageer sowel op benoemde hosts as op kliënte wat geen SNI gestuur het nie,
//! die kas gebruik een laai-operasie om TCP- en QUIC-bedienerkonfigurasies met hul onderskeie ALPN-lyste te skep.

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
