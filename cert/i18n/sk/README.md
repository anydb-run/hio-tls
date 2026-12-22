[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angličtina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Jednoduša čínština](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Dynamická vyrovnávacia pamäť certifikátov na jednom jadre pre hio.

TLS listener alebo QUIC endpoint si podľa názvu hostiteľa vyžiadajú z vyrovnávacej pamäte konfiguráciu servera. Nový názov hostiteľa spustí načítanie iba raz; načítanie sa uskutoční pomocou `CertLoader` z [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md). Súbežné požiadavky na rovnaký názov hostiteľa zdieľajú toto načítanie, pričom certifikát so zástupným znakom pre doménu prepíše jedinú kópiu pre všetky svoje jednovrstvové subdomény.

Vyrovnávacia pamäť neuchováva medzijadrové primitívy: stav je uložený v `Rc`, `RefCell` a `Cell`. Iba zdieľaná konfigurácia požadovaná konštruktorom rustls používa `Arc`.

## Hlavné vlastnosti

- Načítavanie SNI na požiadanie: načítava sa prostredníctvom asynchrónnej zmluvy `CertLoader` z `hio_cert_trait`. Certifikát sa analyzuje iba raz; súkromný kľúč sa prostredníctvom poskytovateľa graviola spáruje s koncovým certifikátom. Každý záznam súčasne uchováva konfiguráciu servera pre TCP aj QUIC.
- Ochrana pred súbežným prepadom: súbežné zmeškané dopyty na rovnaké meno hostiteľa spustia načítanie iba raz. Každý hostiteľ má jeden `Notify`, ktorý prebudí všetkých čakajúcich; tabuľka prebiehajúcich načítaní má hornú hranicu a pri uvoľnení slotu sa prebudia všetky zaradené požiadavky. Jednotlivé načítanie má stanovený časový limit.
- Nezávislá negatívna vyrovnávacia pamäť: chýbajúce certifikáty a certifikáty, ktoré sa po načítaní okamžite stali neplatnými, sa ukladajú na jednu minútu; okamžité chyby načítavača používajú kratší čas exspirácie a nikdy sa nevolá `remove`.
- Predvolené vyhadzovanie S3-FIFO: nové záznamy vstupujú do malej fronty, opätovne použité záznamy sa presúvajú do hlavnej fronty, pričom čisté skenovanie hlavnú frontu neznečisťuje; možno zvoliť aj LRU a `max_cert_cnt` obmedzuje počet záznamov hostiteľov.
- Existujú dve cesty exspirácie: pri zásahu do záznamu, ktorého `not_after` už uplynul, sa záznam odstráni, načítavač sa o tom informuje a certifikát sa načíta znova; ak je po znovonačítaní certifikát stále neplatný, informuje sa načítavač opätovne a záznam sa zapíše do negatívnej vyrovnávacej pamäte. Na každom jadre beží samostatná skenovacia goroutine, ktorá odstraňuje záznamy, ktorých platnosť uplynie do jedného dňa, informuje o už neplatných certifikátoch a čistí nečinné záznamy i negatívnu vyrovnávaciu pamäť.
- Certifikát so zástupným znakom pre doménu pokrýva všetky jednovrstvové subdomény; domény najvyššej úrovne sa riešia samostatne. Certifikát s predvoleným rozsahom odpovedá na ľubovoľný hostiteľ vrátane klientov, ktorí neposlali SNI.
- `resolve_tcp` a `resolve_quic` zdieľajú rovnaké položky, no vracajú konfigurácie s vlastnými zoznamami ALPN; predtým, než ostatné jadrá zverejnia obnovené certifikáty, možno pomocou `invalidate` odstrániť daný hostiteľ, jeho záporné odpovede aj zdieľané predvolené položky. Predvolené položky slúžia všetkým hostiteľom, preto ostatné hostitele, ktoré na ne závisia, ich pri ďalšom vyriešení znova načítajú.
- Obdobie platnosti koncového certifikátu analyzuje čítač DER napísaný čisto v Ruste, ktorý podporuje `UTCTime` aj `GeneralizedTime` podľa RFC 5280; odtlačok koncového certifikátu sa vypočíta pomocou SHA-256 z graviola.
- Pomocou `ExecClock` sa priamo načíta hrubozrnná reálna hodiny z vyrovnávacej pamäte aktuálneho spúšťača `hio` (ak nie je k dispozícii vykonávacie prostredie, použije sa systémový čas), čím sa eliminujú časté systémové volania na cestách dohodovania a skenovania.
- Zverejnené podmoduly `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) a `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) umožňujú nižšie naviazaným komponentám opätovne využívať parsovanie certifikátov, konfiguráciu servera kTLS aj overovanie dôvery klienta prostredníctvom `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurácia

Počiatočná stratégia pre `CertStoreCfg::new`:

- Predvolene sa používa `EvictPolicy::S3Fifo`.
- Počet presných záznamov a záznamov so zástupným znakom pre doménu je obmedzený; životnosť nečinných záznamov je predvolene deaktivovaná.
- Počet prebiehajúcich načítavaní je obmedzený a každé načítanie má časový limit.
- Negatívne odpovede majú stanovenú životnosť; okamžité zlyhania používajú kratšiu životnosť a pre oboje platia samostatné limity počtu.
- Určuje, ako dlho pred exspiráciou má skenovanie odstraňovať záznamy, ako aj interval pozadia skenovania.
- Zoznamy ALPN pre TCP a QUIC sú predvolene prázdne a treba ich nastaviť explicitne.

## Použitie

Nasledujúci príklad zodpovedá `examples/static_cert.rs`.

```rust
//! Prostredníctvom vyrovnávacej pamäte poskytuje rovnaký certifikát pre TCP aj QUIC.
//!
//! S predvoleným rozsahom odpovedá na menované hostitele aj na klientov, ktorí neposlali SNI,
//! pričom vyrovnávacia pamäť pomocou jedného načítania vytvorí konfigurácie servera TCP a QUIC s vlastnými zoznamami ALPN.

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
