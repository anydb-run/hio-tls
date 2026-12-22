[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![İngilis](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Sadə Çin](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio-nun tək nüvəli dinamik sertifikat keşi.

TLS dinləyicisi və ya QUIC ucu host adına görə keşdən server konfiqurasiyasını tələb edir. Yeni host adı yalnız bir dəfə yüklənməni tetikləyir; yükləmə [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) modulundakı `CertLoader` vasitəsilə tamamlanır; eyni host adına daxil olan paralel sorğular bu yükləmədən ortaq istifadə edir, wildcard domen sertifikatı isə bir nüsxə ilə bütün bir səviyyəli alt domenlərini əhatə edir.

Keş nüvələr arası primitivləri saxlamır: vəziyyət `Rc`, `RefCell` və `Cell` daxilində saxlanılır. Yalnız rustls konstruktoru tərəfindən tələb olunan ortaq konfiqurasiyada `Arc` istifadə olunur.

## Əsas xüsusiyyətlər

- Tələb üzrə SNI yükləməsi: `hio_cert_trait` modulundakı asinxron `CertLoader` müqaviləsi vasitəsilə yüklənir. Sertifikat yalnız bir dəfə təhlil edilir, özəl açar graviola provayderi tərəfindən yarpaq sertifikatı ilə uyğunlaşdırılır və hər bir qeyd həm TCP, həm də QUIC üçün iki server konfiqurasiyasını saxlayır.
- Eşzamanlı sındırma qorunması: eyni host adı üçün eşzamanlı miss hallarında yükləmə yalnız bir dəfə icra olunur. Hər host üçün bir `Notify` gözləyən bütün prosesləri oyadır; gözləmədə olan yükləmələrin sayı məhduddur, yuva boşaldıldıqda növbədəki bütün sorğular oyadılır və hər bir yükləmənin vaxt limiti var.
- Müstəqil mənfi keş: sertifikatı olmayan hallar və "yüklənən kimi müddəti keçmiş" qeydlər bir dəqiqə keşdə saxlanılır; yükləyicinin ani xətaları üçün daha qısa geri çəkilmə müddəti tətbiq olunur və `remove` heç vaxt çağırılmır.
- Standart S3-FIFO çıxarma: yeni qeydlər kiçik növbəyə daxil olur, yenidən istifadə olunan qeydlər əsas növbəyə yüksəldilir, yalnız skanetmə əsas növbəni çirkləndirmir; LRU da seçilə bilər, `max_cert_cnt` isə host qeydlərinin sayını məhdudlaşdırır.
- Müddətin bitməsi üçün iki yol var: `not_after` tarixini keçmiş qeyd tapıldıqda o silinir, yükləyiciyə xəbər verilir və bir dəfə yenidən yüklənir; yenidən yükləmə də müddəti keçmiş sertifikat qaytarırsa, yenidən xəbər verilir və mənfi keşə yazılır. Hər nüvədə bir skanetmə korutini son 24 saat ərzində müddəti keçəcək qeydləri silməyə, müddəti artıq keçmiş sertifikatlar barədə yükləyicini xəbərdar etməyə, həmçinin boş qeydləri və mənfi keşi təmizləməyə cavabdehdir.
- Wildcard domen sertifikatı bütün bir səviyyəli alt domenləri əhatə edir, üst səviyyə domen isə ayrıca təhlil olunur; standart əhatə dairəsi olan sertifikat SNI göndərməyən müştərilər də daxil olmaqla istənilən hosta cavab verir.
- `resolve_tcp` və `resolve_quic` eyni girişləri paylaşır, lakin hər biri öz ALPN siyahısına uyğun konfiqurasiyanı qaytarır; digər nüvələr yenilənmiş sertifikatları dərc etməzdən əvvəl `invalidate` vasitəsilə həmin hostu, onun inkar cavabını və paylaşılan standart girişi silmək olar. Standart giriş bütün hostlara xidmət göstərdiyindən, ondan asılı olan digər hostlar da növbəti ayınlamada yenidən yükləmə aparacaq.
- Yarpaq sertifikatının etibarlılıq müddəti sırf Rust ilə yazılmış DER oxuyucusu tərəfindən təhlil edilir və RFC 5280-in `UTCTime` və `GeneralizedTime` formatlarını dəstəkləyir; yarpaq sertifikatının barmaq izi üçün graviola-nın SHA-256 funksiyasından istifadə olunur.
- `ExecClock` vasitəsilə cari `hio` icraçısının keşində saxlanan qaba dənəli divar saatını birbaşa oxuyun (runtime mövcud deyilsə, sistem saatına keçin), beləliklə, əl sıxma və skanlama yollarında tez-tez sistem çağırışlarından qaçın.
- Aşağı axın layihələrinin sertifikat ayrışdırması, kTLS server konfiqurasiyası və `SSL_CERT_FILE`/`SSL_CERT_DIR` müştəri etibarlılıq yoxlamasından istifadə etməsi üçün `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) və `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) alt modullarını açıq et.

## Konfiqurasiya

`CertStoreCfg::new` üçün ilkin siyasət:

- Standart olaraq `EvictPolicy::S3Fifo` istifadə olunur.
- Dəqiq və wildcard domen qeydlərinin sayı məhdudlaşdırılır, boş qalma müddəti isə standart olaraq aktivləşdirilmir.
- Gözləmədə olan yükləmələ
- İnkar cavablarının ömrü var; aniq uğursuzluqlar üçün daha qısa ömrdən istifadə olunur və hər ikisinin ayrıca say həddi mövcuddur.
- Skanlamanın müddəti bitməzdən nə qədər əvvəl qeydləri siləcəyini və arxa plan skanlamalarının intervalını təyin edir.
- TCP və QUIC üçün ALPN siyahıları standart olaraq boşdur və açıq şəkildə təyin edilməlidir.

## İstifadə

Aşağıdakı nümunə `examples/static_cert.rs` faylına uyğundur.

```rust
//! Keş vasitəsilə TCP və QUIC üçün eyni klamp sertifikatı təmin edilir.
//!
//! Standart əhatə dairəsi həm adlandırılmış hostları, həm də SNI göndərməmiş müştəriləri cavablandırır,
//! Keş bir dəfə yükləmə ilə hər birinin ALPN siyahısına malik TCP və QUIC server konfiqurasiyalarını yaradır.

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
