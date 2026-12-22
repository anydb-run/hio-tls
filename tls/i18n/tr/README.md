# hio_tls

hio'nun TLS katmanı. [rustls](https://docs.rs/rustls) kütüphanesinin arabelleksiz durum makinesini doğrudan çalıştırır; herhangi bir `AsyncReadRentVec + AsyncWriteRentVec` akışı üzerinde işler ve artık her bağlantı için kalıcı 16 KB'lık gönderme/alma arabelleği kullanılmaz.

Şifreli veri bir tampon havuzu bloğuna okunduktan sonra yerinde rustls'e iletilir; şifresi çözülmüş düz metin doğrudan çağıranın tamponuna yazılır. Blok kullanıldığında anında havuza iade edilir. Boşta bekleyen canlı bağlantılar hiçbir tampon bloğu işgal etmez; kullanıcı modu durum makinesi yaklaşık 1,2 KB'dir.

Özellik varsayılan olarak etkin değildir. Linux üzerinde `ktls` etkinleştirildiğinde, el sıkışma tamamlanır tamamlanmaz gönderme ve alma anahtarları çekirdeğe devredilir: kayıt koruması sokete taşınır, kullanıcı modu TLS belleği 0'a düşer ve `send_file` gibi sıfır kopyalama göndericileri doğrudan şifrelenmiş bağlantı üzerinde çalışabilir. `ktls_compiled()`, derleme zamanında mevcut derlemenin bu yeteneğe sahip olup olmadığını bildirir; çekirdeği tespit etmez.

## Performans değerlendirmesi

${ ./bench.md }

## Temel Özellikler

- Tamponsuz durum makinesi: Bağlantı yalnızca rustls durumunu ve anahtar tablosunu saklar; genişleyebilen bir kayıt çift tamponu yoktur.
- Boşta sıfır işgal: Şifreli veri penceresi (`rx_buf`) ve geçici düz metin (`PlainBuf`), iki bağımsız, ihtiyaca göre ayrılan bloktur; her biri boşaldığında veya boşta kaldığında anında `BufPool`'a iade edilir, `live_block_cnt` 0'a döner; şifreli veri penceresi 4 KB'dan başlayarak ihtiyaca göre büyür.
- Kayıt düzeyinde akışsal okuma/yazma: Her seferinde tek bir kayıt okunup işlenir; büyük arabelleklerle yapılan yazma işlemleri otomatik olarak birden fazla kayda bölünür ve tek bir çağrı içinde en fazla 64 KB'lık bir yığın halinde gönderilir. Birleştirilmiş şifreli metin, tek bir havuz bloğu olarak tek bir `write_all` çağrısıyla yazılır; küçük arabelleklerde kalan açık metin ise bir sonraki okuma işlemine kadar geçici olarak saklanır. Geçici depolama penceresi de dolduğunda, rustls tarafından şifresi çözülmüş kayıtlar da bir sonraki okumaya kadar bekletilir ve iletimin tamamlanması beklenmez.
- Temiz yarı kapatma: Kullanıcı modu yolundaki `shutdown`, önce `close_notify` gönderir ardından alt düzey yazma yönünü kapatır; karşı taraf kapatınca okuma 0 döner, kesinti durumunda `UnexpectedEof` hatası verilir.
- Çekirdek yükü devretme: `ktls` özelliğinde aktarımın `AsKtlsFd` arabirimi `ktls_supported()` ve ham tanımlayıcıyı bildirir; el sıkışma tamamlandığında ve kalan veri olmadığında anahtarlar sürücünün `install_ktls` metoduna devredilerek kTLS sürücü tarafından kurulur. Aktarım veya çekirdek desteklemiyorsa sistem sorunsuz biçimde kullanıcı modunda kalır. Bu crate, `hio_linux_sys`'e doğrudan bağımlı değildir.
- Şeffaf aktarım ve sıfır bağlama: `TlsStream`, `AsDriverSock`'u ileriye aktarır; `hio_fs::send_file` doğrudan TLS akışına yazabilir. Bu crate, boşta toplu dinleme özelliğine doğrudan bağlı değildir; çağırıcı boşta kalma durumunda `into_parts` / `from_parts` yoluyla alttaki `TcpStream` ve `TlsState` nesnelerini geri alıp `hio_tcp::idle::IdleTcpSet` tarafından yönetilmesini sağlayabilir.
- ALPN müzakeresi: `alpn_protocol`, el sıkışma sırasında seçilen uygulama protokolünü döndürür; 16 baytlık kompakt depolama, yaygın ve 14 baytı geçmeyen özel protokolleri doğrudan içerir. Daha uzun protokoller otomatik olarak ince kutu depolamaya kaydırılır; `TlsStream`, `TlsSplit` ve `TlsState` çekirdek yükü devredildikten sonra bile eksiksiz korunur.
- Hata doğruluğu: `TlsError::Io` doğrudan `hio_trait::IoError` yapısını taşır; alt katmandaki hata türü ve orijinal kod, `io::Error`'a eşlenirken kaybolmaz ve dönüşüm bellek tahsisi gerektirmez.
- Tam çift yönlü bölme: `into_split_with`, çağırıcı tarafından sağlanan kapalı fonksiyon aracılığıyla bağlantıyı `TlsReadHalf` ve `TlsWriteHalf` olarak böler; her ikisi de aynı TLS durumunu paylaşan `TlsSplit<R, W>`'ye referans verir. Her yön için tek bir çekirdek kilidi vardır, bu nedenle okuma ve yazma eş zamanlı olarak ilerleyebilir. `TlsSplit`, `is_ktls_offloaded`, `user_tls_size` ve `alpn_protocol` metodlarını sunar.

## Çekirdek Yükleme Sonrası Semantiği

Kayıt koruması çekirdeğe devredildikten sonra kullanıcı modu artık hiçbir TLS kaydını ayrıştırmaz; bu durum üç farklılık yaratır:

- Linux kTLS yolu, 2 baytlık TLS `close_notify` uyarısını tanır ve tüketir; karşı tarafın normal kapatmasından kaynaklanan `EIO` hatasını temiz biçimde EOF yani `Ok(0)`'a indirgerken diğer gerçek `EIO` hatalarını korur. İşlenmemiş diğer kontrol kayıtları (örneğin TLS 1.3 `NewSessionTicket`) hâlâ `EIO` aracılığıyla ortaya çıkarılır. Yükü devredilmiş bir sunucuda, karşı taraf normal `recv`/`read` ile okuyorsa `send_tls13_tickets = 0` ayarlanmalıdır.
- Çekirdek aktif olarak `close_notify` gönderemez; yükleme sonrası `shutdown` yalnızca TCP yarı kapatması yapar.
- KeyUpdate ve oturum bileti önbelleği, kullanıcı modundaki durum makinesiyle birlikte serbest bırakılır. Çekirdek kayıtları şifre çözerken `KeyUpdate` ve `NewSessionTicket` mesajları kullanıcı moduna geri dönmez; ayrıca kTLS'in yeni anahtar kurmak için bir arayüzü yoktur. Bu nedenle yükü devredilmiş bağlantılar `KeyUpdate` işlemlerini takip etmez ve şifreleme paketinin gizlilik sınırlarını izlemez. Uzun süreli bağlantıların bu sınıra ulaşmadan önce yeniden kurulması ya da kullanıcı modu TLS'te tutulması gerekir.

## Dosya düzeni

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ve `KtlsState`. Sorumluluklara göre şöyle ayrılır: `connector.rs` (istemci ve sunucu giriş noktaları), `state.rs` (durum makinesi ve kayıt pencereleri), `record/` (kayıt şifreleme/şifre çözme: `mod.rs` yönlendirme, `decrypt.rs` şifre çözme, `encrypt.rs` şifreleme), `drive.rs` (aktarım sürücüsü), `rw.rs` (okuma/yazma aktarımı), `handshake.rs` (el sıkışma, yenileme ve kapatma), `split.rs` (`TlsSplit` ve okuma/yazma yarıları), `sni.rs` (artımlı ClientHello SNI izleme ve dilim ayrıştırıcı), `ktls.rs` (çekirdek yükü devretme), `idle.rs` (`TlsState` ve kurma/boşaltma giriş noktaları).
- `src/ktls.rs`: Akış anahtarlarının `KtlsKey` türüne saf Rust ile dönüştürülmesi; yükü devretme tespiti ve soket kurulumu `AsKtlsFd` aktarım sözleşmesine aittir, bu crate platforma özgü paket adlandırmaları yapmaz.
- `src/error.rs`: `TlsError` ve `io::Error` türüne eşlenimi; `Io` varyantı, `hio_trait::IoError` yapısını olduğu gibi korur.
- `examples/tls_echo.rs`: El sıkışma, yankılama ve kapatma işlemlerini gösteren tam bir örnek; `examples/sni_resolver.rs`: SNI çözümleme geri çağırmasıyla yapılandırma sağlanan el sıkışmayı gösterir.

## Kullanım ve arayüzler

İstemciler `TlsConnector::connect`, sunucular `TlsAcceptor::accept` kullanır. Her ikisi de `TlsIo` arayüzünü uygulayan herhangi bir akışı kabul eder ve klonlanabilir; oluşturma sırasında verilen `Rc<BufPool>`, her akış için pencere sağlar ve çekirdek arabellekleriyle aynı 1 Hz'lik geri dönüşüm mekanizmasını paylaşır.

`TlsIo`, normal derlemelerde `AsyncReadRentVec + AsyncWriteRentVec` ile eşdeğerdir; Linux üzerinde `ktls` etkinleştirildiğinde ayrıca `AsKtlsFd` gereklidir. `TlsStream::get_ref`, alttaki aktarım nesnesine bir referans verir.

Sertifika SNI'ye göre değiştiğinde `TlsAcceptor::accept_with_resolver` kullanılır. İlk ClientHello'yu havuzlanmış bir bloğa okur, istemcinin sağladığı ana makine adıyla çözümleme geri çağırmasını bekler ve aynı bloğu el sıkışma işlemine aktarır; böylece şifreli metin tekrar okunmaz. Geri çağırma `None` döndürdüğünde bağlantı `TlsError::NoCertificate` ile sonlandırılır.

Aşağıdaki örnek `examples/sni_resolver.rs` dosyasına karşılık gelir:

```rust
//! Simüle edilmiş bir TLS bağlantısının SNI'sinden sunucu yapılandırmasını ayrıştırır.
//!
//! Sertifika işlem içinde oluşturulur; çözümleme geri çağırması istemcinin sağladığı ana makine adını görebilir, sunucu bir yük parçası okuduktan sonra
//! bağlantıyı kapatır. Tüm süreç deterministik bellek arka planında çalışır.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// Kendi imzalı sertifikada yer alan sunucu adı.
const SERVER_NAME: &str = "tenant.example.com";

/// İstemci tarafından gönderilen baytlar.
const PAYLOAD: &[u8] = b"ping";

/// Aynı kendi imzalı sertifikayı paylaşan istemci ve sunucu yapılandırmalarını oluşturur.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let client_pool = Rc::clone(&pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = TlsAcceptor::accept_with_resolver(&pool, stream, async |sni| {
        assert_eq!(sni, Some(SERVER_NAME), "the client presented a host name");
        Some(server_cfg.clone())
      })
      .await?;
      let (res, _payload) = tls.read_exact(vec![0u8; PAYLOAD.len()]).await;
      res?;
      println!("resolved {SERVER_NAME} from SNI");
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(())
    });

    let stream = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
      .connect(addr)
      .await?;
    let mut tls = TlsConnector::new(client_cfg, client_pool)
      .connect(SERVER_NAME, stream)
      .await?;
    let (res, _sent) = tls.write_all(PAYLOAD.to_vec()).await;
    res?;
    tls.shutdown().await?;
    server.await??;
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

`parse_client_hello_sni`, QUIC'in `CRYPTO` akışları tarafından yeniden kullanılmak üzere aynı dilim ayrıştırıcısını sunar: ClientHello'nun el sıkışma gövdesi (bir baytlık tür ve üç baytlık uzunluk hariç) aktarılır ve ilk DNS adı okunur.

Önbellekleme politikasından çağırıcı sorumludur; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) bu kancanın üzerinde tek çekirdekli sertifika önbelleği sağlar.

Çekirdek yükleme etkinleştirmek için önce anahtar çıkarımı açılmalı, ardından Linux derlemesinde `ktls` özelliği etkinleştirilmelidir:

```rust
use std::sync::Arc;

use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
  rustls_graviola_quic::default_provider(),
))
.with_safe_default_protocol_versions()
.expect("safe protocol versions")
.with_root_certificates(root_store)
.with_no_client_auth();
cfg.enable_secret_extraction();
```

## Çekirdekten boşaltma durumu

`TlsStream::ktls_state()`, bu bağlantının hangi aşamaya geldiğini gösterir; `is_ktls_offloaded()`, `ktls_state() == KtlsState::Offloaded` ifadesiyle eşdeğerdir:

- `Unsupported`: Henüz kullanıcı modu TLS kullanılıyor — derlemede `ktls` yok, iletim ham tanımlayıcıyı alamıyor, çekirdekte `tls` modülü bulunmuyor veya kullanıcı modu durum makinesi henüz boşaltılmamış kayıtları tutuyor;
- `CipherUnsupported`: Anlaşmaya varılan şifreleme paketi için çekirdek kayıt formatı yok; çekirdek başka paketleri boşaltsa bile kullanıcı modunda kalınır;
- `Offloaded`: Çekirdek kayıt korumasını devraldı, kullanıcı modu durum makinesi serbest bırakıldı;
- `Failed`: Anahtar aktarımı kullanıcı modu durum makinesini almış ancak kurulum başarısız oldu; bağlantı bundan sonra `ConnectionAborted` hatası verir.

`hio_trait::Cap::ktls` "derleme ve keşif zamanında kullanılabilirliği" ifade ederken, `KtlsState` "bu akışın fiilen ulaştığı aşamayı" tanımlar; ikisi karıştırılmamalıdır. `USER_TLS_SIZE`, bir kullanıcı modu bağlantı durum makinesinin bayt sınırıdır; `user_tls_size`, akışın o anki kullanımını döndürür ve boşaltma sonrası 0 olur.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ve `ktls_key_of_raw`, rustls sürümünü, şifreleme paketini ve trafik anahtarlarını kTLS temsiline dönüştürme işlemlerini sunar; bunlar yalnızca sürücü tarafındaki kurulum parametreleri oluşturulurken kullanılır.

rustls yapılandırmasında `alpn_protocols` ayarlandıktan sonra, el sıkışma bitince müzakere sonucu sorgulanabilir:

```rust
let proto = tls.alpn_protocol();
```

## Okuma/Yazma Ayrıştırma

El sıkışma tamamlandıktan sonra `TlsStream` ikiye bölünebilir; okuma ve yazma ayrı ayrı ilerleyebilir:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` yalnızca bir `FnOnce(S) -> (R, W)` kabul eder; bu nedenle TLS katmanı belirli soket türlerine bağımlı değildir, taşımayı ayrıştırabilen herhangi bir kapanış fonksiyonu kullanılabilir.

Her iki yarım, TLS durumunu ve her yön için tek çekirdek kilitlerini paylaşır: şifreli veri okuma yalnızca okuma kilidini işgal eder, kayıt gönderme yalnızca yazma kilidini işgal eder; bir uç ağ beklerken diğer uç hâlâ gönderebilir. Her yarı `is_ktls_offloaded`, `user_tls_size` ve `alpn_protocol` sunar. Ayrıştırma sonrası ALPN, tek baytlık bir önbellekle yanıtlanır; `h2` ve `http/1.1` dışındaki protokoller yalnızca ayrıştırmadan önce `TlsStream` tarafından raporlanır.

Aşağıdaki tam çalıştırılabilir örnek, `examples/tls_echo.rs` dosyasına karşılık gelir:

```rust
//! Bir TLS dinleyicisi ve TLS istemcisi aracılığıyla bir yük parçasını yansıtır.
//!
//! Program deterministik bellek arka planında çalışır: sertifika işlem içinde oluşturulur, her iki uçtaki el sıkışma da tek çekirdekli yürütücü tarafından
//! anketlenerek ilerletilir; bu nedenle yazdırılan yük uzunluğu tüm platformlarda aynıdır.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// Kendi imzalı sertifikada yer alan sunucu adı.
const SERVER_NAME: &str = "localhost";

/// İstemci tarafından gönderilen ve geri alınması beklenen bayt sayısı.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Aynı kendi imzalı sertifikayı paylaşan istemci ve sunucu yapılandırmalarını oluşturur.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let acceptor = TlsAcceptor::new(server_cfg, pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // Sunucu bir bağlantı kabul eder, bir yük parçası okur ve olduğu gibi geri gönderir.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // İstemci önce kapanır; buna kadar yansıtılan veriler hâlâ okunabilir durumdadır.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(PAYLOAD_LEN)
    });

    let bound = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true));
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // İstemcinin kapatma bildirimi sunucunun okumasını sonlandırır; sunucu, iletim kapatılmadan önce
    // kendi kapatma bildirimini gönderir.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Performans değerlendirme detayları

${ ./bench/detail.md }
