# hio_tls

hio の TLS 層です。[rustls](https://docs.rs/rustls) のバッファなしステートマシンを直接駆動し、任意の `AsyncReadRentVec + AsyncWriteRentVec` ストリーム上で動作します。接続ごとに 16 KB の送受信バッファを常駐させる必要がなくなりました。

暗号文がバッファプールの 1 ブロックに読み込まれると、その場で rustls に渡して処理します。復号された平文は呼び出し元のバッファに直接書き込まれ、ブロックが使い切られれば即座にプールへ返却されます。アイドル状態のキープアライブコネクションはバッファブロックを一切占有せず、ユーザーランドの状態機械は約 1.2 KB です。

既定ではこの機能は有効になっていません。Linux で `ktls` を有効にすると、ハンドシェイクが完了するや否や送受信キーがカーネルに渡されます。記録の保護はソケットに移され、ユーザー空間の TLS メモリは 0 に減少し、`send_file` などのゼロコピー送信手段は暗号化済みの接続に直接作用できます。`ktls_compiled()` は、カーネルを検出するのではなく、コンパイル時に現在のビルドがこの機能を備えているかどうかを報告します。

## パフォーマンス評価

${ ./bench.md }

## 主な特長

- バッファレス状態機械：コネクションは rustls の状態と鍵スケジュールのみを保持し、拡張可能なレコード用ダブルバッファを持ちません。
- アイドル時のゼロ占有：暗号文ウィンドウ（`rx_buf`）と一時退避用平文（`PlainBuf`）は、それぞれ独立したオンデマンド申請ブロックです。各々が排空されたりアイドルになったりすると即座に `BufPool` へ返却され、`live_block_cnt` は 0 に戻ります。暗号文ウィンドウは 4 KB を起点にオンデマンドで拡張されます。
- レコード単位のストリーム読み書き：1回の読み取りで1つのレコードを処理し、大容量バッファでの書き込みは自動的に複数のレコードに分割され、1回の呼び出し内で最大64 KBまでまとめて送信されます。まとめられた暗号文は1つのプールブロックとして1回の `write_all` で書き出され、小容量バッファに残った平文は次の読み取りまで一時保存されます。一時保存ウィンドウも満杯になった場合、rustls 内で既に復号済みのレコードも同様に次の読み取りまで残され、転送を待機することはありません。
- クリーンなハーフクローズ：ユーザーランド経路の `shutdown` はまず `close_notify` を送信し、それから下層の書き込み方向をクローズします。対側がクローズした後、読み取りは 0 を返し、切り詰められた場合は `UnexpectedEof` が報告されます。
- カーネルへのオフロード：`ktls` 機能下では、転送を行う `AsKtlsFd` が `ktls_supported()` と生の記述子を報告します。ハンドシェイクが完了し、残余データがない場合にキーをドライバの `install_ktls` に渡し、ドライバが kTLS をインストールします。転送やカーネルが対応していない場合は、シームレスにユーザー空間にとどまります。本 crate は `hio_linux_sys` に直接依存しません。
- 透過転送とゼロ結合：`TlsStream` は `AsDriverSock` をフォワードするため、`hio_fs::send_file` を TLS ストリームに直接書き込むことができます。本 crate はアイドル時のバッチリッスン機能に直接結合しておらず、呼び出し側はアイドル時に `into_parts` / `from_parts` を介して基盤の `TcpStream` と `TlsState` を取り出し、`hio_tcp::idle::IdleTcpSet` に委譲できます。
- ALPN ネゴシエーション：`alpn_protocol` はハンドシェイクで選択されたアプリケーションプロトコルを返します。16 バイトのコンパクトなストレージに、一般的なプロトコルおよび 14 バイト以内のカスタムプロトコルをインラインで格納し、それより長いプロトコルは自動的にスリムなストレージにフォールバックします。`TlsStream`、`TlsSplit`、`TlsState` はカーネルへのオフロード後も完全に保持されます。
- エラーの忠実性：`TlsError::Io` は `hio_trait::IoError` を直接保持します。基盤となるエラーの種類と元のコードは、`io::Error` へマッピングされる際に失われず、変換時に割り当ても発生しません。
- 全二重分割：`into_split_with` は呼び出し側が提供するクロージャに従って接続を `TlsReadHalf` と `TlsWriteHalf` に分割します。両方とも `TlsSplit<R, W>` にデリファレンスされ、同じ TLS ステートを共有します。各方向に単一のコアゲートが設けられ、読み取りと書き込みを同時に進行できます。`TlsSplit` は `is_ktls_offloaded`、`user_tls_size`、`alpn_protocol` を提供します。

## カーネルオフロード後のセマンティクス

レコード保護がカーネルに引き渡された後、ユーザーランドでは TLS レコードの解析を一切行わないため、3 つの差異が生じます。

- Linux kTLS パスは 2 バイトの TLS `close_notify` アラートを識別して消費し、相手側の正常なクローズによって生じる `EIO` を EOF の `Ok(0)` にきれいに収束させ、その他の実際の `EIO` は保持します。その他の未処理の制御レコード（TLS 1.3 の `NewSessionTicket` など）は引き続き `EIO` を介して公開されます。オフロード後のサーバー側で、相手側が通常の `recv`/`read` を使用して読み取る場合は、`send_tls13_tickets = 0` を設定する必要があります。
- カーネルは能動的に `close_notify` を送信できないため、オフロード後の `shutdown` は TCP ハーフクローズのみを行います。
- KeyUpdate とセッションチケットのキャッシュは、ユーザー空間のステートマシンとともに解放されます。カーネルがレコードを復号するため、`KeyUpdate` や `NewSessionTicket` がユーザー空間に戻ることはなく、kTLS には新しいキーをインストールするインターフェースもありません。そのため、オフロード後の接続は `KeyUpdate` に追随せず、暗号スイートの機密性上限も追跡しません。長期接続では、上限に達する前に自身で再構築するか、ユーザー空間の TLS に保持する必要があります。

## ファイルレイアウト

- `src/stream/`：`TlsConnector`、`TlsAcceptor`、`TlsStream`、`TlsReadHalf`、`TlsWriteHalf`、`TlsIo`、`SecretExtract`、`KtlsState`。責務に応じて `connector.rs`（クライアントとサーバーのエントリ）、`state.rs`（ステートマシンと記録ウィンドウ）、`record/`（記録の暗号化・復号：`mod.rs` が分岐、`decrypt.rs` が復号、`encrypt.rs` が暗号化）、`drive.rs`（転送ドライバ）、`rw.rs`（読み書き転送）、`handshake.rs`（ハンドシェイク、フラッシュ、クローズ）、`split.rs`（`TlsSplit` と読み書きの半部）、`sni.rs`（インクリメンタルな ClientHello SNI スニッフィングとスライスパーサー）、`ktls.rs`（カーネルへのオフロード）、`idle.rs`（`TlsState` と組み立て・分解のエントリ）に分割されています。
- `src/ktls.rs`：トラフィックキーから `KtlsKey` への純粋な Rust による変換。オフロードの検出とソケットへのインストールは `AsKtlsFd` 転送契約に属し、本 crate はプラットフォームパッケージに名前を付けません。
- `src/error.rs`：`TlsError` と `io::Error` へのマッピング。`Io` バリアントは `hio_trait::IoError` をそのまま保持します。
- `examples/tls_echo.rs`：ハンドシェイク、エコー、クローズの完全なデモ。`examples/sni_resolver.rs`：SNI 解析コールバックによって設定を提供するハンドシェイクのデモ。

## 使用法とインターフェース

クライアントは `TlsConnector::connect` を、サーバーは `TlsAcceptor::accept` を使用します。どちらも `TlsIo` を実装する任意のストリームを受け取り、クローン可能です。構築時に渡される `Rc<BufPool>` は各ストリームのウィンドウを提供し、コアバッファと同一の 1 Hz リサイクルを共有します。

`TlsIo` は通常ビルドでは `AsyncReadRentVec + AsyncWriteRentVec` と等価です。Linux で `ktls` が有効な場合は、さらに `AsKtlsFd` が要求されます。`TlsStream::get_ref` は基盤の転送層を借用します。

SNI に従って証明書が変化する場合は `TlsAcceptor::accept_with_resolver` を使用します。このメソッドは最初の ClientHello をプール化されたブロックに読み込み、クライアントが指定したホスト名でリゾルバコールバックを待機し、その後同じブロックをハンドシェイクに引き継ぐため、暗号化データの読み込みを繰り返しません。コールバックが `None` を返した場合、`TlsError::NoCertificate` で接続を閉じます。

以下の例は `examples/sni_resolver.rs` に対応します：

```rust
//! 模擬 TLS 接続の SNI からサーバー設定を解析します。
//!
//! 証明書はプロセス内で生成され、リゾルバコールバックはクライアントが指定したホスト名を確認できます。サーバーはペイロードを読み込んだ後、
//! 接続を閉じます。全プロセスは決定的なメモリバックエンド上で動作します。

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

/// 自己署名証明書に付随するサーバー名。
const SERVER_NAME: &str = "tenant.example.com";

/// クライアントが送信するバイト列。
const PAYLOAD: &[u8] = b"ping";

/// 同じ自己署名証明書を用いたクライアントとサーバーの構成を構築します。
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

`parse_client_hello_sni` は同じスライサーパーを公開し、QUIC の `CRYPTO` ストリームでの再利用を可能にします：ClientHello のハンドシェイクボディ（1 バイトのタイプと 3 バイトの長さを含むもの）を渡すと、最初の DNS 名を読み取ります。

キャッシュ戦略は呼び出し側の責務です。[hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) はこのフックの上に単一コア証明書キャッシュを提供します。

カーネルオフロードを有効にするには、まず鍵抽出をオンにし、Linux ビルドで `ktls` 機能を有効にします。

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

## カーネルオフロード状態

`TlsStream::ktls_state()` はこの接続がどの段階に至っているかを示します。`is_ktls_offloaded()` は `ktls_state() == KtlsState::Offloaded` と等価です：

- `Unsupported`：現在もユーザーモード TLS —— ビルドに `ktls` が含まれていない、トランスポートが生ディスクリプタを取得できない、カーネルに `tls` モジュールがない、またはユーザーモード状態機械が未処理のレコードを抱えている；
- `CipherUnsupported`：ネゴシエーションで決まった暗号スイートにカーネルのレコード形式が存在せず、他のスイートがカーネルオフロード可能であってもユーザーモードのまま；
- `Offloaded`：カーネルがレコード保護を引き継ぎ、ユーザーモード状態機械は解放済み；
- `Failed`：キースタッフィングでユーザーモード状態機械が引き取られたがインストールに失敗し、以降この接続は `ConnectionAborted` でエラーになります。

`hio_trait::Cap::ktls` は「コンパイル時と探測時に利用可能」を意味し、`KtlsState` は「このストリームが実際にどの段階に至ったか」を意味します。両者を混用しないでください。`USER_TLS_SIZE` は 1 つのユーザーモード接続状態機械のバイト上限であり、`user_tls_size` はそのストリームの現在の使用量を返します。オフロード後は 0 になります。

`ktls_version`、`ktls_cipher`、`ktls_key_of_secret`、`ktls_key_of_raw` は rustls のバージョン、暗号スイート、およびトラフィック鍵から kTLS 表現への変換を公開します。これらはドライバ側のインストールパラメータを構築する際にのみ使用されます。

rustls の設定で `alpn_protocols` を設定した後、ハンドシェイク終了時に交渉結果をクエリできます。

```rust
let proto = tls.alpn_protocol();
```

## 読み書きスプリット

ハンドシェイク完了後、`TlsStream` を読み・書きの 2 半に分割し、それぞれが独立に進行できます。

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` は `FnOnce(S) -> (R, W)` を 1 つのみ受け取るため、TLS レイヤは特定のソケット型に依存しません。トランスポートを分割できる任意のクロージャが利用可能です。

両半は TLS 状態と 2 方向のシングルクロックゲートを共有します。暗号文の読み取りは読みゲートを、レコード送信は書きゲートを占有するだけなので、片側がネットワークを待ってももう片側は送信できます。各半は `is_ktls_offloaded`、`user_tls_size`、`alpn_protocol` を提供します。スプリット後の ALPN は 1 バイトのキャッシュで応答し、`h2` や `http/1.1` 以外のプロトコルはスプリット前に `TlsStream` が報告するのみです。

以下は `examples/tls_echo.rs` に対応する完全な実行可能な例です。

```rust
//! TLS リスナーと TLS クライアントを使ってペイロードをエコーします。
//!
//! プログラムは決定的なメモリバックエンド上で動作します：証明書はプロセス内で生成され、両端のハンドシェイクは単一コアエグゼキュータが
//! ポーリングで推進するため、出力されるペイロード長はどのプラットフォームでも一致します。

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

/// 自己署名証明書に付随するサーバー名。
const SERVER_NAME: &str = "localhost";

/// クライアントが送信し、エコーを期待するバイト数。
const PAYLOAD_LEN: usize = 64 * 1024;

/// 同じ自己署名証明書を用いたクライアントとサーバーの構成を構築します。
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
    // サーバーは 1 つの接続を受け入れ、ペイロードを読み込んだ後、そのまま返送します。
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // クライアントが先に閉じます。それ以前はエコーデータを読み取れます。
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

    // クライアントのクローズ通知でサーバー側の読み取りが終了し、サーバーはトランスポートを閉じる前に
    // 自らのクローズ通知を送信します。
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## パフォーマンス評価の詳細

${ ./bench/detail.md }
