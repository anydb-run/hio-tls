[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![İngilizce](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Basitleştirilmiş Çince](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio'nun tek çekirdekli dinamik sertifika önbelleği.

TLS dinleyicisi veya QUIC uç noktası, ana makine adına göre önbellekten sunucu yapılandırmasını ister. Soğuk bir ana makine adı yalnızca bir kez yükleme tetikler; bu yükleme [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) içindeki `CertLoader` aracılığıyla tamamlanır. Aynı ana makine adına yönelik eşzamanlı istekler bu yüklemeyi paylaşır; genel alan adı sertifikası ise tek bir kopya ile tüm tek seviyeli alt alan adlarını kapsar.

Önbellek çekirdekler arası temel yapıları tutmaz; durum `Rc`, `RefCell` ve `Cell` içinde saklanır. Yalnızca rustls oluşturucusunun gerektirdiği paylaşılan yapılandırma `Arc` kullanır.

## Temel Özellikler

- İsteğe bağlı SNI yükleme: `hio_cert_trait` içindeki asenkron `CertLoader` sözleşmesi aracılığıyla yüklenir. Sertifika yalnızca bir kez ayrıştırılır; özel anahtar, graviola sağlayıcısı tarafından uç sertifika ile eşleştirilir ve her girdi hem TCP hem de QUIC için sunucu yapılandırmasını saklar.
- Eşzamanlı çökme koruması: Aynı ana makine adına yönelik eşzamanlı isabetsizliklerde yükleme yalnızca bir kez gerçekleştirilir. Her ana makine için bir `Notify`, bekleyen tüm istekçileri uyarır; devam eden yükleme tablosunun bir üst sınırı vardır, yuvalar serbest bırakıldığında kuyruktaki tüm istekler uyarılır ve tek bir yükleme işlemi zaman aşımına uğrayabilir.
- Ayrı negatif önbellek: Sertifika bulunamayan durumlar ile "yüklenir yüklenmez süresi dolmuş" durumları bir dakika boyunca önbellekte tutulur; yükleyicinin anlık hataları daha kısa bir bekleme süresi kullanır ve `remove` asla çağrılmaz.
- Varsayılan S3-FIFO elenme: Yeni girdiler küçük kuyruğa girer, yeniden kullanılan girdiler ana kuyruğa yükseltilir ve yalnızca tarama yapmak ana kuyruğu kirletmez; LRU da seçilebilir, `max_cert_cnt` ana makine girdilerinin sayısını sınırlar.
- Süresi dolan girdiler için iki yol vardır: `not_after` tarihini geçmiş bir girdiye rastlandığında girdi kaldırılır, yükleyiciye bildirilir ve yeniden yüklenir; yeniden yükleme de süresi dolmuş bir sertifika döndürürse bu durum tekrar bildirilir ve negatif önbelleğe yazılır. Her çekirdek için bir tarama iş parçacığı, bir gün içinde süresi dolacak girdileri ayıklar, süresi dolmuş sertifikaları bildirir ve boş girdiler ile negatif önbelleği temizler.
- Genel alan adı sertifikaları tüm tek seviyeli alt alan adlarını kapsar; üst düzey alan adı ayrı olarak ayrıştırılır. Varsayılan etki alanı sertifikası, SNI göndermeyen istemciler de dahil herhangi bir ana makineye yanıt verir.
- `resolve_tcp` ile `resolve_quic` aynı girdi kümesini paylaşır ancak her biri kendi ALPN listesine sahip yapılandırmayı döndürür; diğer çekirdekler yenileme sertifikalarını yayımlamadan önce `invalidate` kullanılarak bu ana makine, olumsuz yanıtı ve paylaşılan varsayılan girdi atılabilir. Varsayılan girdi tüm ana makinelere hizmet verir, bu nedenle ona bağımlı olan diğer ana makineler de bir sonraki çözümlemede yeniden yükleme yapar.
- Uç sertifikanın geçerlilik süresi, saf Rust ile yazılmış bir DER okuyucu tarafından ayrıştırılır ve RFC 5280'deki `UTCTime` ile `GeneralizedTime` formatlarını destekler; uç sertifika parmak izi için graviola'nın SHA-256'sı kullanılır.
- `ExecClock` üzerinden mevcut `hio` çalıştırıcısının önbelleğe aldığı kaba granülerlikte duvar saati doğrudan okunarak (çalışma zamanı yoksa sistem saatine düşülerek), el sıkışma ve tarama yollarında sık sistem çağrıları önlenir.
- Aşağı akışta sertifika ayrıştırma, kTLS sunucu yapılandırması ve `SSL_CERT_FILE`/`SSL_CERT_DIR` tabanlı istemci güven doğrulamasının yeniden kullanılması amacıyla `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) ve `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) alt modülleri kamuya açık olarak sunulur.

## Yapılandırma

`CertStoreCfg::new` için başlangıç politikası:

- Varsayılan olarak `EvictPolicy::S3Fifo` kullanılır.
- Kesin ve genel alan adı girdileri için sayısal üst sınırlar bulunur; varsayılan olarak boşta kalma süresi etkinleştirilmez.
- Bekleyen yüklemeler için bir sayısal üst sınır ve her yükleme için bir zaman aşımı bulunur.
- Olumsuz yanıtların bir ömrü vardır; anlık başarısızlıklar daha kısa bir ömür kullanır ve her ikisi için de ayrı sayısal üst sınırlar bulunur.
- Taramanın girdileri süresi dolmadan ne kadar önce ayıklayacağı ve arka plan tarama aralığı.
- TCP ve QUIC için ALPN listeleri varsayılan olarak boştur ve açıkça ayarlanması gerekir.

## Kullanım

Aşağıdaki örnek `examples/static_cert.rs` dosyasına karşılık gelir.

```rust
//! Önbellek aracılığıyla TCP ve QUIC için aynı kelepçe sertifikasını sağlar.
//!
//! Varsayılan etki alanı hem adlandırılmış ana makinelere hem de SNI göndermeyen istemcilere yanıt verir;
//! önbellek, tek bir yüklemeyle her birinin kendi ALPN listesine sahip TCP ve QUIC sunucu yapılandırmalarını oluşturur.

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
