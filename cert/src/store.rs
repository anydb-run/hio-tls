//! Single-core certificate cache, singleflight and periodic sweep.

use core::{
  cell::{Cell, RefCell},
  mem,
  time::Duration,
};
use std::{
  collections::{BTreeMap, VecDeque},
  rc::Rc,
  sync::Arc,
  time::SystemTime,
};

use hio_cert_trait::{CertBundle, CertLoader, CertScope, ExpiredCert};
use hio_exec::{Either, JoinHandle, select, sleep, spawn_local, timeout};
use hio_signal::ShutdownFlag;
use hio_sync::Notify;
use hio_tls::{SniFuture, SniResolve};
use ihash::{HashMap, HashMapExt};
use log::warn;
use rustls::ServerConfig;

use crate::{
  CertStoreCfg, Clock, EvictPolicy, SharedCfg, SharedQuicServerConfig,
  bundle::{Prepared, prepare},
  host::{norm_host, wildcard_suffix},
};

/// Host key of the cache, normalized to lower case; the empty key is the
/// host-less request.
type Key = Rc<str>;
/// Highest touch count S3-FIFO keeps per entry.
const FREQ_MAX: u8 = 3;
/// Allow stale queue items between negative cache sweeps.
const NEG_QUEUE_FACTOR: usize = 2;
/// Extra queue space for small negative caches.
const NEG_QUEUE_SLACK: usize = 64;

/// Where an entry lives in the cache.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
  /// Exact host name.
  Exact,
  /// Wildcard suffix.
  Wild,
}

/// Slot an entry occupies, with the generation that makes queue items unique.
#[derive(Clone)]
struct SlotRef {
  /// Map key.
  key: Key,
  /// Map the key belongs to.
  place: Place,
  /// Generation assigned when the entry was inserted.
  epoch: u64,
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
  /// S3-FIFO reuse count.
  freq: Cell<u8>,
  /// LRU touch sequence, or zero before the entry enters the index.
  touch: Cell<u64>,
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

/// Cache state of one core.
struct State {
  /// Eviction policy.
  policy: EvictPolicy,
  /// Bound on exact and wildcard entries.
  max_cert_cnt: usize,
  /// Small queue bound of S3-FIFO.
  small_cap: usize,
  /// Main queue bound of S3-FIFO.
  main_cap: usize,
  /// Ghost queue bound of S3-FIFO.
  ghost_cap: usize,
  /// Bound on negative answers.
  max_neg_cnt: usize,
  /// Bound on live and stale negative queue items together.
  max_neg_queue: usize,
  /// Window before expiry in which the sweep drops an entry.
  evict_lead: Duration,
  /// Idle lifetime, when the caller set one.
  idle_ttl: Option<Duration>,
  /// Exact-host entries.
  exact: HashMap<Key, Rc<Entry>>,
  /// Wildcard-suffix entries.
  wild: HashMap<Key, Rc<Entry>>,
  /// Host-less or default-scoped entry.
  default: Option<Rc<Entry>>,
  /// S3-FIFO small queue.
  small: VecDeque<SlotRef>,
  /// S3-FIFO main queue.
  main: VecDeque<SlotRef>,
  /// S3-FIFO ghost keys with the epoch they entered, in eviction order.
  ghost: VecDeque<(Key, u64)>,
  /// S3-FIFO ghost membership with the epoch of the live queue item.
  ghost_set: HashMap<Key, u64>,
  /// Epoch counter of ghost admissions.
  ghost_epoch: u64,
  /// LRU index keyed by touch sequence, one item per live entry.
  lru: BTreeMap<u64, SlotRef>,
  /// Negative answers.
  neg: HashMap<Key, NegEntry>,
  /// Negative answers in insertion order with their generation.
  neg_queue: VecDeque<(Key, u64)>,
  /// Loads currently in flight.
  inflight: HashMap<Key, Rc<Load>>,
  /// Generation counter.
  next_epoch: u64,
  /// Touch sequence handed out by the LRU policy.
  next_touch: u64,
}

impl State {
  /// Builds an empty cache from `cfg`.
  fn new(cfg: &CertStoreCfg) -> Self {
    // A cache of at most one slot keeps every entry in the small queue: a main
    // queue without capacity would evict each admission, including the entry
    // that just entered it. The ghost queue only feeds main, so it disappears
    // with it.
    let (small_cap, main_cap) = if cfg.max_cert_cnt <= 1 {
      (cfg.max_cert_cnt, 0)
    } else {
      let small_cap = (cfg.max_cert_cnt / 10).max(1);
      (small_cap, cfg.max_cert_cnt - small_cap)
    };
    Self {
      policy: cfg.evict,
      max_cert_cnt: cfg.max_cert_cnt,
      small_cap,
      main_cap,
      ghost_cap: main_cap,
      max_neg_cnt: cfg.max_neg_cnt,
      max_neg_queue: cfg
        .max_neg_cnt
        .saturating_mul(NEG_QUEUE_FACTOR)
        .saturating_add(NEG_QUEUE_SLACK),
      evict_lead: cfg.evict_lead,
      idle_ttl: cfg.idle_ttl,
      exact: HashMap::new(),
      wild: HashMap::new(),
      default: None,
      small: VecDeque::new(),
      main: VecDeque::new(),
      ghost: VecDeque::new(),
      ghost_set: HashMap::new(),
      ghost_epoch: 0,
      lru: BTreeMap::new(),
      neg: HashMap::new(),
      neg_queue: VecDeque::new(),
      inflight: HashMap::new(),
      next_epoch: 0,
      next_touch: 0,
    }
  }

  /// Number of cached host entries, excluding the optional default entry.
  #[inline]
  fn entry_cnt(&self) -> usize {
    self.exact.len() + self.wild.len()
  }

  /// Looks up `host` and reports expiry instead of serving a stale entry.
  fn lookup(&mut self, host: &str, now: SystemTime) -> Lookup {
    if let Some((key, entry)) = self.exact.get_key_value(host) {
      let (key, entry) = (Rc::clone(key), Rc::clone(entry));
      return self.visit(key, Place::Exact, entry, now);
    }
    if let Some(suffix) = wildcard_suffix(host)
      && let Some((key, entry)) = self.wild.get_key_value(suffix)
    {
      let (key, entry) = (Rc::clone(key), Rc::clone(entry));
      return self.visit(key, Place::Wild, entry, now);
    }
    if let Some(entry) = self.default.clone() {
      return self.visit_default(entry, now);
    }
    Lookup::Miss
  }

  /// Serves one exact or wildcard entry, or removes it when expired.
  fn visit(&mut self, key: Key, place: Place, entry: Rc<Entry>, now: SystemTime) -> Lookup {
    if entry.not_after <= now {
      self.remove(place, &key);
      return Lookup::Expired(expired_of(&entry));
    }
    entry.last_use.set(now);
    self.touch(key, place, &entry);
    Lookup::Hit(entry)
  }

  /// Serves the default entry, or removes it when expired.
  fn visit_default(&mut self, entry: Rc<Entry>, now: SystemTime) -> Lookup {
    if entry.not_after <= now {
      self.default = None;
      return Lookup::Expired(expired_of(&entry));
    }
    entry.last_use.set(now);
    Lookup::Hit(entry)
  }

  /// Counts one reuse on the entry's eviction bookkeeping.
  fn touch(&mut self, key: Key, place: Place, entry: &Rc<Entry>) {
    match self.policy {
      EvictPolicy::S3Fifo => {
        let freq = entry.freq.get();
        if freq < FREQ_MAX {
          entry.freq.set(freq + 1);
        }
      }
      EvictPolicy::Lru => {
        let seq = self.next_seq();
        self.lru.remove(&entry.touch.replace(seq));
        self.lru.insert(
          seq,
          SlotRef {
            key,
            place,
            epoch: entry.epoch,
          },
        );
      }
    }
  }

  /// Removes one entry from the map it lives in.
  fn remove(&mut self, place: Place, key: &str) -> Option<Rc<Entry>> {
    let entry = match place {
      Place::Exact => self.exact.remove(key),
      Place::Wild => self.wild.remove(key),
    };
    if let Some(entry) = &entry {
      self.unlink_lru(entry);
    }
    entry
  }

  /// Hands out the next LRU touch sequence.
  #[inline]
  fn next_seq(&mut self) -> u64 {
    self.next_touch = self.next_touch.wrapping_add(1);
    self.next_touch
  }

  /// Drops the LRU index item of an entry that is leaving the cache.
  #[inline]
  fn unlink_lru(&mut self, entry: &Entry) {
    if self.policy == EvictPolicy::Lru {
      self.lru.remove(&entry.touch.get());
    }
  }

  /// Whether a fresh negative answer covers `key`.
  fn neg_active(&mut self, key: &str, now: SystemTime) -> bool {
    match self.neg.get(key) {
      Some(neg) if neg.until > now => true,
      Some(_) => {
        self.neg.remove(key);
        false
      }
      None => false,
    }
  }

  /// Stores a negative answer under `key`.
  fn neg_insert(&mut self, key: Key, ttl: Duration, now: SystemTime) {
    if self.max_neg_cnt == 0 || self.neg.contains_key(&key) {
      return;
    }
    // A deadline the clock cannot represent is not cacheable.
    let Some(until) = now.checked_add(ttl) else {
      return;
    };
    while self.neg.len() >= self.max_neg_cnt {
      if !self.pop_neg() {
        break;
      }
    }
    self.next_epoch = self.next_epoch.wrapping_add(1);
    let epoch = self.next_epoch;
    self.neg.insert(Rc::clone(&key), NegEntry { until, epoch });
    self.neg_queue.push_back((key, epoch));
    // Expired answers only leave the map, so bound the queue without waiting
    // for the next sweep.
    while self.neg_queue.len() > self.max_neg_queue {
      self.pop_neg();
    }
  }

  /// Drops the oldest queue item and its map entry when it is still current.
  ///
  /// Returns whether an item was popped; a stale item leaves the map alone so
  /// a reinserted answer under the same key survives.
  fn pop_neg(&mut self) -> bool {
    let Some((key, epoch)) = self.neg_queue.pop_front() else {
      return false;
    };
    if self.neg.get(&*key).is_some_and(|neg| neg.epoch == epoch) {
      self.neg.remove(&*key);
    }
    true
  }

  /// Returns a prepared entry to its owner, caching it only if still current.
  fn insert(
    &mut self,
    prepared: Prepared,
    loaded_host: Option<&str>,
    scope: Option<CertScope>,
    now: SystemTime,
    load: &Load,
  ) -> Rc<Entry> {
    let site = site_of(&load.key, scope);
    let epoch = self.next_epoch.wrapping_add(1);
    let entry = Rc::new(Entry {
      tcp: prepared.tcp,
      quic: prepared.quic,
      not_after: prepared.not_after,
      sha256: prepared.sha256,
      loaded_host: loaded_host.map(Box::from),
      epoch,
      freq: Cell::new(0),
      touch: Cell::new(0),
      last_use: Cell::new(now),
    });
    let blocked = match site {
      Site::Default => Block::Default,
      Site::Wild(_) => Block::Wild,
      Site::Exact(_) => Block::All,
    };
    if load.block.get() >= blocked || self.max_cert_cnt == 0 {
      return entry;
    }
    self.neg.remove(&*load.key);
    self.next_epoch = epoch;
    match site {
      Site::Default => self.default = Some(Rc::clone(&entry)),
      Site::Exact(key) => {
        let old = self.exact.insert(Rc::clone(&key), Rc::clone(&entry));
        if let Some(old) = old {
          self.unlink_lru(&old);
        }
        self.policy_insert(
          SlotRef {
            key,
            place: Place::Exact,
            epoch,
          },
          &entry,
        );
      }
      Site::Wild(key) => {
        let old = self.wild.insert(Rc::clone(&key), Rc::clone(&entry));
        if let Some(old) = old {
          self.unlink_lru(&old);
        }
        self.policy_insert(
          SlotRef {
            key,
            place: Place::Wild,
            epoch,
          },
          &entry,
        );
      }
    }
    entry
  }

  /// Adds one slot to the configured eviction policy.
  fn policy_insert(&mut self, slot: SlotRef, entry: &Rc<Entry>) {
    match self.policy {
      EvictPolicy::S3Fifo => {
        if self.main_cap > 0 && self.ghost_set.remove(&*slot.key).is_some() {
          self.main.push_back(slot);
          self.trim_main();
        } else {
          self.small.push_back(slot);
          self.trim_small();
        }
      }
      EvictPolicy::Lru => {
        let seq = self.next_seq();
        entry.touch.set(seq);
        self.lru.insert(seq, slot);
        self.trim_lru();
      }
    }
  }

  /// Keeps the S3-FIFO small queue within its bound.
  fn trim_small(&mut self) {
    while self.small.len() > self.small_cap {
      let Some(slot) = self.small.pop_front() else {
        break;
      };
      let Some(entry) = self.slot_entry(&slot) else {
        continue;
      };
      if entry.freq.get() > 0 && self.main_cap > 0 {
        entry.freq.set(entry.freq.get() - 1);
        self.main.push_back(slot);
        self.trim_main();
      } else {
        self.evict_slot(&slot);
        self.ghost_push(slot.key);
      }
    }
  }

  /// Keeps the S3-FIFO main queue within its bound.
  fn trim_main(&mut self) {
    while self.main.len() > self.main_cap {
      let Some(slot) = self.main.pop_front() else {
        break;
      };
      let Some(entry) = self.slot_entry(&slot) else {
        continue;
      };
      if entry.freq.get() > 0 {
        entry.freq.set(entry.freq.get() - 1);
        self.main.push_back(slot);
      } else {
        self.evict_slot(&slot);
        self.ghost_push(slot.key);
      }
    }
  }

  /// Evicts the least recently touched entries until the bound holds.
  fn trim_lru(&mut self) {
    while self.entry_cnt() > self.max_cert_cnt {
      let Some((seq, slot)) = self.lru.pop_first() else {
        break;
      };
      if self
        .slot_entry(&slot)
        .is_some_and(|entry| entry.touch.get() == seq)
      {
        self.evict_slot(&slot);
      }
    }
  }

  /// Reads the entry a slot still names, rejecting stale queue items.
  fn slot_entry(&self, slot: &SlotRef) -> Option<Rc<Entry>> {
    let map = match slot.place {
      Place::Exact => &self.exact,
      Place::Wild => &self.wild,
    };
    let entry = map.get(&*slot.key)?;
    (entry.epoch == slot.epoch).then(|| Rc::clone(entry))
  }

  /// Removes the entry a slot still names.
  fn evict_slot(&mut self, slot: &SlotRef) {
    let map = match slot.place {
      Place::Exact => &mut self.exact,
      Place::Wild => &mut self.wild,
    };
    if !map
      .get(&*slot.key)
      .is_some_and(|entry| entry.epoch == slot.epoch)
    {
      return;
    }
    let entry = map.remove(&*slot.key);
    if let Some(entry) = entry {
      self.unlink_lru(&entry);
    }
  }

  /// Records an evicted key so a returning scan entry enters the main queue.
  fn ghost_push(&mut self, key: Key) {
    if self.ghost_cap == 0 || self.ghost_set.contains_key(&key) {
      return;
    }
    self.ghost_epoch = self.ghost_epoch.wrapping_add(1);
    let epoch = self.ghost_epoch;
    self.ghost_set.insert(Rc::clone(&key), epoch);
    self.ghost.push_back((key, epoch));
    while self.ghost.len() > self.ghost_cap {
      let Some((old, old_epoch)) = self.ghost.pop_front() else {
        break;
      };
      if self.ghost_set.get(&*old) == Some(&old_epoch) {
        self.ghost_set.remove(&*old);
      }
    }
  }

  /// Drops expired, soon-expiring and idle entries and returns the loader
  /// reports for the expired ones.
  fn sweep(&mut self, now: SystemTime) -> Vec<Expired> {
    let mut dead: Vec<(Key, Place)> = Vec::new();
    let mut expired = Vec::new();
    sweep_map(
      &self.exact,
      Place::Exact,
      now,
      self.evict_lead,
      self.idle_ttl,
      &mut dead,
      &mut expired,
    );
    sweep_map(
      &self.wild,
      Place::Wild,
      now,
      self.evict_lead,
      self.idle_ttl,
      &mut dead,
      &mut expired,
    );
    if let Some(entry) = self.default.clone() {
      match classify(&entry, now, self.evict_lead, self.idle_ttl) {
        Sweep::Expired => {
          self.default = None;
          expired.push(expired_of(&entry));
        }
        Sweep::Evict => self.default = None,
        Sweep::Keep => {}
      }
    }
    for (key, place) in dead {
      self.remove(place, &key);
    }
    self.compact(now);
    expired
  }

  /// Drops expired negative answers and stale policy queue items.
  fn compact(&mut self, now: SystemTime) {
    self.neg.retain(|_, neg| neg.until > now);
    let neg_key = mem::take(&mut self.neg_queue);
    self.neg_queue = neg_key
      .into_iter()
      .filter(|(key, epoch)| self.neg.get(&**key).is_some_and(|neg| neg.epoch == *epoch))
      .collect();

    let small = mem::take(&mut self.small);
    self.small = small
      .into_iter()
      .filter(|slot| self.slot_entry(slot).is_some())
      .collect();
    let main = mem::take(&mut self.main);
    self.main = main
      .into_iter()
      .filter(|slot| self.slot_entry(slot).is_some())
      .collect();
    let ghost = mem::take(&mut self.ghost);
    self.ghost = ghost
      .into_iter()
      .filter(|(key, epoch)| self.ghost_set.get(&**key) == Some(epoch))
      .collect();
  }

  /// Removes every entry that could answer `host` and its negative answer.
  fn invalidate(&mut self, host: &str) {
    self.remove(Place::Exact, host);
    let suffix = wildcard_suffix(host);
    if let Some(suffix) = suffix {
      self.remove(Place::Wild, suffix);
    }
    self.neg.remove(host);
    // The default entry answers every host, so it may hold the stale bundle
    // for `host` as well. Dropping it makes the next resolution reload; hosts
    // that shared it reload on their next request too.
    self.default = None;
    // The loader chooses the scope after it resumes. Record which sites are
    // stale now without cancelling the owner or discarding unrelated answers.
    for load in self.inflight.values() {
      let block = if &*load.key == host {
        Block::All
      } else if suffix.is_some() && suffix == wildcard_suffix(&load.key) {
        Block::Wild
      } else {
        Block::Default
      };
      load.block.set(load.block.get().max(block));
    }
  }
}

/// Sweep decision for one entry.
enum Sweep {
  /// Keep the entry.
  Keep,
  /// Remove the entry without telling the loader.
  Evict,
  /// Remove the entry and report it as expired.
  Expired,
}

/// Classifies one entry against the sweep windows.
fn classify(
  entry: &Entry,
  now: SystemTime,
  evict_lead: Duration,
  idle_ttl: Option<Duration>,
) -> Sweep {
  if entry.not_after <= now {
    return Sweep::Expired;
  }
  if now
    .checked_add(evict_lead)
    .is_some_and(|limit| entry.not_after <= limit)
  {
    return Sweep::Evict;
  }
  if idle_ttl.is_some_and(|ttl| {
    now
      .duration_since(entry.last_use.get())
      .is_ok_and(|idle| idle >= ttl)
  }) {
    return Sweep::Evict;
  }
  Sweep::Keep
}

/// Collects the entries of one map a sweep removes.
#[expect(
  clippy::too_many_arguments,
  reason = "the sweep windows and the two output lists stay explicit"
)]
fn sweep_map(
  map: &HashMap<Key, Rc<Entry>>,
  place: Place,
  now: SystemTime,
  evict_lead: Duration,
  idle_ttl: Option<Duration>,
  dead: &mut Vec<(Key, Place)>,
  expired: &mut Vec<Expired>,
) {
  for (key, entry) in map {
    match classify(entry, now, evict_lead, idle_ttl) {
      Sweep::Keep => {}
      Sweep::Evict => dead.push((Rc::clone(key), place)),
      Sweep::Expired => {
        expired.push(expired_of(entry));
        dead.push((Rc::clone(key), place));
      }
    }
  }
}

/// Captures the loader report of one expired entry.
fn expired_of(entry: &Entry) -> Expired {
  Expired {
    host: entry.loaded_host.clone(),
    not_after: entry.not_after,
    sha256: entry.sha256,
  }
}

/// Chooses the site a loaded bundle occupies.
///
/// The key is already normalized, so a mixed-case SNI lands under the same key
/// the next lookup reads.
fn site_of(key: &Key, scope: Option<CertScope>) -> Site {
  if key.is_empty() {
    return Site::Default;
  }
  match scope {
    Some(CertScope::Default) => Site::Default,
    Some(CertScope::Wildcard) => match wildcard_suffix(key) {
      Some(suffix) => Site::Wild(Rc::from(suffix)),
      None => Site::Exact(Rc::clone(key)),
    },
    Some(CertScope::Exact) | None => Site::Exact(Rc::clone(key)),
  }
}

/// Releases one owned flight when the resolver stops, however it stops.
struct FlightGuard<'a, L: CertLoader, C: Clock> {
  /// Store whose flight table this guard owns.
  inner: &'a Inner<L, C>,
  /// Host key of the flight.
  key: &'a str,
}

impl<L: CertLoader, C: Clock> Drop for FlightGuard<'_, L, C> {
  fn drop(&mut self) {
    // A waiter can synchronously re-enter the store from its waker.
    let load = self.inner.state.borrow_mut().inflight.remove(self.key);
    if let Some(load) = load {
      load.notify.notify_waiter_li();
    }
    // Broadcast instead of waking only the front waiter: the woken task may
    // answer from the cache without claiming the freed slot, which would
    // strand every waiter behind it. A broadcast never stores a permit, so an
    // idle release cannot fake a later wakeup.
    self.inner.slot.notify_waiter_li();
  }
}

/// Clones one shared rustls configuration.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
#[inline]
fn share<T>(cfg: &SharedCfg<T>) -> SharedCfg<T> {
  Arc::clone(cfg)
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
  /// Wakes every task waiting for an in-flight slot.
  slot: Notify,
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

  /// Resolves one entry and shares a cache miss through singleflight.
  async fn resolve(&self, host: Option<&str>) -> Option<Rc<Entry>> {
    let norm = norm_host(host);
    let host_key = norm.as_ref();
    loop {
      let now = self.inner.clock.now();
      let lookup = self.inner.state.borrow_mut().lookup(host_key, now);
      match lookup {
        Lookup::Hit(entry) => return Some(entry),
        Lookup::Expired(expired) => {
          self.remove_expired(&expired).await;
          // Reload once through the normal path; a certificate the loader still
          // reports expired lands in the negative cache instead of looping.
          continue;
        }
        Lookup::Miss => {}
      }
      let negative = self.inner.state.borrow_mut().neg_active(host_key, now);
      if negative {
        return None;
      }
      match self.claim_flight(host_key) {
        Flight::Wait(load) => {
          load.notify.notified().await;
          continue;
        }
        Flight::Full => {
          // A zero bound can never hand out a slot, so answer the miss as
          // absent instead of parking forever.
          if self.inner.cfg.max_inflight_load == 0 {
            return None;
          }
          self.inner.slot.notified().await;
          continue;
        }
        Flight::Lead(load) => {
          // The guard releases the flight even when this future is cancelled
          // mid-load, so a dropped connection never strands the host.
          let _flight = FlightGuard {
            inner: &self.inner,
            key: &load.key,
          };
          return self.load(&load, host).await;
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

#[cfg(test)]
#[path = "../tests/unit/store.rs"]
mod test;
