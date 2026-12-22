# hio_tls

hio-ի TLS շերտը։ Այն անմիջականորեն գործարկում է [rustls](https://docs.rs/rustls)-ի առանց բուֆերի վիճակային մեքենան՝ աշխատելով ցանկացած `AsyncReadRentVec + AsyncWriteRentVec` հոսքի վրա և այլևս յուրաքանչյուր կապի համար մշտապես չի պահպանում 16 KB չափի ստացման ու փոխանցման բուֆերներ։

Դարձվածագիրը ներգրավվում է բուֆերային պոուլի բլոկ, հետո այն անմիջապես հանձնվում է rustls-ին մշակման համար, և վերծանված բաց տեքստը անմիջապես գրվում է կոչողի բուֆերին. Բլոկն առաջին իսկ առիթով ամբողջությամբ վերադարձվում է պոուլ. Վարքագծային պահպանման կապերը չեն գրանցում որևէ բուֆերային բլոկ, իսկ օգտատերի դիմացկուն վիճակների մեքենան կազմում է մոտ 1.2 KB։

Դիֆոլտային կարգավորմամբ հատկությունը անջատված է։ Linux-ում `ktls`-ը միացնելուց հետո, հենց որ համաձայնեցումն ավարտվում է, ստացման ու փոխանցման բանալիները փոխանցվում են միջուկին․ տվյալների պաշտպանությունը տեղափոխվում է սոկետի մեջ, օգտատիրոջ վիճակում TLS-ի հիշողությունը նվազում է մինչև 0, իսկ `send_file`-ի նման զրոյական պատճենմամբ փոխանցիչները կարող են անմիջապես աշխատել արդեն շիֆրված կապի վրա։ `ktls_compiled()`-ը կազմման ժամանակ հաղորդում է, թե արդյոք տվյալ կառուցումն ունի այս հնարավորությունը՝ առանց միջուկը հետազոտելու։

## Գործնական արդյունավետության փորձարկում

${ ./bench.md }

## Հիմնական բնութագրեր

- Անբուֆերային վիճակների մեքենա։ Կապը պահպանում է միայն rustls-ի վիճակն ու բանալիների տեղեկատուրը, գրառման աճման ենթակա երկուական բուֆեր չունի։
- Վարքագծային զուտ զբաղվածություն։ Դարձվածագրային պատուհանը (`rx_buf`) և ժամանակավոր բաց տեքստը (`PlainBuf`) երկու առանձին բլոկներ են, որոնք ձեռք են բերվում պահանջի համաձայն։ Դրանք անմիջապես վերադարձվում են `BufPool`, երբ դատարկվում են կամ անգործ են դառնում, իսկ `live_block_cnt` վերադառնում է 0-ի. Դարձվածագրային պատուհանը աճում է պահանջի համաձայն՝ սկսած 4 KB-ից։
- Մակարդակային հոսքային կարդացում/գրում․ մեկ կարդացման ընթացքում մշակվում է մեկ գրառում, իսկ մեծ բուֆերով գրման դեպքում տվյալներն ինքնաբերաբար բաժանվում են մի քանի գրառումների և մեկ կանչի շրջանակում խմբավորված ուղարկվում՝ առավելագույնը 64 KB ծավալով։ Խմբավորված գաղտնագրված տվյալները որպես մեկ պուլային բլոկ գրվում են մեկ `write_all` կանչով, իսկ փոքր բուֆերում մնացած բաց գրությունը ժամանակավորապես պահվում է մինչև հաջորդ կարդացումը։ Երբ ժամանակավոր պահմանի պատուհանը նույնպես լրանում է, rustls-ում արդեն ապակոդավորված գրառումները մնում են մինչև հաջորդ կարդացումը և չեն սպասում փոխանցմանը։
- Մաքուր կիսականգնում։ Օգտատիրոջ դիմացկուն ուղու `shutdown` առաջ է ուղարկում `close_notify`, այնուհետև անջատում ներքևի գրման ուղղությունը. Պատասխանատուի կողմից անջատելուց հետո ընթերցումը վերադարձնում է 0, իսկ կրճատման դեպքում հայտարարում է `UnexpectedEof`։
- Միջուկային բեռի թեթևացում․ `ktls` հատկության դեպքում փոխանցման `AsKtlsFd`-ը հաղորդում է `ktls_supported()`-ի արդյունքն ու կոշտ դեսկրիպտորը։ Համաձայնեցումն ավարտվելուց և մնացորդային տվյալներ չլինելու դեպքում բանալիները փոխանցվում են դրայվերի `install_ktls`-ին, որը տեղադրում է kTLS-ը։ Եթե փոխանցումը կամ միջուկը չեն աջակցում դրան, համակարգը սահուն կերպով մնում է օգտատիրոջ վիճակում։ Այս crate-ն անմիջականորեն կախված չէ `hio_linux_sys`-ից։
- Թափանցիկ փոխանցում և զրոյական կապակցում․ `TlsStream`-ը փոխանցում է `AsDriverSock`-ը, իսկ `hio_fs::send_file`-ը կարող է անմիջապես գրել TLS հոսքի վրա։ Այս crate-ն անմիջականորեն կապակցված չէ անգործ խմբային լսման հատկության հետ․ կանչող կողմը անգործության ժամանակ կարող է `into_parts` / `from_parts` միջոցով վերադարձնել հիմքում գտնվող `TcpStream`-ն ու `TlsState`-ը և դրանք հանձնել `hio_tcp::idle::IdleTcpSet`-ին կառավարման համար։
- ALPN համաձայնեցում․ `alpn_protocol`-ը վերադարձնում է համաձայնեցման ընտրված կիրառական արձանագրությունը։ 16 բայթի կոմպակտ ներկառուցված պահոցում տեղավորվում են հաճախ օգտագործվող արձանագրությունները և առավելագույնը 14 բայթից երկար չլինող հատուկ արձանագրությունները, իսկ չափազանց երկար արձանագրություններն ինքնաբերաբար տեղափոխվում են թույլ պահոց։ `TlsStream`-ը, `TlsSplit`-ը և `TlsState`-ը միջուկային բեռի թեթևացումից հետո նույնպես ամբողջությամբ պահպանվում են։
- Սխալների ինքնության պահպանում․ `TlsError::Io`-ն անմիջականորեն պարունակում է `hio_trait::IoError`-ը։ Հիմքում գտնվող սխալների տեսակներն ու սկզբնական կոդերը `io::Error`-ի վրա արտապատկերելիս չեն կորչում, իսկ արտապատկերումը պահանջում չէ հիշողության հատկացում։
- Լրիվ երկկողմանի բաժանում․ `into_split_with`-ը կանչող կողմի տրամադրած փակման հիման վրա կապը բաժանում է `TlsReadHalf`-ի և `TlsWriteHalf`-ի։ Երկուսն էլ դեռևցվում են դեպի `TlsSplit<R, W>`, կիսվում են TLS-ի նույն վիճակով, իսկ յուրաքանչյուր ուղղության համար կա մեկ միամիջուկային դարպաս, ուստի կարդումն ու գրումը կարող են միաժամանակ առաջ շարժվել։ `TlsSplit`-ը տրամադրում է `is_ktls_offloaded`, `user_tls_size` և `alpn_protocol`։

## Միջուկային ապաբեռնելուց հետո սեմանտիկան

Երբ գրառման պաշտպանությունը հանձնվում է միջուկին, օգտատիրոջ դիմացկունը այլև չի վերծանում TLS գրառումներ, ինչի արդյունքում առաջանում են երեք տարբերություն.

- Linux kTLS-ի ուղին ճանաչում և սպառում է TLS-ի 2 բայթանոց `close_notify` ահազանգը՝ հեռակա կողմի սովորական փակումից առաջացած `EIO`-ն մաքուր կերպով վերածելով EOF-ի՝ `Ok(0)`-ի, մինչդեռ մյուս իրական `EIO`-ները պահպանում է։ Մնացած չմշակված կառավարման պակետները, օրինակ՝ TLS 1.3-ի `NewSessionTicket`-ը, դեռևս բացահայտվում են `EIO` միջոցով։ Բեռի թեթևացումից հետո, եթե սերվերը հեռակա կողմի կողմից սովորական `recv`/`read` կանչերով է կարդում, պետք է կարգավորել `send_tls13_tickets = 0`։
- Միջուկը չի կարողանում ակտիվ կերպով ուղարկել `close_notify`։ Ապաբեռնված `shutdown` իրականացնում է միայն TCP կիսականգնում։
- `KeyUpdate`-ն ու նստատեղի տոմսերի պահոցը ազատվում են օգտատիրոջ վիճակային մեքենայի հետ միասին։ Միջուկը ապակոդավորում է պակետները, իսկ `KeyUpdate`-ն ու `NewSessionTicket`-ը չեն վերադառնում օգտատիրոջ վիճակ, և kTLS-ը նոր բանալիներ տեղադրելու միջոց չունի։ Հետևաբար բեռի թեթևացումից հետո կապը չի հետևում `KeyUpdate`-ներին և չի վերահսկում գաղտնագրման համախմբերի գաղտնիության սահմանափակումները։ Երկարատև կապերը պետք է ինքնուրույն վերակառուցվեն սահմանափակմանը հասնելուց առաջ կամ մնան օգտատիրոջ TLS-ում։

## Ֆայլերի դասավորությունը

- `src/stream/`․ `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` և `KtlsState`։ Ըստ պարտականությունների բաժանված է `connector.rs`-ի (հաճախորդի և սերվերի մուտքային կետեր), `state.rs`-ի (վիճակային մեքենա և պակետների պատուհան), `record/`-ի (պակետների շիֆրում ու ապակոդավորում․ `mod.rs`-ը բաշխում է, `decrypt.rs`-ը՝ ապակոդավորում, `encrypt.rs`-ը՝ շիֆրում), `drive.rs`-ի (փոխանցման դրայվեր), `rw.rs`-ի (կարդում ու գրում), `handshake.rs`-ի (համաձայնեցում, թարմացում և փակում), `split.rs`-ի (`TlsSplit`-ը և կարդման ու գրման կիսամասերը), `sni.rs`-ի (ClientHello SNI-ի աստիճանական հետազոտում և կտորների վերլուծիչ), `ktls.rs`-ի (միջուկային բեռի թեթևացում) և `idle.rs`-ի (`TlsState`-ի ու կառուցման/քանդման մուտքային կետեր)։
- `src/ktls.rs`․ հոսքի բանալիներից դեպի `KtlsKey`-ի՝ զուտ Rust-ով արտապատկերում։ Բեռի թեթևացման հետազոտությունն ու սոկետի տեղադրումը պատկանում են `AsKtlsFd` փոխանցման պայմանագրին․ այս crate-ը հարթակային փաթեթներին անուն չի տալիս։
- `src/error.rs`․ `TlsError`-ը և դրա արտապատկերումը դեպի `io::Error`։ `Io` տարբերակը անփոփոխ պահպանում է `hio_trait::IoError`-ը։
- `examples/tls_echo.rs`․ համաձայնեցման, էխոյի և փակման ամբողջական ցուցադրություն։ `examples/sni_resolver.rs`-ը ցուցադրում է համաձայնեցում, որի կարգավորումները տրամադրվում են SNI-ի վրա հիմնված հետկանչով։

## Օգտագործում և ինտերֆեյսներ

Հաճախորդը օգտագործում է `TlsConnector::connect`, իսկ սերվերը՝ `TlsAcceptor::accept`։ Երկուսն էլ ընդունում են ցանկացած `TlsIo` իրացնող հոսք և կարող են կլոնավորվել։ Կառուցման ժամանակ փոխանցվող `Rc<BufPool>`-ը տրամադրում է յուրաքանչյուր հոսքի պատուհան՝ հիմնական բուֆերի հետ կիսվելով նույն՝ 1 Hz-ով վերականգնվող հավաքածուով։

`TlsIo`-ն սովորական կառուցման դեպքում համարժեք է `AsyncReadRentVec + AsyncWriteRentVec`-ին։ Linux-ում և `ktls`-ը միացված լինելու դեպքում այն նաև պահանջում է `AsKtlsFd`։ `TlsStream::get_ref`-ը վարձակալում է հիմքում գտնվող փոխանցումը։

Երբ հավատարմագիրը փոխվում է SNI-ի հետ, օգտագործեք `TlsAcceptor::accept_with_resolver`-ը։ Այն առաջին ClientHello-ն կարդում է պուլային բլոկի մեջ, սպասում է հանգուցման հետդարձ կանչին՝ օգտագործելով հաճախորդի ներկայացրած հոստի անունը, ապա նույն բլոկը փոխանցում է ձեռքի համաձայնեցմանը, ուստի գաղտնագրված տվյալները կրկին չեն կարդացվում։ Երբ հետդարձ կանչը վերադարձնում է `None`, կապը ավարտվում է `TlsError::NoCertificate`-ով։

Ստորև բերված օրինակը համապատասխանում է `examples/sni_resolver.rs`-ին․

```rust
//! SNI-ից՝ մոդելավորված TLS կապի միջոցով, հանգուցում է սերվերի կարգավորումը։
//!
//! Հավատարմագիրը ստեղծվում է պրոցեսի ներսում, իսկ հանգուցման հետդարձ կանչը կարող է տեսնել հաճախորդի ներկայացրած հոստի անունը․ սերվերը կարդում է մեկ բեռնվածք և
//! փակում կապը։ Ամբողջ գործընթացը կատարվում է որոշակիության հիշողության հետնաբազայի վրա։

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

/// Ինքնագրված հավատարմագրով փոխանցվող սերվերի անունը։
const SERVER_NAME: &str = "tenant.example.com";

/// Հաճախորդի ուղարկած բայթերը։
const PAYLOAD: &[u8] = b"ping";

/// Նույն ինքնագրված հավատարմագրի հաճախորդի և սերվերի կարգավորումների կառուցումը։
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

`parse_client_hello_sni`-ը բացում է նույն սլայսային հանգուցիչը՝ QUIC-ի `CRYPTO` հոսքերի կրկնակի օգտագործման համար․ այն ընդունում է ClientHello-ի ձեռքի համաձայնեցման մարմինը՝ առանց մեկ բայթային տեսակի և երեք բայթային երկարության, և կարդում առաջին DNS անունը։

Կաշվածքի ռազմավարությունը կարգավորում է կանչող կողմը, իսկ [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)-ն այս կախոցի հիման վրա ապահովում է մեկուլային հավատարմագրերի կաշվածք։

Միջուկային ապաբեռնումն ակտիվացնելու համար առաջ պետք է անջատել բանալիների հանվածքը, այնուհետև ակտիվացնել `ktls` հատկությունը Linux կառուցման ժամանակ.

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

## Միջուկային բեռի իջեցման վիճակներ

`TlsStream::ktls_state()`-ը ցույց է տալիս, թե այս կապը որ փուլին է հասել, իսկ `is_ktls_offloaded()`-ը համարժեք է `ktls_state() == KtlsState::Offloaded`-ին․

- `Unsupported`․ ներկայումս դեռ օգտատերային TLS է՝ կառուցման մեջ բացակայում է `ktls`-ը, փոխանցումը չի կարողանում ստանալ մերկ դեսկրիպտոր, միջուկում բացակայում է `tls` մոդուլը, կամ օգտատերային մեքենան դեռ պահում է չդատարկված գրառումներ․
- `CipherUnsupported`․ համաձայնեցված գաղտնագրման համախումբը միջուկային գրառման ձևաչափ չունի, ուստի, նույնիսկ եթե միջուկը կարող է բեռ իջեցնել այլ համախմբերի համար, կապը մնում է օգտատերային վիճակում․
- `Offloaded`․ միջուկը ստանձնել է գրառումների պաշտպանությունը, իսկ օգտատերային մեքենան արդեն ազատվել է․
- `Failed`․ բանալիների փոխանցումն արդեն վերցրել է օգտատերային մեքենան, սակայն տեղադրումը ձախողվել է, և այսուհետ կապը հաղորդում է `ConnectionAborted` սխալ։

`hio_trait::Cap::ktls`-ը նկարագրում է «կազմման և հայտնաբերման ժամանակ հասանելիությունը», իսկ `KtlsState`-ը՝ «այս հոսքի իրական հասած փուլը»․ դրանք չպետք է շփոթել։ `USER_TLS_SIZE`-ը օգտատերային կապի մեքենայի բայթային առավելագույն չափն է, իսկ `user_tls_size`-ը վերադարձնում է այս հոսքի ներկայիս զբաղեցրած չափը, որը բեռի իջեցումից հետո 0 է։

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` և `ktls_key_of_raw`-ը բացում են rustls-ի տարբերակը, գաղտնագրման համախումբը և երթևեկության բանալիները՝ kTLS-ի ներկայացման փոխակերպման համար․ դրանք օգտագործվում են միայն շարժիչային կողմի տեղադրման պարամետրերի կառուցման ժամանակ։

`alpn_protocols` կարգավորելուց հետո rustls կարգավորման մեջ, հանդիպումն ամբողջանալիս կարելի է ստուգել փոխանակման արդյունքը.

```rust
let proto = tls.alpn_protocol();
```

## Ընթերցման և գրման բաժանում

Հանդիպումն ամբողջանալիս `TlsStream`-ը կարելի է բաժանել երկու մասի, որպեսզի ընթերցումն ու գրումը զարգանան առանձին.

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` վերցնում է միայն մեկ `FnOnce(S) -> (R, W)` փակագիծ, հետևաբար TLS հարթակը չի կախված կոնկրետ շունչի տեսակից, և կարող է օգտագործել ցանկացած փակագիծ, որը կարողանում է տեղափոխումը բաժանել։

Երկու մասերն էլ ընդհանրապես են TLS վիճակը և երկու ուղղությունների միջուկային դարպասները. Դարձվածագրի ընթերցումը զբաղեցնում է միայն ընթերցման դարպասը, իսկ գրառման ուղարկումը՝ գրման դարպասը. Մի ծայրի պահանջարկը ցանցի հետ հերթականության մեջ գտնվելիս մյուսն այլև կարող է ուղարկել։ Ամեն մասն առաջարկում է `is_ktls_offloaded`, `user_tls_size` և `alpn_protocol`։ Բաժանելուց հետո ALPN-ին պատասխանում է մեկ բայթի թողարկումը, իսկ `h2` և `http/1.1`-ից դեպի այլ նախագծեր պատասխանվում են միայն բաժանելուց առաջ `TlsStream`-ի կողմից։

Ահա ամբողջական և գործող նմուշը, որը համապատասխանում է `examples/tls_echo.rs`-ին.

```rust
//! TLS լսարանի և TLS հաճախորդի միջոցով արտացոլում է մեկ բեռնվածք։
//!
//! Ծրագիրը գործում է որոշակիության հիշողության հետնաբազայի վրա․ հավատարմագիրը ստեղծվում է պրոցեսի ներսում, իսկ երկու կողմերի ձեռքի համաձայնեցումները
//! շարունակվում են մեկուլային կատարողի կողմից՝ փոլինգի միջոցով, ուստի տպվող բեռնվածքի երկարությունը բոլոր հարթակներում նույնն է։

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

/// Ինքնագրված հավատարմագրով փոխանցվող սերվերի անունը։
const SERVER_NAME: &str = "localhost";

/// Բայթերի քանակը, որը հաճախորդն ուղարկում է և ակնկալում է ստանալ հետ։
const PAYLOAD_LEN: usize = 64 * 1024;

/// Նույն ինքնագրված հավատարմագրի հաճախորդի և սերվերի կարգավորումների կառուցումը։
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
    // Սերվերն ընդունում է մեկ կապ, կարդում մեկ բեռնվածք և այն նույն կերպ արտացոլում։
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Հաճախորդը փակվում է առաջինը․ մինչ այդ արտացոլված տվյալները դեռ կարելի է կարդալ։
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

    // Հաճախորդի փակման ծանուցումն ավարտում է սերվերի կարդումը, և սերվերը, փոխանցման փակումից առաջ,
    // հայտնում է իր փակման մասին։
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Փորձարկման մանրամասներ

${ ./bench/detail.md }
