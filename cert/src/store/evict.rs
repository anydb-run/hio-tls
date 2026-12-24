//! Eviction policies, sweep passes and invalidation helpers for `CertStore`.

use core::{mem, time::Duration};
use std::{rc::Rc, time::SystemTime};

use hio_cert_trait::{CertLoader, CertScope};
use ihash::HashMap;

use super::{
  Block, CacheKey, Entry, EvictPolicy, EvictedLog, Expired, Inner, Key, Place, Site, SlotRef,
  state::State,
};
use crate::{Clock, host::wildcard_suffix};

/// Records any live S3-FIFO eviction when `S3Fifo` drops a slot on capacity trim.
pub(super) struct EvictGuard {
  /// Cache partition owning the slot.
  place: Place,
  /// Host or wildcard suffix key.
  key: Key,
  /// Insertion generation; `0` means explicitly removed or disarmed.
  epoch: u64,
  /// Pending eviction log drained immediately after `S3Fifo::insert`.
  evicted: EvictedLog,
}

impl EvictGuard {
  /// Disarms the guard before an explicit removal drops it.
  #[inline]
  pub(super) fn disarm(&mut self) {
    self.epoch = 0;
  }
}

impl Drop for EvictGuard {
  fn drop(&mut self) {
    if self.epoch != 0 {
      self
        .evicted
        .borrow_mut()
        .push((self.place, Rc::clone(&self.key), self.epoch));
    }
  }
}

impl State {
  /// Adds one slot to the configured eviction policy.
  pub(super) fn policy_insert(&mut self, slot: SlotRef, entry: &Rc<Entry>) {
    match self.policy {
      EvictPolicy::S3Fifo => {
        if self.max_cert_cnt == 0 {
          return;
        }
        let guard = EvictGuard {
          place: slot.place,
          key: Rc::clone(&slot.key),
          epoch: slot.epoch,
          evicted: Rc::clone(&self.evicted),
        };
        let _ = self.s3fifo.insert(
          CacheKey {
            place: slot.place,
            key: slot.key,
          },
          guard,
          1,
        );
        self.drain_s3fifo_evicted();
      }
      EvictPolicy::Lru => {
        let seq = self.next_seq();
        entry.touch.set(seq);
        self.lru.insert(seq, slot);
        self.trim_lru();
      }
    }
  }

  /// Removes any map entries evicted during the last `S3Fifo::insert`.
  fn drain_s3fifo_evicted(&mut self) {
    let mut evicted = self.evicted.borrow_mut();
    for (place, key, epoch) in evicted.drain(..) {
      let map = match place {
        Place::Exact => &mut self.exact,
        Place::Wild => &mut self.wild,
      };
      if map.get(&*key).is_some_and(|entry| entry.epoch == epoch) {
        map.remove(&*key);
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
    if let Some(entry) = map.remove(&*slot.key) {
      self.unlink_lru(&entry);
    }
  }

  /// Drops expired, soon-expiring and idle entries and returns the loader
  /// reports for the expired ones.
  pub(super) fn sweep(&mut self, now: SystemTime) -> Vec<Expired> {
    let window = SweepWindow {
      now,
      evict_lead: self.evict_lead,
      idle_ttl: self.idle_ttl,
    };
    let mut dead: Vec<(Key, Place)> = Vec::new();
    let mut expired = Vec::new();
    sweep_map(&self.exact, Place::Exact, window, &mut dead, &mut expired);
    sweep_map(&self.wild, Place::Wild, window, &mut dead, &mut expired);
    if let Some(entry) = self.default.clone() {
      match classify(&entry, window) {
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

  /// Drops expired negative answers.
  fn compact(&mut self, now: SystemTime) {
    self.neg.retain(|_, neg| neg.until > now);
    let neg_key = mem::take(&mut self.neg_queue);
    self.neg_queue = neg_key
      .into_iter()
      .filter(|(key, epoch)| self.neg.get(&**key).is_some_and(|neg| neg.epoch == *epoch))
      .collect();
  }

  /// Removes every entry that could answer `host` and its negative answer.
  pub(super) fn invalidate(&mut self, host: &str) {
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

/// Time bounds evaluated during one sweep pass.
#[derive(Clone, Copy)]
struct SweepWindow {
  /// Current wall clock reading.
  now: SystemTime,
  /// Window before expiry in which an entry is evicted early.
  evict_lead: Duration,
  /// Optional idle lifetime ceiling.
  idle_ttl: Option<Duration>,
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
fn classify(entry: &Entry, window: SweepWindow) -> Sweep {
  if entry.not_after <= window.now {
    return Sweep::Expired;
  }
  if window
    .now
    .checked_add(window.evict_lead)
    .is_some_and(|limit| entry.not_after <= limit)
  {
    return Sweep::Evict;
  }
  if window.idle_ttl.is_some_and(|ttl| {
    window
      .now
      .duration_since(entry.last_use.get())
      .is_ok_and(|idle| idle >= ttl)
  }) {
    return Sweep::Evict;
  }
  Sweep::Keep
}

/// Collects the entries of one map a sweep removes.
fn sweep_map(
  map: &HashMap<Key, Rc<Entry>>,
  place: Place,
  window: SweepWindow,
  dead: &mut Vec<(Key, Place)>,
  expired: &mut Vec<Expired>,
) {
  for (key, entry) in map {
    match classify(entry, window) {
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
pub(super) fn expired_of(entry: &Entry) -> Expired {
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
pub(super) fn site_of(key: &Key, scope: Option<CertScope>) -> Site {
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
pub(super) struct FlightGuard<'a, L: CertLoader, C: Clock> {
  /// Store whose flight table this guard owns.
  pub(super) inner: &'a Inner<L, C>,
  /// Host key of the flight.
  pub(super) key: &'a str,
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
