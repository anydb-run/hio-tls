# hio_tls

hio-nun TLS qatı. Bu, [rustls](https://docs.rs/rustls)-in buferlənməyən vəziyyət maşını birbaşa idarə edir, istənilən `AsyncReadRentVec + AsyncWriteRentVec` axını üzərində işləyir, artıq hər bağlantı üçün sabit 16 KB göndərim/qəbl buferi saxlamır.

Şifrəli məlumat bir bufer havuzu bloquna oxunandan sonra orada rustls-ə işlənmək üçün təhvil verilir, şifrədən çıxarılmış düz mətn isə birbaşa çağırıcının buferinə yazılır; blok tükənəndə dərhal havuza qaytarılır. Boşda gözləyən saxlama bağlantıları heç bir bufer bloqu tələb etmir, istifadəçi qatındakı vəziyyət maşını təxminən 1.2 KB təşkil edir.

Varsayılan halda xüsusiyyət aktiv deyil. Linux-da `ktls` açıldıqda, əl sıxlama bitən təddə göndərim/qəbl açarları çekirşəyə ötürülür: rekord mühafizəsi soketə köçürülür, istifadəçi halı TLS yaddaşının həcmi 0-ə enir, `send_file` kimi sıfır-kopiyalama göndəriciləri şifrlənmiş bağlantıya birbaşa tətbiq oluna bilər. `ktls_compiled()` kompilyasiya vaxtında cari qurulumun bu qabiliyyətə malik olub-olmadığını bildirir, çekirşəni yoxlamır.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Buferlənməməmiş vəziyyət maşını: bağlantı yalnız rustls-in vəziyyətini və açar cədvəlini saxlayır, arta bilən qeyd ikibuferi yoxdur.
- Boşda sıfır zəng: şifrəli pəncərə (`rx_buf`) və müvəqqəti düz mətn (`PlainBuf`) iki müstəqil, tələb olunduqda ayrı-ayrılıqda əldə olunan bloqdur; hər biri boşaldıqda və ya boşda olduqda dərhal `BufPool`-a qaytarılır, `live_block_cnt` 0-a düşür; şifrəli pəncərə 4 KB-dan başlayaraq tələbə uyğun artar.
- Qeyd səviyyəsində axınvari oxu-yazma: hər oxuma əməliyyatı bir qeydi emal edir; böyük buferlə yazma avtomatik olaraq bir neçə qeydə bölünür və bir çağırış daxilində maksimum 64 KB həcmində toplu göndərilir. Toplanmış şifrli məlumat bir pool bloku kimi bir dəfə `write_all` vasitəsilə yazılır, kiçik buferdə qalan açıq məlumat isə növbəti oxuma əməliyyatına saxlanılır; saxlama pəncərəsi də dolduqda, rustls tərəfindən artıq şifrəsi açılmış qeydlər də növbəti oxuma üçün saxlanılır və ötürülmə gözlənilmir.
- Təmiz yarım bağlanma: istifadəçi qatı yolundakı `shutdown` əvvəlcə `close_notify` göndərir, sonra isə alt yazma istiqamətini bağlayır; qarşı tərəf bağladıqda oxuma 0 qaytarır, kəsilmədə isə `UnexpectedEof` xətası verilir.
- Çekirşədən çıxarma: `ktls` xüsusiyyəti altında nəqlin `AsKtlsFd` `ktls_supported()` və xam deskriptoru bildirir; əl sıxlama bitəndə və qalan data olmadıqda açar sürücünün `install_ktls`-inə ötürülür, kTLS-i sürücü quraşdırır. Nəql və ya çekirşə dəstəkləməsə, istifadəçi halına kesintisiz qalır. Bu crate birbaşa `hio_linux_sys`-dən asılı deyil.
- Geçir və sıfır birləşmə: `TlsStream` `AsDriverSock`-u irəli ötürür, `hio_fs::send_file` birbaşa TLS axınına yazıla bilər; bu crate boşda kütləvi dinləmə xüsuliyyəti ilə birbaşa birləşmir, çağırıcı boş halda `into_parts` / `from_parts` vasitəsilə altdakı `TcpStream` və `TlsState`-i qaytarıb `hio_tcp::idle::IdleTcpSet`-ə həvalə edə bilər.
- ALPN müqaviləsi: `alpn_protocol` əl sıxlamada seçilmiş tətbiq protokolu qaytarır; 16 baytlıq kompakt saxlama məlum protokolları və 14 baytdan çox olmayan müəyyən protokolları daxili saxlayır, daha uzun protokollar avtomatik ina qutu saxlamaya qaytarılır; `TlsStream`, `TlsSplit` və `TlsState` çekirşədən çıxarılma sonrası tam qorunur.
- Xəta sədaqəti: `TlsError::Io` birbaşa `hio_trait::IoError` daşıyır; altdakı xəta növü və xam kod `io::Error`-a xəritələndikdə itirilmir, çeviri aloqasiya etmir.
- Tam ikiistiqamətli bölünmə: `into_split_with` çağırıcı tərəfindən təqdim edilən closure-ə əsasən bağlantını `TlsReadHalf` və `TlsWriteHalf`-a bölür; ikisi də `TlsSplit<R, W>`-ə işarə edir, eyni TLS vəziyyətini paylaşır, hər istiqamət üçün tək çekirşə qapısı; oxuma və yazma eyni vaxtda irəliləyə bilər. `TlsSplit` `is_ktls_offloaded`, `user_tls_size` və `alpn_protocol` təqdim edir.

## Kernelə ötürüldükdən sonra məna

Qeyd mühafizəsi kernelə ötürüldükdən sonra istifadəçi qatı heç bir TLS qeydini ayrışdırmır, bu üç fərqliyət yaradır:

- Linux kTLS yolu 2 baytlıq TLS `close_notify` siqnalını tanıyır və emal edir, qarşı tərəfin normal bağlanmasının yarattığı `EIO`-yu temiz şəkildə EOF `Ok(0)` kimi konverqasiya etdirir və qalan real `EIO`-ləri qoruyur; qalan emal edilməmiş idarəetmə reekdləri (məs. TLS 1.3 `NewSessionTicket`) hələ də `EIO` vasitəsilə açıqlanır; çıxarma sonrası serverdə qarşı tərəf adi `recv`/`read` ilə oxusa, `send_tls13_tickets = 0` təyin edilməlidir.
- Kernel aktiv şəkildə `close_notify` göndərə bilmir, ötürülmüş `shutdown` yalnız TCP yarım bağlanmasını edir.
- `KeyUpdate` və sessiya bilet keşi istifadəçi halı vəziyyət maşını ilə birlikdə azad edilir. Çekirşə reekdləri desifre edir, `KeyUpdate`, `NewSessionTicket` istifadəçi halına qayıtmır, kTLS-in yeni açarı quraşdırmaq interface-i yoxdur; buna görə də çıxarma sonrası bağlantı `KeyUpdate`-i izləmir, şifrə paketinin gizlilik üst həddini izləmir; uzunmüddətli bağlantılar həddə çatmadan əvvəl öz-özlüyündə yenidən qurulmalıdır və ya istifadəçi halı TLS-də saxlanmalıdır.

## Fayl yerləşməsi

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` və `KtlsState`. Vəzifələrə görə `connector.rs` (məşin tərəfi və server tərəfi girişi), `state.rs` (vəziyyət maşını və rekord pəncərəsi), `record/` (rekord şifrələmə/dəşifrələmə: `mod.rs` yönləndirmə, `decrypt.rs` dəşifrələmə, `encrypt.rs` şifrələmə), `drive.rs` (nəql sürücüsü), `rw.rs` (oxuma/yazma nəqli), `handshake.rs` (əl sıxlama, yeniləmə və bağlanma), `split.rs` (`TlsSplit` və oxuma/yazma yarısı), `sni.rs` (inkremental ClientHello SNI snifinq və kəsilmə analizatoru), `ktls.rs` (çekirşədən çıxarma), `idle.rs` (`TlsState` və sökmə/qurma girişləri) olaraq bölünür.
- `src/ktls.rs`: axın açarından `KtlsKey`-ə saf Rust çevirisi; çıxarma araşdırması və soket quraşdırması `AsKtlsFd` nəql müqaviləsinə daxildir, bu crate platforma paketini adlandırır.
- `src/error.rs`: `TlsError` və `io::Error`-a xəritələmə; `Io` variantı `hio_trait::IoError`-ü olduğu kimi saxlayır.
- `examples/tls_echo.rs`: əl sıxlama, cavab və bağlanmanın tam nümayişi; `examples/sni_resolver.rs` SNI analiz geri çağırması ilə təmin edilən konfiqurasiyada əl sıxlamanı nümayiş etdirir.

## İstifadə və interface

Məşin tərəfi `TlsConnector::connect`-dən, server tərəfi `TlsAcceptor::accept`-dən istifadə edir. İkisi də istənilən `TlsIo` tətbiq edən axını qəbul edir, ikisi də klonlaşdırıla bilər; quruluş zamanı ötürülən `Rc<BufPool>` hər axın üçün pəncərə təmin edir və çekirşə buferi ilə eyni 1 Hz geri qaytarma dəstini paylaşır.

`TlsIo` adi qurulumda `AsyncReadRentVec + AsyncWriteRentVec`-a ekvivalentdir; Linux və `ktls` aktiv olduqda əlavə `AsKtlsFd` tələb olunur. `TlsStream::get_ref` altdakı nəql qismən mənə qaytarır.

SNI-yə görə sertifikat dəyişdikdə `TlsAcceptor::accept_with_resolver` istifadə olunur. O, ilk ClientHello-nu blok havuzuna oxuyur, müştərinin təqdim etdiyi ana ad üzrə ayırdetmə geri çağırışını gözləyir və sonra eyni bloku əl-ələ tutma prosesinə ötürür; beləliklə, şifrli məlumat təkrar oxunmur. Geri çağırış `None` qaytardıqda əlaqə `TlsError::NoCertificate` ilə başa çatdırılır.

Aşağıdakı nümunə `examples/sni_resolver.rs` faylına uyğundur:

```rust
//! Simulyasiya olunan TLS əlaqəsindən SNI əsasında server konfiqurasiyasını ayırdetmə.
//!
//! Sertifikat proses daxilində yaradılır, ayırdetmə geri çağırışı müştərinin təqdim etdiyi ana adı görə bilir, server isə bir pay yükü oxuduqdan sonra
//! əlaqəni bağlayır. Bütün proses determinativ yaddaş arxa planında işləyir.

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

/// Öz-özünə imzalanmış sertifikatın daşıdığı server adı.
const SERVER_NAME: &str = "tenant.example.com";

/// Müştərinin göndərdiyi baytlar.
const PAYLOAD: &[u8] = b"ping";

/// Eyni öz-özünə imzalanmış sertifikat üçün müştəri və server konfiqurasiyalarını qurma.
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

`parse_client_hello_sni` QUIC-in `CRYPTO` axını tərəfindən təkrar istifadə edilmək üçün eyni dilim ayırdedicisini açıq şəkildə təqdim edir: ClientHello-nun əl-ələ tutma gövdəsi (bir baytlıq növ və üç baytlıq uzunluq daxil edilmədən) ötürülür və ilk DNS adı oxunur.

Keşləmə strategiyasına çağırıcı cavabdehdir; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) bu qoşma nöqtəsi əsasında bir nüvəli sertifikat keşi təmin edir.

Kernel ötürməsini aktivləşdirmək üçün əvvəlcə açar çıxarılmasını açaq, sonra Linux qurmasında `ktls` xüsusiyyətini aktivləşdirin:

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

## Kernel tərəfindən boşaldılma vəziyyəti

`TlsStream::ktls_state()` bu əlaqənin hansı mərhələyə çatdığını göstərir; `is_ktls_offloaded()` isə `ktls_state() == KtlsState::Offloaded` ifadəsinə bərabərdir:

- `Unsupported`: Hazırda hələ də istifadəçi rejimli TLS-dir — quruluşda `ktls` yoxdur, ötürmə çılpaq təsvirə çıxış əldə edə bilmir, kerneldə `tls` modulu yoxdur və ya istifadəçi rejimli maşın hələ boşaldılmamış qeydləri saxlayır;
- `CipherUnsupported`: Razılaşdırılmış şifr paketinin kernel qeyd formatı yoxdur; kernel başqa paketləri boşalda bilsə belə, əlaqə istifadəçi rejimində qalır;
- `Offloaded`: Kernel qeyd qorunmasını öz üzərinə götürüb, istifadəçi rejimli maşın artıq sərbəst buraxılıb;
- `Failed`: Açarların ötürülməsi istifadəçi rejimli maşını artıq götürüb, lakin quraşdırma uğursuz olub; bundan sonra əlaqə `ConnectionAborted` xətası ilə başa çatır.

`hio_trait::Cap::ktls` "kompilyasiya və aşkarlama zamanı mövcudluğu" ifadə edir, `KtlsState` isə "bu axının faktiki olaraq hansı mərhələyə çatdığını" göstərir; bunları qarışdırmayın. `USER_TLS_SIZE` istifadəçi rejimli əlaqə maşınının bayt üzrə yuxarı həddidir, `user_tls_size` isə axının hazırda tutduğu ölçünü qaytarır; boşaldıldıqdan sonra bu dəyər 0 olur.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` və `ktls_key_of_raw` rustls versiyasını, şifr paketini və trafik açarlarını kTLS təmsilinə çevirməni açıq şəkildə təqdim edir; onlar yalnız quruluşun sürücü tərəfindən quraşdırma parametrlərini hazırlayarkən istifadə olunur.

rustls konfiqurasiyasında `alpn_protocols` təyin edildikdən sonra, əl sıxma bitdikdə danışıq nəticəsini soruşa bilərsiniz:

```rust
let proto = tls.alpn_protocol();
```

## Oxuma/yazma bölgüsü

Əl sıxma tamamlandıqda `TlsStream`-i iki yarına bölmək olar, oxuma və yazma hər biri öz istiqamətində irəliləs:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` yalnız bir `FnOnce(S) -> (R, W)` qəbul edir, beləliklə TLS qatı konkret socket tiplindən asılı deyil, istənilən ötürməni bölməkdə qorunan qapanan funksiya uyğundur.

İki yarın eyni TLS vəziyyətini və hər iki istiqamət üçün tək yadrad qapısını paylaşır: şifrəli oxuma yalnız oxuma qapısını işğal edir, qeyd göndəriş yalnız yazma qapısını işğal edir, bir tərəf şəbəkəni gözləyəndə digər tərəf hələ də göndərə bilər. Hər yarın `is_ktls_offloaded`, `user_tls_size` və `alpn_protocol` təqdim edir. Bölmədən sonra ALPN bir bayt keş ilə cavab verilir, `h2` və `http/1.1`-dən başqa protokollar yalnız bölmədən əvvəl `TlsStream` tərəfindən qeydə alınır.

Aşağıdakı tam işlək nümunə `examples/tls_echo.rs`-ə uyğundur:

```rust
//! TLS dinləyicisi və TLS müştərisi vasitəsilə bir pay yükünü əks etdirmə.
//!
//! Proqram determinativ yaddaş arxa planında işləyir: sertifikat proses daxilində yaradılır, hər iki tərəfin əl-ələ tutma prosesi isə bir nüvəli icraçı tərəfindən
//! sorğu əsasında irəlilədilir; buna görə də çap olunan yükün uzunluğu bütün platformalarda eyni olur.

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

/// Öz-özünə imzalanmış sertifikatın daşıdığı server adı.
const SERVER_NAME: &str = "localhost";

/// Müştərinin göndərdiyi və geri göndərilməsini gözlədiyi bayt sayı.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Eyni öz-özünə imzalanmış sertifikat üçün müştəri və server konfiqurasiyalarını qurma.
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
    // Server bir əlaqə qəbul edir, bir pay yükü oxuyur və onu olduğu kimi geri göndərir.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Müştəri əvvəlcə bağlanır; bundan əvvəl əks etdirilmiş məlumat hələ də oxuna bilər.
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

    // Müştərinin bağlanma bildirişi serverin oxumasını başa çatdırır, server isə ötürmə bağlanmazdan əvvəl
    // öz bağlanma bildirişini göndərir.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Performans qiymətləndirməsinin təfərrüatları

${ ./bench/detail.md }
