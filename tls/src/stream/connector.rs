//! Client and server sides of the TLS layer.

use core::{future::Future, pin::Pin, ptr::copy_nonoverlapping};
use std::{rc::Rc, sync::Arc};

use hio_buf::{BufPool, PooledBuf, SizeClass, Slice};
use rustls::{
  ClientConfig, ServerConfig, client::UnbufferedClientConnection, pki_types::ServerName,
  server::UnbufferedServerConnection,
};

use super::{
  RECORD_BLOCK, SharedCfg, TlsIo, TlsStream,
  sni::{MAX_CLIENT_HELLO, SniSniffer},
  state::UserConn,
};
use crate::error::{Result, TlsError};

/// Bytes a TLSPlaintext record header adds in front of its payload.
const RECORD_HEAD_LEN: usize = 5;
/// Record headers a fragmented ClientHello may carry inside the sniff budget.
///
/// The handshake message stays capped at [`MAX_CLIENT_HELLO`]; this only leaves
/// room for the framing of a message split across a few records.
const RECORD_HEAD_CNT_MAX: usize = 16;
/// Ciphertext ceiling the SNI sniff buffers: one ClientHello plus its record
/// framing. A longer prefix means the peer is not sending a plain ClientHello.
const HELLO_BUF_MAX: usize = MAX_CLIENT_HELLO + RECORD_HEAD_LEN * RECORD_HEAD_CNT_MAX;

/// Client side of the TLS layer.
pub struct TlsConnector {
  /// Shared configuration handed to every connection.
  cfg: SharedCfg<ClientConfig>,
  /// Buffer pool every stream window is leased from.
  pool: Rc<BufPool>,
}

impl TlsConnector {
  /// Builds a connector over `cfg` leasing every stream window from `pool`.
  ///
  /// Callers pass the network core's `hio_net::NetCore::shared_pool`
  /// so TLS windows return on the same reclaim tick as connection buffers.
  pub fn new(cfg: SharedCfg<ClientConfig>, pool: Rc<BufPool>) -> Self {
    Self { cfg, pool }
  }

  /// Shares the configuration handle with one connection.
  #[inline]
  fn share(&self) -> SharedCfg<ClientConfig> {
    self.cfg.clone()
  }

  /// Runs a client handshake over `io`.
  ///
  /// # Errors
  ///
  /// Returns [`TlsError::InvalidDnsName`] when `server_name` is not a DNS name,
  /// any rustls or transport failure during the handshake, and
  /// [`TlsError::HandshakeIncomplete`] when the peer closes before keys exist.
  pub async fn connect<S: TlsIo>(&self, server_name: &str, io: S) -> Result<TlsStream<S>> {
    let name = ServerName::try_from(server_name)
      .map_err(|_| TlsError::InvalidDnsName)?
      .to_owned();
    let conn = UnbufferedClientConnection::new(self.share(), name)?;
    let extract = self.cfg.enable_secret_extraction;
    let mut stream = TlsStream::new(io, Rc::clone(&self.pool), UserConn::Client(conn), extract);
    stream.handshake().await?;
    #[cfg(all(target_os = "linux", feature = "ktls"))]
    stream.offload()?;
    Ok(stream)
  }
}

impl Clone for TlsConnector {
  /// Shares the configuration and the buffer pool with the clone.
  #[inline]
  fn clone(&self) -> Self {
    Self {
      cfg: self.cfg.clone(),
      pool: Rc::clone(&self.pool),
    }
  }
}

/// Future returned by [`SniResolve::resolve`].
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
pub type SniFuture<'a> = Pin<Box<dyn Future<Output = Option<Arc<ServerConfig>>> + 'a>>;

/// Resolves the server configuration from the client SNI of one handshake.
///
/// The acceptor keeps a resolver instead of a fixed configuration when a
/// certificate cache must answer each host separately.
pub trait SniResolve {
  /// Resolves the configuration for `sni`, or `None` to reject the handshake.
  fn resolve<'a>(&'a self, sni: Option<&'a str>) -> SniFuture<'a>;
}

/// Configuration source of a [`TlsAcceptor`].
#[derive(Clone)]
enum AcceptorCfg {
  /// One configuration serves every connection.
  Fixed(SharedCfg<ServerConfig>),
  /// The client SNI selects the configuration.
  Dynamic(Rc<dyn SniResolve>),
}

/// Server side of the TLS layer.
pub struct TlsAcceptor {
  /// Configuration source handed to every connection.
  cfg: AcceptorCfg,
  /// Buffer pool every stream window is leased from.
  pool: Rc<BufPool>,
}

impl TlsAcceptor {
  /// Builds an acceptor over `cfg` leasing every stream window from `pool`.
  ///
  /// Callers pass the network core's `hio_net::NetCore::shared_pool`
  /// so TLS windows return on the same reclaim tick as connection buffers.
  pub fn new(cfg: SharedCfg<ServerConfig>, pool: Rc<BufPool>) -> Self {
    Self {
      cfg: AcceptorCfg::Fixed(cfg),
      pool,
    }
  }

  /// Builds an acceptor that resolves a configuration per client SNI and
  /// leases every stream window from `pool`.
  pub fn with_resolver(resolver: impl SniResolve + 'static, pool: Rc<BufPool>) -> Self {
    Self {
      cfg: AcceptorCfg::Dynamic(Rc::new(resolver)),
      pool,
    }
  }

  /// Runs a server handshake over `io`.
  ///
  /// # Errors
  ///
  /// Returns any rustls or transport failure during the handshake, and
  /// [`TlsError::HandshakeIncomplete`] when the peer closes before keys exist.
  pub async fn accept<S: TlsIo>(&self, io: S) -> Result<TlsStream<S>> {
    match &self.cfg {
      AcceptorCfg::Fixed(cfg) => {
        let conn = UnbufferedServerConnection::new(SharedCfg::clone(cfg))?;
        let extract = cfg.enable_secret_extraction;
        let mut stream = TlsStream::new(io, Rc::clone(&self.pool), UserConn::Server(conn), extract);
        stream.handshake().await?;
        #[cfg(all(target_os = "linux", feature = "ktls"))]
        stream.offload()?;
        Ok(stream)
      }
      AcceptorCfg::Dynamic(resolver) => {
        let resolver = resolver.as_ref();
        accept_cfg(&self.pool, io, async |sni| resolver.resolve(sni).await)
          .await
          .map(|(stream, _)| stream)
      }
    }
  }

  /// Runs a server handshake over `io` and returns any client SNI hostname.
  ///
  /// The hostname is captured during the handshake and survives kernel TLS
  /// offload without adding per-connection state to [`TlsStream`].
  ///
  /// # Errors
  ///
  /// Returns any rustls or transport failure during the handshake, and
  /// [`TlsError::HandshakeIncomplete`] when the peer closes before keys exist.
  pub async fn accept_with_sni<S: TlsIo>(&self, io: S) -> Result<(TlsStream<S>, Option<Box<str>>)> {
    match &self.cfg {
      AcceptorCfg::Fixed(cfg) => {
        let conn = UnbufferedServerConnection::new(SharedCfg::clone(cfg))?;
        let extract = cfg.enable_secret_extraction;
        let mut stream = TlsStream::new(io, Rc::clone(&self.pool), UserConn::Server(conn), extract);
        let sni = stream.handshake_with_sni().await?;
        #[cfg(all(target_os = "linux", feature = "ktls"))]
        stream.offload()?;
        Ok((stream, sni))
      }
      AcceptorCfg::Dynamic(resolver) => {
        let resolver = resolver.as_ref();
        accept_cfg(&self.pool, io, async |sni| resolver.resolve(sni).await).await
      }
    }
  }

  /// Runs a server handshake whose configuration is resolved from the client
  /// SNI on demand.
  ///
  /// The acceptor owns no static configuration: it buffers the first
  /// ClientHello into a pooled block, calls `resolver` with the presented
  /// hostname, and hands the same block to the handshake, so no ciphertext is
  /// read twice. A resolver that returns `None` rejects the connection with
  /// [`TlsError::NoCertificate`].
  ///
  /// The crate keeps no certificate state here; a caching resolver belongs to a
  /// caller such as `hio_cert`.
  ///
  /// # Errors
  ///
  /// Returns [`TlsError::NoCertificate`] when `resolver` finds no
  /// configuration, [`TlsError::RecordOverflow`] when the peer sends more than
  /// one ClientHello and its record framing without finishing the message, and
  /// any transport or rustls failure of the handshake.
  pub async fn accept_with_resolver<S, F>(
    pool: &Rc<BufPool>,
    io: S,
    resolver: F,
  ) -> Result<TlsStream<S>>
  where
    S: TlsIo,
    F: AsyncFnOnce(Option<&str>) -> Option<SharedCfg<ServerConfig>>,
  {
    accept_cfg(pool, io, resolver)
      .await
      .map(|(stream, _)| stream)
  }
}

/// Reads the ClientHello, resolves the server configuration for it, and runs
/// the handshake over the same ciphertext block.
async fn accept_cfg<S, F>(
  pool: &Rc<BufPool>,
  mut io: S,
  resolve: F,
) -> Result<(TlsStream<S>, Option<Box<str>>)>
where
  S: TlsIo,
  F: AsyncFnOnce(Option<&str>) -> Option<SharedCfg<ServerConfig>>,
{
  let (buf, sni) = sniff_client_hello(pool.as_ref(), &mut io).await?;
  let Some(cfg) = resolve(sni.as_deref()).await else {
    return Err(TlsError::NoCertificate);
  };
  let extract = cfg.enable_secret_extraction;
  let conn = UnbufferedServerConnection::new(cfg)?;
  let mut stream = TlsStream::new(io, Rc::clone(pool), UserConn::Server(conn), extract);
  stream.seed(buf);
  stream.handshake().await?;
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  stream.offload()?;
  Ok((stream, sni))
}

/// Reads ciphertext until a SNI sniffer has parsed the ClientHello.
///
/// The block starts small and grows through the pool classes as the message
/// arrives, so a short ClientHello never leases the largest class. The returned
/// block keeps every byte the transport produced, including any bytes past the
/// ClientHello; the handshake then consumes them in order.
async fn sniff_client_hello<S: TlsIo>(
  pool: &BufPool,
  io: &mut S,
) -> Result<(PooledBuf, Option<Box<str>>)> {
  let mut buf = pool.alloc(RECORD_BLOCK);
  let mut len = 0usize;
  let mut sniffer = SniSniffer::new();
  while !sniffer.is_done() {
    let cap = buf.cap().min(HELLO_BUF_MAX);
    if len == cap {
      if buf.cap() >= HELLO_BUF_MAX {
        return Err(TlsError::RecordOverflow);
      }
      buf = grow_hello(buf, len, pool)?;
      continue;
    }
    let view = Slice::new_mut(buf, len, cap).map_err(|_| TlsError::RecordOverflow)?;
    let (res, view) = io.read(view).await;
    buf = view.into_inner();
    let cnt = res.map_err(TlsError::from)?;
    if cnt == 0 {
      return Err(TlsError::UnexpectedEof);
    }
    let start = len;
    len += cnt;
    // SAFETY: the transport initialized `cnt` bytes at `start`, past the prefix
    // that was already initialized.
    unsafe { buf.set_len(len) };
    sniffer.feed(&buf.as_slice()[start..len]);
  }
  Ok((buf, sniffer.into_sni()))
}

/// Moves the live prefix of a sniff block into the next class.
///
/// The largest class is the last step: a ClientHello that overflows it is
/// rejected by the caller before this runs.
fn grow_hello(buf: PooledBuf, len: usize, pool: &BufPool) -> Result<PooledBuf> {
  let class = if len <= SizeClass::K4.block_size() {
    SizeClass::K16
  } else {
    SizeClass::K64
  };
  let mut next = pool.alloc(class);
  // SAFETY: `next` reserves more than `len` writable bytes at its base and the
  // two blocks do not overlap; the copy initializes exactly the moved prefix.
  unsafe {
    copy_nonoverlapping(buf.as_slice().as_ptr(), next.as_mut_ptr(), len);
    next.set_len(len);
  }
  Ok(next)
}

impl Clone for TlsAcceptor {
  /// Shares the configuration and the buffer pool with the clone.
  #[inline]
  fn clone(&self) -> Self {
    Self {
      cfg: self.cfg.clone(),
      pool: Rc::clone(&self.pool),
    }
  }
}
