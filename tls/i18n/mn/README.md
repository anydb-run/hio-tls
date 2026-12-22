# hio_tls

hio-ийн TLS давхарга. Энэ нь [rustls](https://docs.rs/rustls)-ийн буфергүй төлөвийн машиныг шууд жолоодож, дурын `AsyncReadRentVec + AsyncWriteRentVec` урсгал дээр ажилладаг тул холболт бүрээр 16 KB-ын илгээх-авах буфер байнга байрлуулах шаардлагагүй.

Нууцлалт хувилбарыг буферын пулын хэсэгт уншихад буфер дээр шууд rustls-д хөглүүлнэ, шифэрлэлтээс гарах хуудас шууд дуудагчийн буферт бичигдэнэ; хэсэг дуусахад шууд пулд буцаагдана. Хаягдах холболт ямар ч буферын хэсэг эзлэхгүй, хэрэглэгчийн төлөвийн автоматын хэмжээ ойролцоогоор 1.2 KB.

Стандарт тохиргоонд идэвхжээгүй. Linux дээр `ktls`-ийг идэвхжүүлбэл гарын үсэг зурах үйл явц дуусмагц илгээх-авах түлхүүрүүдийг цөмд шилжүүлнэ: бичлэгийн хамгаалалтыг сокет руу шилжүүлж, хэрэглэгчийн төвшний TLS санах ойн хэмжээ 0 болно; `send_file` зэрэг тэг-хуулалтгүй илгээгчид нууцлагдсан холболтод шууд ажиллаж чадна. `ktls_compiled()` нь компиляцийн үеэр энэ боломжтой эсэхийг мэдээлж, цөмийг шинжлэхгүй.

## Гүйцэтгэлийн үнэлгээ

${ ./bench.md }

## Үндсэн онцлог

- Буфергүй төлөвийн автомат: Холболт нь зөвхөн rustls-ийн төлөв болон түлхүүрийн хүсэг хадгалах бөгөөд өсөх боломжтой бичлэгийн хоёр талт буфергүй.
- Хаягдах үед татваргүй: Нууцлалт хувилбарын цонх (`rx_buf`) болон түр хадгалах хуудас (`PlainBuf`) нь хоёр бүрэн тусдаа шаардлага дагуу хуваагдах хэсэг бөгөөд тус бүр хоослох эсвэл хаягдах үед шууд `BufPool`-д буцаагдана, `live_block_cnt` 0 руу буцна; нууцлалт хувилбарын цонх 4 KB-ээс эхлэн шаардлага дагуу өснө.
- Бичлэгийн түвшний урсгал уншилт, бичилт: Нэг удаагийн уншилтаар нэг бичлэгийг боловсруулна. Том буферт бичих үед автоматаар хэд хэдэн бичлэгт хуваагаад, нэг дуудлагын дотор хамгийн ихдээ 64 KB-ийг багцлан илгэнэ. Багцалсан нууцлагдсан өгөгдлийг нэг пулын блок болгон нэг удаагийн `write_all`-аар бичнэ. Жижиг буферт үлдсэн тодорхойлох текст дараагийн уншилт хүртэл түр хадгалагдана. Түр хадгалах цонх ч дүүрвэл rustls-ийн аль хэдийн тайлсан бичлэгүүд мөн дараагийн уншилт хүртэл үлдэж, дамжуулалтыг хүлээхгүй.
- Цэвэрхэн хацар хиллэх: Хэрэглэгчийн төлөгийн замын `shutdown` нь эхлээд `close_notify` илгээж дараа нь доод түвшний бичлэгийн чиглэлийг хаана; эсрэг тал хаахад уншлага 0 буцаана, огтлолцвол `UnexpectedEof` мэдэгдэнэ.
- Цөмийн ачаалал шилжүүлэх: `ktls` онцлогийн үед дамжуулалтын `AsKtlsFd` нь `ktls_supported()` болон цэвэр дескрипторыг мэдээлнэ; гарын үсэг зурах дуусаж, үлдэгдэл өгөгдөл байхгүй бол түлхүүрийг жолоочийн `install_ktls` руу шилжүүлж, жолооч kTLS-ийг суулгана. Дамжуулалт эсвэл цөм дэмждэггүй бол хэрэглэгчийн төвшинд саадгүй шилжинэ. Энэ crate нь `hio_linux_sys`-д шууд хамааралгүй.
- Шууд дамжуулалт ба тэг холбоос: `TlsStream` нь `AsDriverSock`-ийг дамжуулдаг тул `hio_fs::send_file`-ийг TLS урсгал дээр шууд бичиж болно; энэ crate нь завсарлагааны багцлан сонсох онцлогтой шууд холбоогүй тул дуудлагч завсарлага үүсэхэд `into_parts` / `from_parts` аргаар суурь `TcpStream` болон `TlsState`-ийг буцаан авч, `hio_tcp::idle::IdleTcpSet`-д хянахад шилжүүлж болно.
- ALPN хэлэлцээр: `alpn_protocol` нь гарын үсэг зурахад сонгосон хэрэглээний протоколыг буцаана; 16 байттай компакт хадгалалтад түгээмэл болон 14 байтаас хэтрэхгүй хэрэглэгчийн протоколыг шууд хадгална, харин хэт урт протокол автоматаар хөнгөн хайрцагт хадгалалтад шилжинэ; `TlsStream`, `TlsSplit` болон `TlsState` нь цөмийн ачаалал шилжүүлсний дараа ч бүрэн хэвээр байна.
- Алдааны үнэн зөв чанар: `TlsError::Io` нь `hio_trait::IoError`-ийг шууд агуулна; суурь алдааны төрөл болон анхны кодыг `io::Error` руу хувилахад алдагдуулахгүй, хувилахад хуваарилалт хийхгүй.
- Бүтэн давхар талчилалт: `into_split_with` нь дуудлагчийн өгсөн битүү хаалтаар холболтыг `TlsReadHalf` болон `TlsWriteHalf` болгон хуваадаг; хоёулаа `TlsSplit<R, W>` руу заагчлан нэг TLS төлөвийг хамтран ашиглана, чиглэл бүрээр нэг цөмийн хаалга байдаг тул уншилт, бичилт хоёрыг зэрэг урагшлуулж болно. `TlsSplit` нь `is_ktls_offloaded`, `user_tls_size` болон `alpn_protocol`-ийг санал болгодог.

## Цөмөөр ачаалсны дараах утга

Бичлэгийг хамгаалахыг цөмд өгснөөр хэрэглэгчийн төлөгт TLS бичлэгийг ямар ч шинжилгээ хийхгүй, ингэснээр гурван зөрүү үүснэ:

- Linux kTLS замыг таньж, TLS-ийн 2 байттай `close_notify` сэрэмжлүүлгийг хэрэглэнэ; холбогч талын хэвийн хаалтаас үүссэн `EIO`-г цэвэр EOF болох `Ok(0)` болгон шилжүүлж, бусад жинхэнэ `EIO`-г хэвээр үлдээнэ. Бусад боловсраагүй хяналтын бичлэг (жишээлбэл TLS 1.3-ын `NewSessionTicket`) нь `EIO`-оор хэвээр ил гарна; ачаалал шилжүүлсний дараах серверт холбогч тал энгийн `recv`/`read` ашиглан уншвал `send_tls13_tickets = 0` гэж тохируулах шаардлагатай.
- Цөм идэвхтэй `close_notify` илгээх боломжгүй, ачаалсаны дараах `shutdown` нь зөвхөн TCP хацар хиллэхийг хийнэ.
- KeyUpdate болон суудлын тасалбарын кэш нь хэрэглэгчийн төвшний төлөвийн машинтай хамт суллагдах болно. Цөм бичлэгийг тайлж нууцчилдаг тул `KeyUpdate`, `NewSessionTicket` нь хэрэглэгчийн төвшинд буцаж ирэхгүй; kTLS нь шинэ түлхүүр суулгах интерфейс ч үгүй тул ачаалал шилжүүлсний дараах холболт `KeyUpdate`-ийг дагаж мөрдөхгүй, нууцлалын багцын нууцлагын дээд хязгаарыг ч хянахгүй. Удаан хугацааны холболт дээд хязгаарт хүрэхээсээ өмнө өөрөө дахин байгуулах эсвэл хэрэглэгчийн төвшний TLS-д хэвээр үлдээх шаардлагатай.

## Файлын зохион байгуулалт

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` болон `KtlsState`. Үүрэгт нь тохируулан `connector.rs` (харилцагч болон серверийн эхлэл), `state.rs` (төлөвийн машин болон бичлэгийн цонх), `record/` (бичлэгийн нууцчилал-тайлалт: `mod.rs` нь чиглүүлнэ, `decrypt.rs` тайлалт, `encrypt.rs` нууцчилал), `drive.rs` (дамжуулалтын жолооч), `rw.rs` (уншилт-бичилтийн дамжуулалт), `handshake.rs` (гарын үсэг зурах, шинэчлэх болон хаах), `split.rs` (`TlsSplit` болон уншилт-бичилтийн хагас), `sni.rs` (ClientHello SNI-ийн нэмэгдэн илрүүлэлт болон хэсэгчлэн задлагч), `ktls.rs` (цөмийн ачаалал шилжүүлэх), `idle.rs` (`TlsState` болон угсрах-салах эхлэл) гэж хуваасан.
- `src/ktls.rs`: урсгалын түлхүүрийг `KtlsKey` болгон цэвэр Rust-аар хувилах код; ачаалал шилжүүлэхийг илрүүлэх болон сокет суулгах нь `AsKtlsFd` дамжуулалтын гэрээнд хамаарах тул энэ crate нь платформын багцыг нэрлэдэггүй.
- `src/error.rs`: `TlsError` болон `io::Error` руу хувилах харьцаа; `Io` хувилбар нь `hio_trait::IoError`-ийг хэвээр хадгална.
- `examples/tls_echo.rs`: гарын үсэг зурах, эргүүлэн илгээх болон хаах процессыг бүрэн харуулна; `examples/sni_resolver.rs` нь SNI-ийн задлагчийн буцаан дуудлагаар тохиргоо өгч гарын үсэг зурахыг харуулна.

## Хэрэглээ ба интерфейс

Харилцагч `TlsConnector::connect`, сервер `TlsAcceptor::accept` ашиглана. Хоёулаа `TlsIo`-г хэрэгжүүлсэн дурын урсгалыг хүлээн авч, клонлож болно; бүтээхэд өгсөн `Rc<BufPool>` нь урсгал бүрийн цонхыг хангаж, гол буфертэй хамт 1 Hz-ийн нэгэн ижил дахин сэргээлтийг ашиглана.

`TlsIo` нь энгийн бүтээгдэхүүнд `AsyncReadRentVec + AsyncWriteRentVec`-тэй адил; Linux дээр `ktls` идэвхжүүлсэн бол `AsKtlsFd` шаардлагатай. `TlsStream::get_ref` нь суурь дамжуулалтыг зээлд авна.

SNI-ийн дагуу гэрчилгээ өөрчлөгдөх үед `TlsAcceptor::accept_with_resolver`-ийг ашиглана. Энэ нь эхний ClientHello-г пул блок руу уншиж, клиентийн өгсөн хост нэрийг ашиглан тайлбарын коллбэк хүлээсний дараа тэрхүү блокийг гарын үсэг зугаанд шилжүүлнэ, ингэснээр нууцлалт өгөгдлийг давтан уншихгүй болно. Коллбэк `None` буцаах үед `TlsError::NoCertificate` алдаагаар холболтыг дуусгана.

Дараах жишээ нь `examples/sni_resolver.rs`-тэй тохирч байна:

```rust
//! Дулаагдсан TLS холболтоос SNI-ийг ашиглан серверийн тохиргоог тайлбарлана.
//!
//! Гэрчилгээг процессын дотор үүсгэж, тайлбарын коллбэк нь клиентийн өгсөн хост нэрийг харж чадна. Сервер нэг ачаалал уншсаны дараа
//! холболтыг хаана. Бүх үйл явц нь тогтвортой санах ойн дэслэгчээр ажиллана.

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

/// Өөрийн гарын үсэгтэй гэрчилгээнд агуулсан серверийн нэр.
const SERVER_NAME: &str = "tenant.example.com";

/// Клиентийн илгээсэн байтууд.
const PAYLOAD: &[u8] = b"ping";

/// Нэг өөрийн гарын үсэгтэй гэрчилгээг ашиглах клиент ба серверийн тохиргоог бүтээх.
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

`parse_client_hello_sni` нь ижил хавсралт парсерийг ил гаргана, QUIC-ийн `CRYPTO` урсгал дахин ашиглахын тулд: ClientHello-ийн гарын үсгийн биеийг (нэг байтын төрөл болон гурван байтын урт оруулаагүйгээр) оруулж, эхний DNS нэрийг уншина.

Кэшийн стратеги нь дуудагч талд хамаарна. [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) нь энэ hook-ын дээр нэг цөмт гэрчилгээний кэш саналаа.

Цөмөөр ачааллыг идэвхжүүлэхэд эхлээд түлхүүр татахыг нээх, дараа нь Linux бүрдүүлэгт `ktls` шинж чанрыг идэвхжүүлэх:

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

## Цөмд ачаалал шилжүүлэх төлөв

`TlsStream::ktls_state()` нь энэ холбоо ямар алхамд хүрснийг харуулна. `is_ktls_offloaded()` нь `ktls_state() == KtlsState::Offloaded`-тэй адил:

- `Unsupported`: Одоогоор хэрэглэгчийн төлөвийн TLS хэвээр байна — компиляцанд `ktls` байхгүй, дамжлага цэвэр дескриптор авч чадахгүй, цөмд `tls` модуль байхгүй, эсвэл хэрэглэгчийн төлөвийн автоматад арилгаагаагүй бичлэгүүд хэвээр;
- `CipherUnsupported`: Зөвшилцөн сонгосон шифрлэх багц нь цөмийн бичлэгийн форматтай биш, цөм бусад багцыг ачаалал шилжүүлж чаддаг байсан ч хэрэглэгчийн төлөвт хэвээр;
- `Offloaded`: Цөм бичлэгийн хамгаалалтыг хариуцлаа, хэрэглэгчийн төлөвийн автоматыг суллаа;
- `Failed`: Түлхүүрийн шилжүүлэг хэрэглэгчийн төлөвийн автоматыг авсан ч суулгахад амжилтгүй болж, холбоо цаашид `ConnectionAborted` алдаагаар дуусна.

`hio_trait::Cap::ktls` нь "компиляцийн болон илрүүлэх үед ашиглах боломжтой" гэдгийг илэрхийлнэ. `KtlsState` нь "энэ урсгал бодитоор ямар алхамд хүрсэн" гэдгийг илэрхийлнэ. Хоёр хэрэгслээ холиж ашиглахгүй бай. `USER_TLS_SIZE` нь нэг хэрэглэгчийн төлөвийн холбооны автоматын байтын дээд хэмжээ бөгөөд `user_tls_size` нь тухайн урсгалын одоогийн эзлэлтийг буцаана; ачаалал шилжүүлсний дараа 0 байна.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` болон `ktls_key_of_raw` нь rustls-ийн хувилбар, шифрлэх багц болон урсгалын түлхүүрийг kTLS-ийн илэрхийлэлд хөрвүүлэхийг ил гаргана; эдгээрийг зөвхөн жолоодлогын талын суулгалтын параметрүүдийг бүтээхэд ашиглана.

rustls тохиргоогод `alpn_protocols`-ийг тохируулсны дараа гарын харилцаа дуусахад тохиролцооны үр дүнг асуух боломжтой:

```rust
let proto = tls.alpn_protocol();
```

## Унших/бичихийг хуваах

Гарын харилцаа дуусахад `TlsStream`-ийг хоёр хэсэгт хувааж уншлага болон бичлэгийг тусад нь явуулах боломжтой:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` нь зөвхөн `FnOnce(S) -> (R, W)` хүлээн авдаг тул TLS давхарга тодорхой сокетийн төрлөөс хамаарахгүй, дамжуулалтыг хуваах ямар ч хаалттай функц боломжтой.

Хоёр хэсэг нь TLS төлөв болон хоёр чиглэлийн нуклээр хаалгыг хуваалцана: нууцлалт хувилбар уншихад зөвхөн унших хаалгыг эзлэх, бичлэг илгээхэд зөвхөн бичлэх хаалгыг эзлэх, нэг тал нь сүлжээ хүлээхэд нөгөө тал нь илгээхээр байсаар байна. Хэсэг бүрд `is_ktls_offloaded`, `user_tls_size` болон `alpn_protocol` саналаа өгнө. Хуваасны дараах ALPN нь нэг битийн кэшийн хариугаар илгээгдэх ба `h2`, `http/1.1`-ийн бус протокол зөвхөн хуваахын өмнө `TlsStream`-ээр мэдэгдэнэ.

Дараах бүрэн ажилладаг жишээ нь `examples/tls_echo.rs`-тэй тохирох:

```rust
//! TLS сонсогч болон TLS клиентээр дамжуулан нэг ачааллыг буцаан харуулна.
//!
//! Программ детерминист санах ойн ардаг дээр ажиллана: гэрчилгээг процессын дотор үүсгэж, хоёр талын гарын үсгийг нэг цөмт гүйцэтгэгч
//! polling-ээр урагшуулдаг тул хэвлэгдсэн ачааллын урт аливаа платформ дээр ижил байна.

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

/// Өөрийн гарын үсэгтэй гэрчилгээнд агуулсан серверийн нэр.
const SERVER_NAME: &str = "localhost";

/// Клиентийн илгээж, буцаан хүлээхийг хүлээж буй байтын тоо.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Нэг өөрийн гарын үсэгтэй гэрчилгээг ашиглах клиент ба серверийн тохиргоог бүтээх.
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
    // Сервер нэг холбоог хүлээн авч, нэг ачааллыг уншаад хэвээр нь буцаан илгээнэ.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Клиент эхлээд холбоог хаана; түүнээс өмнө эхо өгөгдлийг унших боломж хэвээр байна.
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

    // Клиентийн хаалтын мэдэгдэл серверийн уншилтыг дуусгана. Сервер дамжлийг хаахаас өмнө
    // өөрийн хаалтын мэдэгдлийг илгээнэ.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Гүйцэтгэлийн үнэлгээний дэлгэрэнгүй

${ ./bench/detail.md }
