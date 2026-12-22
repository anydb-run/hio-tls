# hio_tls

Ang TLS layer ng hio. Direktang pinapatakbo nito ang state machine na walang buffer ng [rustls](https://docs.rs/rustls), at tumatakbo ito sa anumang `AsyncReadRentVec + AsyncWriteRentVec` stream, kaya hindi na kailangan ng permanenteng 16 KB na receive at send buffer para sa bawat koneksyon.

Pagkatapos basahin ang ciphertext sa isang block ng buffer pool, ipinapasa ito nang in-place sa rustls para iproseso; direktang isinusulat ang na-decrypt na plaintext sa buffer ng caller, at kapag nagamit na nang lubusan ang block, agad itong isinasauli sa pool. Walang ginagamit na buffer block ang mga idle keep-alive na koneksyon, at humigit-kumulang 1.2 KB ang user-space state machine.

Hindi ito naka-enable bilang default. Kapag in-activate ang `ktls` sa Linux, ipinapasa ang mga key para sa pag-receive at pag-send sa kernel sa sandaling makumpleto ang handshake: inililipat ang record protection sa socket, ibinababa sa 0 ang TLS memory sa user space, at maaaring direktang gamitin ng mga zero-copy sender tulad ng `send_file` ang naka-encrypt na koneksyon. Iniuulat ng `ktls_compiled()` sa compile time kung may kakayahan ito ang kasalukuyang build, nang hindi sinusuri ang kernel.

## Pagsusuri sa performance

${ ./bench.md }

## Mga Pangunahing Tampok

- State machine na walang buffer: nagpapanatili lamang ang koneksyon ng state at key table ng rustls, at walang lumalaking double buffer para sa mga record.
- Walang ginagamit na buffer kapag idle: ang ciphertext window (`rx_buf`) at pansamantalang plaintext (`PlainBuf`) ay dalawang hiwalay na block na hinihingi ayon sa pangangailangan; kapag naubos ang laman ng bawat isa o naging idle ito, agad itong isinasauli sa `BufPool`, at bumabalik sa 0 ang `live_block_cnt`; nagsisimula sa 4 KB ang ciphertext window at lumalaki ayon sa pangangailangan.
- Record-level streaming read/write: Isang record ang binabasa at pinoproseso sa bawat pagbasa; ang malalaking buffer write ay awtomatikong hinahati sa maraming record at pinagsasama-sama para sa isang beses na pagpapadala sa loob ng isang tawag, hanggang 64 KB. Ang pinagsamang ciphertext ay isinusulat bilang isang solong pool block sa pamamagitan ng isang `write_all`. Ang natitirang plaintext mula sa maliliit na buffer ay pansamantalang iniimbak para sa susunod na pagbasa; kapag puno na rin ang temporary storage window, ang mga na-decrypt na record sa loob ng rustls ay iiwan din para sa susunod na pagbasa at hindi na maghihintay para sa pagpapadala.
- Malinis na half-close: sa user-space path, unang ipinapadala ng `shutdown` ang `close_notify` bago isara ang write direction ng pinagbabatayan; pagkatapos isara ng kabilang dulo, nagbabalik ng 0 ang pagbasa, samantalang kapag na-truncate ang koneksyon, nag-uulat ito ng `UnexpectedEof`.
- Kernel offloading: sa ilalim ng `ktls` feature, iniuulat ng `AsKtlsFd` na ginagamit sa transmission ang `ktls_supported()` at ang bare descriptor; kapag tapos na ang handshake at wala nang natitirang data, ipinapasa ang key sa `install_ktls` ng driver para i-install ang kTLS. Kung hindi ito suportado ng transmission o ng kernel, mananatili ito sa user space nang walang aberya. Hindi direktang umaasa ang crate na ito sa `hio_linux_sys`.
- Transparent na pagpapasa at zero coupling: ipinapasa ng `TlsStream` ang `AsDriverSock`, kaya maaaring direktang magsulat ang `hio_fs::send_file` sa TLS stream; hindi direktang nakakabit ang crate na ito sa idle batch-listening feature. Kapag idle na, maaaring kunin ng caller ang underlying `TcpStream` at `TlsState` gamit ang `into_parts` / `from_parts` at ipaubaya ito sa `hio_tcp::idle::IdleTcpSet` para sa pamamahala.
- ALPN negotiation: ibinabalik ng `alpn_protocol` ang application protocol na napili sa handshake; sa loob ng 16-byte compact storage, inilalagay nang inline ang mga karaniwang protocol at mga custom na protocol na hindi hihigit sa 14 na byte. Para sa mas mahahabang protocol, awtomatikong lumilipat ito sa slim-box storage, habang nananatiling buo ang `TlsStream`, `TlsSplit`, at `TlsState` kahit matapos ang kernel offloading.
- Tumpak na error reporting: direktang dala ng `TlsError::Io` ang `hio_trait::IoError`; hindi nawawala ang uri at orihinal na code ng underlying error kapag ini-map sa `io::Error`, at walang alokasyon ang conversion.
- Full-duplex split: hinahati ng `into_split_with` ang koneksyon sa `TlsReadHalf` at `TlsWriteHalf` ayon sa closure na ibinigay ng caller; pareho silang nagde-dereference sa `TlsSplit<R, W>`, na nagbabahagi ng iisang TLS state, at may tig-isang single-core gate para sa bawat direksyon, kaya sabay na umuusad ang read at write. Nagbibigay ang `TlsSplit` ng `is_ktls_offloaded`, `user_tls_size`, at `alpn_protocol`.

## Semantika Pagkatapos ng Kernel Offload

Pagkatapos ipasa sa kernel ang record protection, hindi na nagpa-parse ang user space ng anumang TLS record, kaya may tatlong pagkakaiba:

- Kinikilala at kinokonsumo ng Linux kTLS path ang 2-byte TLS `close_notify` alert. Ang `EIO` na dulot ng normal na pag-close ng peer ay malinis na kinokonverte sa EOF na `Ok(0)`, habang pinapanatili ang ibang tunay na `EIO`; ang ibang hindi naprosesong control record (tulad ng TLS 1.3 `NewSessionTicket`) ay nananatiling nakalantad sa pamamagitan ng `EIO`. Kung ang offloaded server ay binabasa ng peer gamit ang ordinaryong `recv`/`read`, dapat itong magtakda ng `send_tls13_tickets = 0`.
- Hindi kayang kusang magpadala ng kernel ng `close_notify`, kaya TCP half-close lamang ang ginagawa ng `shutdown` pagkatapos ng offload.
- Ang KeyUpdate at session-ticket cache ay pinapakawalan kasama ng user-space state machine. Ang mga record ay dine-decrypt ng kernel; hindi na bumabalik sa user space ang `KeyUpdate` at `NewSessionTicket`, at walang interface ang kTLS para mag-install ng bagong key. Kaya, pagkatapos ng offloading, hindi na sinusundan ng koneksyon ang `KeyUpdate` o ang confidentiality limit ng cipher suite; kailangang muling buuin ng mga long-lived na koneksyon ang sarili nila bago maabot ang limit, o manatili sa user-space TLS.

## Layout ng file

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract`, at `KtlsState`. Hinati ayon sa responsibilidad sa `connector.rs` (mga entry point para sa client at server), `state.rs` (state machine at record window), `record/` (pag-encrypt at pag-decrypt ng record: `mod.rs` para sa dispatch, `decrypt.rs` para sa decryption, `encrypt.rs` para sa encryption), `drive.rs` (transmission driver), `rw.rs` (read at write transmission), `handshake.rs` (handshake, refresh, at close), `split.rs` (`TlsSplit` at read/write halves), `sni.rs` (incremental na pag-sniff ng ClientHello SNI at slice parser), `ktls.rs` (kernel offloading), at `idle.rs` (mga entry point para sa `TlsState` at disassembly/reassembly).
- `src/ktls.rs`: purong Rust na conversion mula sa traffic key patungong `KtlsKey`; ang offloading detection at socket installation ay bahagi ng `AsKtlsFd` transmission contract, at hindi pinapangalanan ng crate na ito ang mga platform package.
- `src/error.rs`: `TlsError` at ang mapping nito sa `io::Error`; pinapanatili ng `Io` variant ang `hio_trait::IoError` nang walang pagbabago.
- `examples/tls_echo.rs`: kumpletong demonstrasyon ng handshake, echo, at close; `examples/sni_resolver.rs`: demonstrasyon ng handshake na kumukuha ng configuration mula sa SNI resolution callback.

## Paggamit at mga interface

Ginagamit ng client ang `TlsConnector::connect`, habang ginagamit naman ng server ang `TlsAcceptor::accept`. Parehong tumatanggap ang mga ito ng anumang stream na nagpapatupad ng `TlsIo`, at parehong maaaring i-clone; ang `Rc<BufPool>` na ipinapasa sa construction ay nagbibigay ng window para sa bawat stream at nakikibahagi sa iisang 1 Hz na recycling pool kasama ng core buffer.

Sa ordinaryong build, katumbas ng `TlsIo` ang `AsyncReadRentVec + AsyncWriteRentVec`; sa Linux at kapag naka-enable ang `ktls`, kailangan din nito ang `AsKtlsFd`. Hinihiram ng `TlsStream::get_ref` ang underlying transmission.

Gamitin ang `TlsAcceptor::accept_with_resolver` kapag nagbabago ang sertipiko kasabay ng SNI. Binabasa nito ang unang ClientHello sa isang pooled block, naghihintay sa resolver callback gamit ang hostname na ibinigay ng client, at pagkatapos ay ipinapasa ang parehong block sa handshake, kaya hindi na kailangang basahin ulit ang ciphertext. Kapag nagbalik ang callback ng `None`, tinatapos nito ang koneksyon gamit ang `TlsError::NoCertificate`.

Ang sumusunod na halimbawa ay tumutugma sa `examples/sni_resolver.rs`:

```rust
//! Binabasa ang server configuration mula sa SNI ng isang simulated TLS connection.
//!
//! Ang sertipiko ay binubuo sa loob ng proseso; nakikita ng resolver callback ang hostname na ibinigay ng client, at pagkatapos basahin ng server ang isang payload
//! isinasara nito ang koneksyon. Ang buong proseso ay tumatakbo sa isang deterministic memory backend.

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

/// Pangalan ng server na dala ng self-signed na sertipiko.
const SERVER_NAME: &str = "tenant.example.com";

/// Mga byte na ipinadala ng client.
const PAYLOAD: &[u8] = b"ping";

/// Bumubuo ng mga configuration para sa client at server na gumagamit ng parehong self-signed na sertipiko.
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

Inilalantad ng `parse_client_hello_sni` ang parehong slice parser para magamit muli ng `CRYPTO` stream ng QUIC: tinatanggap nito ang handshake body ng ClientHello (hindi kasama ang isang-byte na type at tatlong-byte na length) at binabasa ang unang DNS name.

Ang cache strategy ay responsibilidad ng tumatawag; nagbibigay ang [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ng single-core certificate cache sa ibabaw ng hook na ito.

Para paganahin ang kernel offload, buksan muna ang key extraction, at pagkatapos ay paganahin ang `ktls` feature sa build ng Linux:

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

## Estado ng kernel offloading

Ibinibigay ng `TlsStream::ktls_state()` kung hanggang saang hakbang na ang koneksyong ito, at ang `is_ktls_offloaded()` ay katumbas ng `ktls_state() == KtlsState::Offloaded`:

- `Unsupported`: nasa user-space TLS pa rin ito—walang `ktls` sa build, hindi makakuha ng raw descriptor ang transport, wala ang `tls` module sa kernel, o may mga hindi pa na-clear na record na hawak pa ng user-space state machine;
- `CipherUnsupported`: walang kernel record format ang napagkasunduang cipher suite; kahit kayang mag-offload ang kernel ng ibang suite, mananatili ito sa user-space;
- `Offloaded`: kinontrol na ng kernel ang record protection, at pinalaya na ang user-space state machine;
- `Failed`: kinuha na ng key exchange ang user-space state machine ngunit nabigo ang pag-install; mula rito, mag-uulat ang koneksyon ng error na `ConnectionAborted`.

Ang `hio_trait::Cap::ktls` ay tumutukoy sa "kung ano ang available sa compile time at detection time," habang ang `KtlsState` ay tumutukoy sa "kung hanggang saang hakbang na talaga ang stream na ito"; huwag paghaluin ang dalawa. Ang `USER_TLS_SIZE` ay ang maximum na bilang ng byte para sa isang user-space connection state machine; ibinabalik ng `user_tls_size` ang kasalukuyang ginagamit ng stream, na nagiging 0 pagkatapos ng offloading.

Inilalantad ng `ktls_version`, `ktls_cipher`, `ktls_key_of_secret`, at `ktls_key_of_raw` ang conversion mula sa bersyon, cipher suite, at traffic key ng rustls patungo sa representasyon ng kTLS; ginagamit lamang ang mga ito sa pagbuo ng mga installation parameter sa driver side.

Pagkatapos itakda ang `alpn_protocols` sa configuration ng rustls, maaari nang i-query ang resulta ng negosasyon pagkatapos ng handshake:

```rust
let proto = tls.alpn_protocol();
```

## Paghahati ng Pagbasa at Pagsulat

Pagkatapos ng handshake, maaaring hatiin ang `TlsStream` sa dalawang bahagi upang magpatuloy nang hiwalay ang pagbasa at pagsulat:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Tumatanggap lamang ang `into_split_with` ng isang `FnOnce(S) -> (R, W)`, kaya hindi umaasa ang TLS layer sa partikular na uri ng socket, at magagamit ang anumang closure na kayang hatiin ang transport.

Magkabahagi ang dalawang bahagi ng TLS state at ng mga single-core gate para sa dalawang direksiyon: ang pagbasa ng ciphertext ay gumagamit lamang ng read gate, ang pagpapadala ng mga record ay gumagamit lamang ng write gate, at habang naghihintay sa network ang isang panig, maaari pa ring magpadala ang kabilang panig. Nagbibigay ang bawat bahagi ng `is_ktls_offloaded`, `user_tls_size`, at `alpn_protocol`. Pagkatapos hatiin, sinasagot ang ALPN mula sa cache na isang byte; ang mga protocol maliban sa `h2` at `http/1.1` ay iniulat lamang ng `TlsStream` bago ang paghahati.

Ang sumusunod na kumpleto at mapapatakbong halimbawa ay tumutugma sa `examples/tls_echo.rs`:

```rust
//! Nag-e-echo ng isang payload sa pamamagitan ng isang TLS listener at TLS client.
//!
//! Tumatakbo ang programa sa isang deterministic memory backend: ang sertipiko ay binubuo sa loob ng proseso, at ang handshake sa magkabilang dulo ay isinasagawa ng isang single-core executor
//! sa pamamagitan ng polling, kaya pareho ang haba ng payload na nai-print sa anumang platform.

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

/// Pangalan ng server na dala ng self-signed na sertipiko.
const SERVER_NAME: &str = "localhost";

/// Bilang ng byte na ipinadala ng client at inaasahang ma-e-echo pabalik.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Bumubuo ng mga configuration para sa client at server na gumagamit ng parehong self-signed na sertipiko.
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
    // Tumatanggap ang server ng isang koneksyon, nagbabasa ng isang payload, at ini-echo ito pabalik nang walang pagbabago.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // Unang nagsasara ang client; bago ito mangyari, mababasa pa rin ang na-echo na data.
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

    // Ang close notification ng client ang nagtatapos sa pagbabasa ng server; bago isara ang transport,
    // magpapadala rin ang server ng sarili nitong close notification.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## Detalye ng pagsusuri sa performance

${ ./bench/detail.md }
