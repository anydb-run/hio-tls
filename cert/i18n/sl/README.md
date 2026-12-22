[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angleščina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Preproščena kitajščina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Hiojevo enojedrno dinamično predpomnjenje certifikatov.

TLS poslušalec ali končna točka QUIC po imenu gostitelja iz predpomnilnika pridobi strežniško konfiguracijo. Hladno ime gostitelja sproži samo eno nalaganje, ki ga dokonča `CertLoader` iz [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); sočasni zahtevki za isto ime gostitelja si to nalaganje delita, certifikat z divjo masko pa z eno kopijo nadomesti vse svoje enoravnske poddomene.

Predpomnilnik ne hrani primitivov med jedri: stanje je shranjeno v `Rc`, `RefCell` in `Cell`. Samo skupna konfiguracija, ki jo zahteva konstruktor rustls, uporablja `Arc`.

## Ključne značilnosti

- Nalaganje SNI po potrebi: nalaga se prek asinhrona vmesnika `CertLoader` iz `hio_cert_trait`. Certifikat se analizira samo enkrat, zasebni ključ se z graviola ponudnikom ujema z listnim certifikatom, vsak zapis pa hkrati ohrani ločeni strežniški konfiguraciji za TCP in QUIC.
- Zaščita pred sočasnim prebojem: pri sočasnih manjkanjih za isto gostiteljsko ime se izvede le eno nalaganje. Za vsak gostitelj se uporabi en `Notify`, ki prebudi vse čakajoče; tabela tekočih nalaganj ima omejitev, ob sprostitvi mesta se prebudi vsa čakajoča zahtevka, posamezno nalaganje pa ima omejitev časa.
- Ločeno negativno predpomnjenje: absenca certifikata in certifikati, ki so ob nalaganju že potekli, se predpomnijo za eno minuto; trenutne napake nalagalnika imajo krajši odmik, metoda `remove` pa se nikoli ne kliče.
- Privzeta odstranitev S3-FIFO: novi zapisi vstopijo v majhno vrsto, ponovno uporabljeni zapisi se povzdignejo v glavno vrsto, zgolj skeniranje pa glavne vrste ne onesnaži; na voljo je tudi LRU, `max_cert_cnt` pa omejuje število zapisov za gostitelje.
- Potek poteka po dveh poteh: zadetek, ki je že po datumu `not_after`, se odstrani, nalagalnik se obvesti in certifikat znova naloži; če je tudi ponovno naloženi certifikat potekel, se nalagalnik znova obvesti in certifikat zapiše v negativno predpomnjenje. Vsako jedro ima eno skenirajočo gorilko, ki odstranjuje zapise, ki bodo potekli v naslednjem dnevu, obvešča o že poteklih certifikatih ter čisti proste zapise in negativno predpomnjenje.
- Certifikat z divjo masko zajema vse enoravnske poddomene, vrhunska domena pa se analizira ločeno; certifikat privzetega obsega odgovarja poljubnemu gostitelju, vključno s klienti, ki niso poslali SNI-ja.
- `resolve_tcp` in `resolve_quic` skupaj uporabljata isti vnos, a vrneta konfiguracijo z lastnima seznamoma ALPN; preden drugi jedra objavijo obnovljene certifikate, lahko z `invalidate` odvržete gostiteljsko ime, njegov negativen odgovor in skupni privzeti vnos. Privzeti vnos služi vsem gostiteljskim imenom, zato bodo tudi druga gostiteljska imena, ki so nanj odvisna, ob naslednji resoluciji znova naložila.
- Obdobje veljavnosti listnega certifikata analizira čisto rustov bralnik DER, ki podpira `UTCTime` in `GeneralizedTime` iz RFC 5280; prstni odtis listnega certifikata se izračuna s SHA-256 iz graviola.
- Neposredno preberite grobo zrnato stensko uro, ki jo predpomni trenutni izvajalec `hio`, prek `ExecClock` (če runtime ni na voljo, se povrne na sistemsko uro), da se izognete pogostim sistemskim klicem na poteh izmenjave roka in skeniranja.
- Objavite podmodul `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) in podmodul `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), da jih lahko spodnji nivoi ponovno uporabijo za pariranje potrdil, konfiguracijo strežnika kTLS ter verifikacijo zaupanja na strani odjemalca prek `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfiguracija

Začetna politika v `CertStoreCfg::new`:

- Privzeto se uporablja `EvictPolicy::S3Fifo`.
- Zapisi z natančnimi imeni in imeni z divjo masko imajo omejeno število, življenjska doba prostih zapisov pa je privzeto izklopljena.
- Število tekočih nalaganj je omejeno, vsako nalaganje pa ima časovno omej.
- Negativni odgovori imajo življenjsko dobo; trenutne napake imajo krajšo življenjsko dobo, oba tipa pa imajo ločeno omejeno število.
- Kako dolgo pred potekom skeniranje odstrani zapise in koliko znaša interval med skeniranjem v ozadju.
- Seznama ALPN za TCP in QUIC sta privzeto prazna in ju je treba izrecno nastaviti.

## Uporaba

Naslednji primer ustreza `examples/static_cert.rs`.

```rust
//! S predpomnilnikom zagotovi isti testni certifikat za TCP in QUIC.
//!
//! Privzeti obseg odgovarja tako poimenovanim gostiteljem kot klientom, ki niso poslali SNI-ja,
//! Predpomnilnik z enim nalaganjem ustvari ločeni strežniški konfiguraciji za TCP in QUIC z ustreznima seznamoma ALPN.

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
