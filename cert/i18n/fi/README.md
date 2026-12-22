[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Englanti](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Yksinkertaistettu kiina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio:n yhden ytimen dynaaminen varmenteenvälimuisti.

TLS-kuuntelija tai QUIC-päätepiste hakee välimuistista palvelinasetukset isännänimen perusteella. Uusi isännännimi aiheuttaa latauksen vain kerran, ja lataus suoritetaan [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md):n `CertLoader`:n kautta. Saman isännänimen samanaikaiset pyynnöt jakavat tämän latauksen, ja yleisnimiövarmenteella korvataan sen kaikkien yhden tason alidomainien tiedot yhdellä kopioilla.

Välimuisti ei säilytä ydinten välistä primitiiviä: tila sijaitsee `Rc`-, `RefCell`- ja `Cell`-rakenteissa. Vain rustls-rakentajan vaatimat jaetut asetukset käyttävät `Arc`-rakennetta.

## Keskeiset ominaisuudet

- SNI-lataus tarpeen mukaan: lataus tapahtuu `hio_cert_trait`:n asynkronisen `CertLoader`-rajapinnan kautta. Varmenteet käsitellään vain kerran, ja graviola-toimittaja yhdistää yksityisen avaimen lehtivarmenteeseen. Jokaisessa merkinnässä säilytetään sekä TCP- että QUIC-palvelinasetukset.
- Suojaus samanaikaisen osumattomuuden läpäisyä vastaan: samalle isännänimelle osuvat samanaikaiset osumattomuudet käsitellään lataamalla vain kerran. Kunkin isännän osalta yksi `Notify` herättää kaikki odottajat. Käynnissä olevien latausten taulukolla on enimmäismäärä, ja paikkojen vapautuessa herätetään kaikki jonossa olevat pyynnöt. Yhdellä latauksella on aikakatkaisu.
- Erillinen negatiivinen välimuisti: varmenteettomat merkinnät sekä "ladattu mutta jo vanhentunut" -merkinnät säilytetään minuutin ajan. Lataajan välittömistä virheistä seuraa lyhyempi takautumisviive, eikä `remove`-toimintoa kutsuta koskaan.
- Oletuksena käytetään S3-FIFO-poistopolitiikkaa: uudet merkinnät sijoitetaan pienempään jonoon, ja uudelleen käytettyjä merkintöjä nostetaan pääjonoon. Pelkkä tarkastelu ei saastuta pääjonoa. Vaihtoehtoisesti voidaan käyttää LRU:ta, ja `max_cert_cnt` rajoittaa isäntämerkintöjen määrää.
- Vanhenemiselle on kaksi polkua: kun löydetty merkintä on `not_after`-ajan jälkeen, se poistetaan, lataajalle ilmoitetaan ja varmenteet ladataan uudelleen. Jos uudelleenlataus tuottaa edelleen vanhentuneen varmenteen, asiasta ilmoitetaan uudelleen ja merkintä kirjoitetaan negatiiviseen välimuistiin. Jokaisella ytimellä toimii yksi tarkastelukoroutine, joka poistaa päivän kuluessa vanhenevat merkinnät, ilmoittaa jo vanhentuneista varmenteista sekä tyhjentää vapaat merkinnät ja negatiivisen välimuistin.
- Yleisnimiövarmenteet kattavat kaikki yhden tason alidomainit, ja ylin tason domain käsitellään erikseen. Oletusvaltuutuksen mukaiset varmenteet vastaavat mille tahansa isännälle, myös asiakkaille, jotka eivät lähettäneet SNI:ta.
- `resolve_tcp` ja `resolve_quic` jakavat samoja tietueita, mutta palauttavat kumpikin omat ALPN-luettelonsa mukaiset asetukset. Ennen kuin muut ytimet julkaisevat uusitut varmenteet, `invalidate`-toiminnolla voidaan hylätä kyseinen isäntä, sen kielteinen vastaus sekä jaettu oletustietue. Oletustietue palvelee kaikkia isäntiä, joten myös muut siitä riippuvat isännät lataavat sen uudelleen seuraavassa nimeentunnistuksessa.
- Lehtisertifikaatin voimassaoloaika luetaan puhtaasti Rustissa toteutetulla DER-lukijalla, joka tukee RFC 5280:n `UTCTime`- ja `GeneralizedTime`-muotoja; lehtisertifikaatin sormenjälki lasketaan graviolan SHA-256-algoritmilla.
- Lue `ExecClock`-mekanismilla suoraan nykyisen `hio`-suorittimen välimuistista karkean tarkkuuden seinäkello (jos suoritusympäristöä ei ole käytettävissä, palataan järjestelmäkelloon), jotta kättely- ja skannauspoluilla ei tarvita lukuisia järjestelmäkäytöitä.
- Julkaistut alamoduulit `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) ja `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), joiden avulla alajuoksessa voidaan uudelleenkäyttää varmentelujen käsittelyä, kTLS-palvelinasetuksia sekä `SSL_CERT_FILE`/`SSL_CERT_DIR`-asiakaspuolen luottamuksenvalidointia.

## Asetukset

`CertStoreCfg::new`-funktion alustava toimintapolitiikka:

- Oletuksena käytetään `EvictPolicy::S3Fifo`-toimintapolitiikkaa.
- Täsmällisille ja yleisille verkkotunnuksille on asetettu merkintöjen enimmäismäärä, ja tyhjäkäyntiaika ei ole oletuksena käytössä.
- Kesken olevien latausten määrälle on asetettu enimmäismäärä, ja jokaiselle lataukselle määritellään aikakatkaisu.
- Kieltävillä vastauksilla on voimassaoloaika; välittömille epäonnistumisille käytetään lyhyempää voimassaoloaikaa, ja kummallakin on oma enimmäismääränsä.
- Skannaus määrittää, kuinka paljon ennen vanhentumista merkinnät poistetaan, sekä taustaskannauksen välin.
- TCP:n ja QUIC:n ALPN-listat ovat oletuksena tyhjiä, joten ne on määritettävä erikseen.

## Käyttö

Seuraava esimerkki vastaa tiedostoa `examples/static_cert.rs`.

```rust
//! Tarjoaa TCP:lle ja QUIC:lle saman kiinnityssertifikaatin välimuistin kautta.
//!
//! Oletusalue vastaa sekä nimettyjen isäntien että SNI:ta lähettämättömien asiakkaiden yhteydenottoihin,
//! Välimuisti rakentaa yhdellä latauksella TCP- ja QUIC-palvelinasetukset, joissa kummallakin on oma ALPN-listansa.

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
