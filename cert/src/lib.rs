//! Single-core dynamic certificate cache for hio.
//!
//! [`CertStore`] resolves one TLS server configuration per host name on demand:
//! a cold SNI triggers one load through [`hio_cert_trait::CertLoader`],
//! concurrent requests for the same host share that load, and a wildcard bundle
//! answers every single-label child without a second copy.
//!
//! The cache is single-core and lock free. State lives in `Rc` and `RefCell`;
//! rustls keeps its shared configuration in the `Arc` its constructors require,
//! and no other cross-core primitive enters the crate.
//!
//! Expiry has two paths. A cache hit whose certificate already expired removes
//! the entry, reports it to the loader and reloads once. A single background
//! task spawned by [`CertStore::spawn_sweep`] drops entries that would expire
//! within the eviction lead, reports certificates that already expired, and
//! sweeps idle entries and negative answers.
//!
//! Cached entries are reused by both a TCP listener and a QUIC endpoint through
//! [`CertStore::resolve_tcp`] and [`CertStore::resolve_quic`]; the two
//! configurations differ only in their ALPN list.

pub mod bundle;
pub mod client;
mod der;
mod error;
pub mod host;
mod static_cert;
mod store;

use core::time::Duration;
use std::{
  sync,
  time::{SystemTime, UNIX_EPOCH},
};

pub use error::CertError;
use rustls::ServerConfig;
pub use static_cert::StaticCert;
pub use store::{CertStore, SweepHandle};

/// Shared rustls configuration; rustls requires the `Arc`.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
pub type SharedCfg<T> = sync::Arc<T>;

/// Shared QUIC server configuration.
///
/// rustls uses its server configuration for QUIC as well, so the cache holds
/// one [`SharedCfg`] per protocol direction.
pub type SharedQuicServerConfig = SharedCfg<ServerConfig>;

/// Wall clock the cache reads for expiry and TTL decisions.
///
/// The cache never reads the host clock directly, so a test can advance a
/// deterministic clock and observe expiry, negative caching and the sweep
/// without sleeping.
pub trait Clock {
  /// Current wall time.
  fn now(&self) -> SystemTime;
}

/// Wall clock backed by [`SystemTime::now`].
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
  #[inline]
  fn now(&self) -> SystemTime {
    SystemTime::now()
  }
}

/// Wall clock backed by the `hio` executor's cached Unix wall clock, falling
/// back to [`SystemTime::now`] when called outside an active runtime.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExecClock;

impl Clock for ExecClock {
  #[inline]
  fn now(&self) -> SystemTime {
    hio_exec::try_wall_clock_ms().map_or_else(
      |_| SystemTime::now(),
      |ms| UNIX_EPOCH + Duration::from_millis(ms),
    )
  }
}

/// Eviction policy of the certificate map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EvictPolicy {
  /// Small, main and ghost queues; new entries enter small, reused entries
  /// move to main, and a pure scan leaves the main queue untouched.
  #[default]
  S3Fifo,
  /// Least recently used entry goes first.
  Lru,
}

/// Default bound on cached host entries.
const MAX_CERT_CNT: usize = 100_000;
/// Default bound on concurrent loads.
const MAX_INFLIGHT_LOAD: usize = 1_024;
/// Default bound on negative answers.
const MAX_NEG_CNT: usize = 100_000;
/// Default load timeout.
const LOAD_TIMEOUT: Duration = Duration::from_secs(5);
/// Default lifetime of a negative answer.
const NEG_TTL: Duration = Duration::from_secs(60);
/// Default lifetime of a transient failure answer.
const ERR_TTL: Duration = Duration::from_secs(5);
/// Default window before expiry in which the sweep drops an entry.
const EVICT_LEAD: Duration = Duration::from_secs(24 * 60 * 60);
/// Default sweep interval, kept below the runtime timer wheel span.
const SWEEP_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Policy and bounds of one [`CertStore`].
#[derive(Clone, Debug)]
pub struct CertStoreCfg {
  /// Eviction policy.
  evict: EvictPolicy,
  /// Bound on exact and wildcard entries.
  max_cert_cnt: usize,
  /// Idle lifetime after the last use, when set.
  idle_ttl: Option<Duration>,
  /// Bound on concurrent loads.
  max_inflight_load: usize,
  /// Ceiling on one loader call.
  load_timeout: Duration,
  /// Bound on negative answers.
  max_neg_cnt: usize,
  /// Lifetime of a negative answer.
  neg_ttl: Duration,
  /// Lifetime of a transient failure answer.
  err_ttl: Duration,
  /// Window before expiry in which the sweep drops an entry.
  evict_lead: Duration,
  /// Interval of the background sweep.
  sweep_interval: Duration,
  /// ALPN list of the TCP configuration.
  alpn_tcp: Vec<Vec<u8>>,
  /// ALPN list of the QUIC configuration.
  alpn_quic: Vec<Vec<u8>>,
}

impl CertStoreCfg {
  /// Builds the default policy.
  pub fn new() -> Self {
    Self {
      evict: EvictPolicy::S3Fifo,
      max_cert_cnt: MAX_CERT_CNT,
      idle_ttl: None,
      max_inflight_load: MAX_INFLIGHT_LOAD,
      load_timeout: LOAD_TIMEOUT,
      max_neg_cnt: MAX_NEG_CNT,
      neg_ttl: NEG_TTL,
      err_ttl: ERR_TTL,
      evict_lead: EVICT_LEAD,
      sweep_interval: SWEEP_INTERVAL,
      alpn_tcp: Vec::new(),
      alpn_quic: Vec::new(),
    }
  }

  /// Selects the eviction policy.
  #[must_use]
  pub fn with_evict_policy(mut self, policy: EvictPolicy) -> Self {
    self.evict = policy;
    self
  }

  /// Bounds the exact and wildcard entries.
  #[must_use]
  pub fn with_max_cert_cnt(mut self, cnt: usize) -> Self {
    self.max_cert_cnt = cnt;
    self
  }

  /// Drops an entry idle for longer than `ttl` during a sweep.
  #[must_use]
  pub fn with_idle_ttl(mut self, ttl: Duration) -> Self {
    self.idle_ttl = Some(ttl);
    self
  }

  /// Bounds the concurrent loads.
  ///
  /// A bound of zero disables loading: every cache miss is answered as absent
  /// instead of waiting for a slot.
  #[must_use]
  pub fn with_max_inflight_load(mut self, cnt: usize) -> Self {
    self.max_inflight_load = cnt;
    self
  }

  /// Bounds one loader call.
  #[must_use]
  pub fn with_load_timeout(mut self, timeout: Duration) -> Self {
    self.load_timeout = timeout;
    self
  }

  /// Bounds the negative answers.
  #[must_use]
  pub fn with_max_neg_cnt(mut self, cnt: usize) -> Self {
    self.max_neg_cnt = cnt;
    self
  }

  /// Sets the lifetime of a negative answer.
  #[must_use]
  pub fn with_neg_ttl(mut self, ttl: Duration) -> Self {
    self.neg_ttl = ttl;
    self
  }

  /// Sets the lifetime of a transient failure answer.
  #[must_use]
  pub fn with_err_ttl(mut self, ttl: Duration) -> Self {
    self.err_ttl = ttl;
    self
  }

  /// Sets the window before expiry in which the sweep drops an entry.
  #[must_use]
  pub fn with_evict_lead(mut self, lead: Duration) -> Self {
    self.evict_lead = lead;
    self
  }

  /// Sets the background sweep interval.
  ///
  /// The runtime timer wheel spans about four and a half hours, and the default
  /// of one hour stays below it.
  #[must_use]
  pub fn with_sweep_interval(mut self, interval: Duration) -> Self {
    self.sweep_interval = interval;
    self
  }

  /// Sets the ALPN list of the TCP configuration.
  #[must_use]
  pub fn with_alpn_tcp(mut self, alpn: Vec<Vec<u8>>) -> Self {
    self.alpn_tcp = alpn;
    self
  }

  /// Sets the ALPN list of the QUIC configuration.
  #[must_use]
  pub fn with_alpn_quic(mut self, alpn: Vec<Vec<u8>>) -> Self {
    self.alpn_quic = alpn;
    self
  }
}

impl Default for CertStoreCfg {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
