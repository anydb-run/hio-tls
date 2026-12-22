[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angličtina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Zjednodušená čínština](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Dynamická mezipaměť certifikátů jednoho jádra v hio.

Posluchač TLS nebo koncový bod QUIC vyzádá z mezipaměti serverovou konfiguraci podle názvu hostitele. Chladný název hostitele spustí načtení pouze jednou; načtení probíhá přes `CertLoader` z [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); souběžné požadavky na stejný název hostitele sdílejí toto načtení, certifikát se zástupným znakem pro doménu pak jedinou kopií pokrývá všechny své jednovrstvé subdomény.

Mezipaměť neobsahuje mezi jádremi sdílené prvky: stav je uchován v `Rc`, `RefCell` a `Cell`. Pouze sdílenou konfiguraci, kterou vyžaduje konstruktor rustls, se uchovává v `Arc`.

## Klíčové vlastnosti

- Načítání SNI na vyžádání: načítání přes asynchronní smlouvu `CertLoader` z `hio_cert_trait`. Certifikát se analyzuje jednou, soukromý klíč se ke koncovému certifikátu přiřadí přes poskytovatel graviola a každý záznam současně uchovává serverovou konfiguraci pro TCP i QUIC.
- Ochrana proti souběžnému proříznutí: u souběžných neprospějících požadavků se stejným názvem hostitele se provede jen jedno načtení. Každý hostitel má jeden `Notify`, který probudí všechny čekatele; tabulka probíhajících načítání má horní mez a při uvolnění slotu se probudí všechny čekající požadavky; každé načtení má časový limit.
- Nezávislá záporná mezipaměť: chybějící certifikáty a certifikáty „načtené a již prošlé" se uchovávají jednu minutu; okázalé chyby načítače používají kratší odstup a nikdy se nevolá `remove`.
- Výchozí vytlačování S3-FIFO: nové záznamy vstupují do menší fronty, znovu použité záznamy jsou povýšeny do hlavní fronty a čisté skenování hlavní frontu neznečišťuje; lze také zvolit LRU, `max_cert_cnt` omezuje počet záznamů pro hostitele.
- Vypršení platnosti má dvě cesty: při zásahu do záznamu, jehož `not_after` již prošel, se záznam odstraní, načítač se informuje a provede se jedno opětovné načtení; pokud i po opětovném načtení zůstává certifikát prošlý, načítač se informuje znovu a záznam se zapíše do záporné mezipaměti. Skenovací vlákno na každém jádře odstraňuje záznamy, které během dne vyprší, hlásí již prošlé certifikáty a čistí nečinné záznamy i zápornou mezipaměť.
- Zástupný certifikát pokrývá všechny jednovrstvé subdomény, doména nejvyšší úrovně se analyzuje samostatně; certifikát výchozího rozsahu odpovídá libovolnému hostiteli, včetně klientů, kteří neposlali SNI.
- `resolve_tcp` a `resolve_quic` sdílejí stejné položky, ale vracejí konfigurace s vlastními seznamy ALPN; předtím, než ostatní jádra zveřejní obnovené certifikáty, lze pomocí `invalidate` zahodit daný hostitel, jeho zápornou odpověď i sdílenou výchozí položku. Výchozí položka slouží všem hostitelům, takže i ostatní hostitelé, kteří na ni spoléhají, ji při příštím rozlišení znovu načtou.
- Platnost listového certifikátu analyzuje čistě Rustová čtečka DER, která podporuje `UTCTime` a `GeneralizedTime` podle RFC 5280; otisk listového certifikátu používá SHA-256 z knihovny graviola.
- Pomocí `ExecClock` přímo čte hrubě zrnité stěnné hodiny z mezipaměti aktuálního spouštěče `hio` (pokud běhové prostředí chybí, přepne na systémové hodiny), čímž se vyhne častým systémovým voláním v cestách navazování spojení a skenování.
- Zveřejňuje podmoduly `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) a `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`), které slouží následným komponentám pro opětné využití analýzy certifikátů, konfigurace kTLS serveru i ověřování důvěry klienta pomocí `SSL_CERT_FILE`/`SSL_CERT_DIR`.

## Konfigurace

Výchozí politika `CertStoreCfg::new`:

- Ve výchozím nastavení se používá `EvictPolicy::S3Fifo`.
- Záznamy přesných i zástupných domén mají limit počtu; životnost nečinných záznamů je ve výchozím nastavení vypnutá.
- Probíhající načítání mají limit počtu, jednotlivé načtení mají časový limit.
- Zamítavé odpovědi mají životnost; okamžité selhání používá kratší životnost, a oba typy mají samostatný limit počtu.
- Určuje, jak dlouho před vypršením platnosti skenování záznamy odstraňuje, a interval pozadového skenování.
- Seznamy ALPN pro TCP a QUIC jsou ve výchozím nastavení prázdné a je třeba je explicitně nastavit.

## Použití

Následující příklad odpovídá souboru `examples/static_cert.rs`.

```rust
//! Prostřednictvím mezipaměti poskytuje stejný testovací certifikát pro TCP i QUIC.
//!
//! Výchozí rozsah současně odpovídá pojmenovaným hostitelům i klientům, kteří neposlali SNI,
//! Mezipaměť pomocí jediného načtení vytvoří konfigurace serverů TCP a QUIC s jejich vlastními seznamy ALPN.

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
