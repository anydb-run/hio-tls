//! Single-core certificate cache, singleflight and periodic sweep.

mod evict;
mod state;

use core::{
  cell::{Cell, RefCell},
  time::Duration,
};
use std::{borrow::Cow, rc::Rc, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};
use hio_exec::{Either, JoinHandle, select, sleep, spawn_local, timeout};
use hio_signal::ShutdownFlag;
use hio_sync::Notify;
use hio_tls::{SniFuture, SniResolve};
use log::warn;
use rustls::ServerConfig;

use self::{evict::FlightGuard, state::State};
use crate::{
  CertStoreCfg, Clock, SharedCfg, SharedQuicServerConfig,
  bundle::prepare,
  host::{is_valid_host, norm_host},
};

/// Host key of the cache, normalized to lower case; the empty key is the
/// host-less request.
type Key = Rc<str>;
/// Evicted S3-FIFO slots buffered until `insert` drains them from `exact`/`wild`.
type EvictedLog = Rc<RefCell<Vec<(Place, Key, u64)>>>;
/// Allow stale queue items between negative cache sweeps.
const NEG_QUEUE_FACTOR: usize = 2;
/// Extra queue space for small negative caches.
const NEG_QUEUE_SLACK: usize = 64;

/// Where an entry lives in the cache.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
  /// Exact host name.
  Exact,
  /// Wildcard suffix.
  Wild,
}

/// Hashable identity of an entry inside [`S3Fifo`].
#[derive(Clone, PartialEq, Eq, Hash)]
struct CacheKey {
  /// Map the key belongs to.
  place: Place,
  /// Normalized host or wildcard suffix.
  key: Key,
}

/// Site a freshly loaded bundle occupies.
enum Site {
  /// Catch-all entry for a host-less load or a default-scoped bundle.
  Default,
  /// Exact host name.
  Exact(Key),
  /// Wildcard suffix.
  Wild(Key),
}

/// One cached certificate and its bookkeeping.
struct Entry {
  /// TCP server configuration.
  tcp: SharedCfg<ServerConfig>,
  /// QUIC server configuration.
  quic: SharedQuicServerConfig,
  /// Leaf certificate expiry.
  not_after: SystemTime,
  /// SHA-256 digest of the leaf DER.
  sha256: [u8; 32],
  /// Host the bundle was loaded for.
  loaded_host: Option<Box<str>>,
  /// Insertion generation.
  epoch: u64,
  /// Last time the entry served a request.
  last_use: Cell<SystemTime>,
}

/// Expiry report captured before the cache mutates.
struct Expired {
  /// Host the bundle was loaded for.
  host: Option<Box<str>>,
  /// Leaf certificate expiry.
  not_after: SystemTime,
  /// SHA-256 digest of the leaf DER.
  sha256: [u8; 32],
}

impl Expired {
  /// Borrows this report as the loader contract type.
  fn as_cert(&self) -> ExpiredCert<'_> {
    ExpiredCert {
      host: self.host.as_deref(),
      not_after: self.not_after,
      sha256: self.sha256,
    }
  }
}

/// Outcome of one cache lookup.
enum Lookup {
  /// A live entry answers the request.
  Hit(Rc<Entry>),
  /// The matching entry expired and was removed; the loader has to be told.
  Expired(Expired),
  /// No entry answers the request.
  Miss,
}

/// Negative cache entry.
struct NegEntry {
  /// Instant the answer stops being reused.
  until: SystemTime,
  /// Generation that distinguishes a live answer from a stale queue item.
  epoch: u64,
}

/// Blocked cache writes form a chain. Every invalidation blocks the default,
/// a sibling also blocks the wildcard, and the same host blocks all writes.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Block {
  /// No invalidation since the load started.
  None,
  /// The default certificate only.
  Default,
  /// The default and the wildcard certificate.
  Wild,
  /// Every certificate and the negative answer.
  All,
}

/// Shared by the loader, the in-flight table and same-key waiters.
struct Load {
  /// Normalized request key.
  key: Key,
  /// Wakes same-key waiters on completion or cancellation.
  notify: Notify,
  /// Strongest invalidation observed before the result became available.
  block: Cell<Block>,
}

/// Singleflight role of one resolution.
enum Flight {
  /// Another task owns the load.
  Wait(Rc<Load>),
  /// The in-flight bound is reached; wait for a slot.
  Full,
  /// This task owns the load.
  Lead(Rc<Load>),
}

/// Clones one shared rustls configuration.
#[inline]
fn share<T>(cfg: &SharedCfg<T>) -> SharedCfg<T> {
  SharedCfg::clone(cfg)
}

/// Shared state of one store.
struct Inner<L: CertLoader, C: Clock> {
  /// Cache configuration.
  cfg: CertStoreCfg,
  /// Backing store.
  loader: L,
  /// Wall clock of expiry and TTL decisions.
  clock: C,
  /// Cache state.
  state: RefCell<State>,
  /// Wakes the next task waiting for an in-flight slot.
  slot: Notify,
  /// Number of tasks currently waiting in [`CertStore::wait_slot`].
  slot_waiters: Cell<usize>,
}

/// Single-core dynamic certificate cache.
///
/// One store belongs to one core and is shared through [`Clone`]. [`CertStore`]
/// methods take `&self`, so a TCP listener, a QUIC endpoint and the sweep task
/// use the same cache without a lock.
pub struct CertStore<L: CertLoader, C: Clock> {
  /// Shared cache state.
  inner: Rc<Inner<L, C>>,
}

impl<L: CertLoader, C: Clock> Clone for CertStore<L, C> {
  #[inline]
  fn clone(&self) -> Self {
    Self {
      inner: Rc::clone(&self.inner),
    }
  }
}

impl<L: CertLoader, C: Clock> SniResolve for CertStore<L, C> {
  #[inline]
  fn resolve<'a>(&'a self, sni: Option<&'a str>) -> SniFuture<'a> {
    Box::pin(self.resolve_tcp(sni))
  }
}

impl<L: CertLoader, C: Clock> CertStore<L, C> {
  /// Builds an empty store.
  pub fn new(loader: L, clock: C, cfg: CertStoreCfg) -> Self {
    let state = State::new(&cfg);
    Self {
      inner: Rc::new(Inner {
        cfg,
        loader,
        clock,
        state: RefCell::new(state),
        slot: Notify::new(),
        slot_waiters: Cell::new(0),
      }),
    }
  }

  /// Cached host entries, excluding the default entry.
  #[inline]
  pub fn cert_cnt(&self) -> usize {
    self.inner.state.borrow().entry_cnt()
  }

  /// Negative answers currently cached.
  #[inline]
  pub fn neg_cnt(&self) -> usize {
    self.inner.state.borrow().neg.len()
  }

  /// Resolves the TCP server configuration for `host`.
  ///
  /// Returns `None` when the loader holds no certificate, the load failed, or
  /// the certificate is expired. The answer is cached, and concurrent requests
  /// for one host share a single load.
  ///
  /// Resolution runs on an hio executor, which bounds each load by the
  /// configured timeout.
  pub async fn resolve_tcp(&self, host: Option<&str>) -> Option<SharedCfg<ServerConfig>> {
    self.resolve(host).await.map(|entry| share(&entry.tcp))
  }

  /// Resolves the QUIC server configuration for `host`.
  pub async fn resolve_quic(&self, host: Option<&str>) -> Option<SharedQuicServerConfig> {
    self.resolve(host).await.map(|entry| share(&entry.quic))
  }

  /// Drops every entry that could answer `host` and its negative answer.
  ///
  /// An earlier load may still answer its owner, but cannot repopulate any
  /// of these entries. Waiters retry after that load releases its slot.
  pub fn invalidate(&self, host: &str) {
    let norm = norm_host(Some(host));
    if !is_valid_host(norm.as_ref()) {
      return;
    }
    self.inner.state.borrow_mut().invalidate(norm.as_ref());
  }

  /// One immediate sweep pass.
  ///
  /// The background task spawned by [`Self::spawn_sweep`] calls this on every
  /// interval; a caller that drives its own schedule can call it directly.
  pub async fn sweep(&self) {
    let now = self.inner.clock.now();
    let expired_li = self.inner.state.borrow_mut().sweep(now);
    for expired in expired_li {
      self.remove_expired(&expired).await;
    }
  }

  /// Runs one sweep every `sweep_interval` until `shutdown` is set or the
  /// returned handle is stopped.
  ///
  /// Call this once per store: the interval also bounds how long an expired,
  /// soon-expiring or idle entry survives a quiet period.
  pub fn spawn_sweep(&self, shutdown: ShutdownFlag) -> SweepHandle
  where
    L: 'static,
    C: 'static,
  {
    let store = self.clone();
    let stop = Rc::new(Notify::new());
    let interval = self.inner.cfg.sweep_interval;
    let join = spawn_local({
      let stop = Rc::clone(&stop);
      async move {
        loop {
          match select(sleep(interval), stop.notified()).await {
            Either::Left(()) => {
              if shutdown.hit() {
                break;
              }
              store.sweep().await;
            }
            Either::Right(()) => break,
          }
        }
      }
    });
    SweepHandle { stop, _join: join }
  }

  /// Wakes the next task waiting for an in-flight slot, if any is queued.
  #[inline]
  fn relay_slot(&self) {
    if self.inner.slot_waiters.get() > 0 {
      self.inner.slot.notify_one();
    }
  }

  /// Waits for an in-flight slot release while tracking the queued waiter count.
  async fn wait_slot(&self) {
    struct SlotWait<'a> {
      cnt: &'a Cell<usize>,
    }

    impl Drop for SlotWait<'_> {
      #[inline]
      fn drop(&mut self) {
        self.cnt.set(self.cnt.get() - 1);
      }
    }

    self
      .inner
      .slot_waiters
      .set(self.inner.slot_waiters.get() + 1);
    let _guard = SlotWait {
      cnt: &self.inner.slot_waiters,
    };
    self.inner.slot.notified().await;
  }

  /// Resolves one entry and shares a cache miss through singleflight.
  async fn resolve(&self, host: Option<&str>) -> Option<Rc<Entry>> {
    let (norm, has_host) = match host {
      None => (Cow::Borrowed(""), false),
      Some(raw) => {
        let norm = norm_host(Some(raw));
        if !is_valid_host(norm.as_ref()) {
          return None;
        }
        (norm, true)
      }
    };
    let host_key = norm.as_ref();
    let req_host = has_host.then_some(host_key);
    let mut slot_woken = false;
    loop {
      let now = self.inner.clock.now();
      let lookup = self.inner.state.borrow_mut().lookup(host_key, now);
      match lookup {
        Lookup::Hit(entry) => {
          if slot_woken {
            self.relay_slot();
          }
          return Some(entry);
        }
        Lookup::Expired(expired) => {
          if slot_woken {
            slot_woken = false;
            self.relay_slot();
          }
          self.remove_expired(&expired).await;
          // Reload once through the normal path; a certificate the loader still
          // reports expired lands in the negative cache instead of looping.
          continue;
        }
        Lookup::Miss => {}
      }
      let negative = self.inner.state.borrow_mut().neg_active(host_key, now);
      if negative {
        if slot_woken {
          self.relay_slot();
        }
        return None;
      }
      match self.claim_flight(host_key) {
        Flight::Wait(load) => {
          if slot_woken {
            slot_woken = false;
            self.relay_slot();
          }
          load.notify.notified().await;
          continue;
        }
        Flight::Full => {
          // A zero bound can never hand out a slot, so answer the miss as
          // absent instead of parking forever.
          if self.inner.cfg.max_inflight_load == 0 {
            return None;
          }
          self.wait_slot().await;
          slot_woken = true;
          continue;
        }
        Flight::Lead(load) => {
          // The guard releases the flight even when this future is cancelled
          // mid-load, so a dropped connection never strands the host.
          let _flight = FlightGuard {
            inner: &self.inner,
            key: &load.key,
          };
          return self.load(&load, req_host).await;
        }
      }
    }
  }

  /// Claims the load for `key`, or reports how to wait for its owner.
  fn claim_flight(&self, key: &str) -> Flight {
    let mut state = self.inner.state.borrow_mut();
    if let Some(load) = state.inflight.get(key) {
      return Flight::Wait(Rc::clone(load));
    }
    if state.inflight.len() >= self.inner.cfg.max_inflight_load {
      return Flight::Full;
    }
    // Only a new owner needs an allocated key.
    let load = Rc::new(Load {
      key: Rc::from(key),
      notify: Notify::new(),
      block: Cell::new(Block::None),
    });
    state
      .inflight
      .insert(Rc::clone(&load.key), Rc::clone(&load));
    Flight::Lead(load)
  }

  /// Loads one bundle and returns it to the owner.
  async fn load(&self, load: &Load, host: Option<&str>) -> Option<Rc<Entry>> {
    let cfg = &self.inner.cfg;
    let res = timeout(cfg.load_timeout, self.inner.loader.load(host)).await;
    let now = self.inner.clock.now();
    match res {
      Ok(Ok(Some(bundle))) => self.prepare(bundle, host, load, now).await,
      Ok(Ok(None)) => {
        self.negate(load, cfg.neg_ttl, now);
        None
      }
      Ok(Err(err)) => {
        warn!("certificate load failed: {err}");
        self.negate(load, cfg.err_ttl, now);
        None
      }
      Err(_elapsed) => {
        warn!("certificate load timed out");
        self.negate(load, cfg.err_ttl, now);
        None
      }
    }
  }

  /// Builds one loaded bundle and rejects one that is already expired.
  async fn prepare(
    &self,
    bundle: CertBundle,
    host: Option<&str>,
    load: &Load,
    now: SystemTime,
  ) -> Option<Rc<Entry>> {
    let scope = bundle.scope;
    match prepare(bundle, &self.inner.cfg) {
      Ok(prepared) if prepared.not_after > now => Some(
        self
          .inner
          .state
          .borrow_mut()
          .insert(prepared, host, scope, now, load),
      ),
      Ok(prepared) => {
        warn!("the loaded certificate is already expired");
        let expired = Expired {
          host: host.map(Box::from),
          not_after: prepared.not_after,
          sha256: prepared.sha256,
        };
        self.remove_expired(&expired).await;
        self.negate(load, self.inner.cfg.neg_ttl, now);
        None
      }
      Err(err) => {
        warn!("certificate preparation failed: {err}");
        self.negate(load, self.inner.cfg.err_ttl, now);
        None
      }
    }
  }

  /// Check at publication time, including after an asynchronous removal.
  fn negate(&self, load: &Load, ttl: Duration, now: SystemTime) {
    if load.block.get() == Block::All {
      return;
    }
    self
      .inner
      .state
      .borrow_mut()
      .neg_insert(Rc::clone(&load.key), ttl, now);
  }

  /// Reports one expired certificate to the loader within the load timeout.
  async fn remove_expired(&self, expired: &Expired) {
    let cert = expired.as_cert();
    let remove = self.inner.loader.remove(&cert);
    match timeout(self.inner.cfg.load_timeout, remove).await {
      Ok(Ok(())) => {}
      Ok(Err(err)) => warn!("certificate removal failed: {err}"),
      Err(_) => warn!("certificate removal timed out"),
    }
  }
}

/// Background sweep task of one store.
pub struct SweepHandle {
  /// Wakes the task out of its interval wait.
  stop: Rc<Notify>,
  /// Task handle, detached when the sweep handle drops.
  _join: JoinHandle<()>,
}

impl SweepHandle {
  /// Stops the sweep before its next interval.
  #[inline]
  pub fn stop(self) {
    self.stop.notify_one();
  }
}

impl Drop for SweepHandle {
  fn drop(&mut self) {
    self.stop.notify_one();
  }
}
