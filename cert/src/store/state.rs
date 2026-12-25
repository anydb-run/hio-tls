//! Cache state, lookups, negative answers and insertions for `CertStore`.

use core::cell::{Cell, RefCell};
use std::{
  collections::VecDeque,
  rc::Rc,
  time::{Duration, SystemTime},
};

use hio_cert_trait::CertScope;
use ihash::{HashMap, HashMapExt};
use s3fifo::S3Fifo;

use super::{
  Block, CacheKey, Entry, EvictedLog, Key, Load, Lookup, NEG_QUEUE_FACTOR, NEG_QUEUE_SLACK,
  NegEntry, Place, Site,
  evict::{EvictGuard, expired_of, site_of},
};
use crate::{CertStoreCfg, bundle::Prepared, host::wildcard_suffix};

/// Cache state of one core.
pub(super) struct State {
  /// Bound on exact and wildcard entries.
  pub(super) max_cert_cnt: usize,
  /// Bound on negative answers.
  pub(super) max_neg_cnt: usize,
  /// Bound on live and stale negative queue items together.
  pub(super) max_neg_queue: usize,
  /// Window before expiry in which the sweep drops an entry.
  pub(super) evict_lead: Duration,
  /// Idle lifetime, when the caller set one.
  pub(super) idle_ttl: Option<Duration>,
  /// Exact-host entries.
  pub(super) exact: HashMap<Key, Rc<Entry>>,
  /// Wildcard-suffix entries.
  pub(super) wild: HashMap<Key, Rc<Entry>>,
  /// Host-less or default-scoped entry.
  pub(super) default: Option<Rc<Entry>>,
  /// S3-FIFO admission, frequency, and ghost tracker.
  pub(super) s3fifo: S3Fifo<CacheKey, EvictGuard>,
  /// Keys evicted from `s3fifo` awaiting removal from `exact`/`wild`.
  pub(super) evicted: EvictedLog,
  /// Negative answers.
  pub(super) neg: HashMap<Key, NegEntry>,
  /// Negative answers in insertion order with their generation.
  pub(super) neg_queue: VecDeque<(Key, u64)>,
  /// Loads currently in flight.
  pub(super) inflight: HashMap<Key, Rc<Load>>,
  /// Generation counter.
  pub(super) next_epoch: u64,
}

impl State {
  /// Builds an empty cache from `cfg`.
  pub(super) fn new(cfg: &CertStoreCfg) -> Self {
    Self {
      max_cert_cnt: cfg.max_cert_cnt,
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
      s3fifo: S3Fifo::new(cfg.max_cert_cnt.max(1)),
      evicted: Rc::new(RefCell::new(Vec::new())),
      neg: HashMap::new(),
      neg_queue: VecDeque::new(),
      inflight: HashMap::new(),
      next_epoch: 0,
    }
  }

  /// Number of cached host entries, excluding the optional default entry.
  #[inline]
  pub(super) fn entry_cnt(&self) -> usize {
    self.exact.len() + self.wild.len()
  }

  /// Looks up `host` and reports expiry instead of serving a stale entry.
  pub(super) fn lookup(&mut self, host: &str, now: SystemTime) -> Lookup {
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
    self.touch(key, place);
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

  /// Counts one reuse on the entry's S3-FIFO bookkeeping.
  pub(super) fn touch(&mut self, key: Key, place: Place) {
    let _ = self.s3fifo.get(&CacheKey { place, key });
  }

  /// Removes one entry from the map it lives in.
  pub(super) fn remove(&mut self, place: Place, key: &str) -> Option<Rc<Entry>> {
    let (owned_key, entry) = match place {
      Place::Exact => self.exact.remove_entry(key)?,
      Place::Wild => self.wild.remove_entry(key)?,
    };
    if let Some(mut guard) = self.s3fifo.remove(&CacheKey {
      place,
      key: owned_key,
    }) {
      guard.disarm();
    }
    Some(entry)
  }

  /// Whether a fresh negative answer covers `key`.
  pub(super) fn neg_active(&mut self, key: &str, now: SystemTime) -> bool {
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
  pub(super) fn neg_insert(&mut self, key: Key, ttl: Duration, now: SystemTime) {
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
  pub(super) fn insert(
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
        self.exact.insert(Rc::clone(&key), Rc::clone(&entry));
        self.s3fifo_insert(Place::Exact, key, epoch);
      }
      Site::Wild(key) => {
        self.wild.insert(Rc::clone(&key), Rc::clone(&entry));
        self.s3fifo_insert(Place::Wild, key, epoch);
      }
    }
    entry
  }
}
