use rustls::server::ResolvesServerCertUsingSni;

use super::*;

/// Cached entry that needs no real certificate material.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS configuration"
)]
fn dummy_entry(epoch: u64, not_after: SystemTime) -> Rc<Entry> {
  let build = || {
    Arc::new(
      ServerConfig::builder_with_provider(Arc::new(rustls_graviola_quic::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("default protocol versions")
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(ResolvesServerCertUsingSni::new())),
    )
  };
  Rc::new(Entry {
    tcp: build(),
    quic: build(),
    not_after,
    sha256: [0; 32],
    loaded_host: None,
    epoch,
    last_use: Cell::new(SystemTime::UNIX_EPOCH),
  })
}

#[test]
fn s3fifo_hits_reinsert_and_remove_keep_index_in_sync() {
  let cfg = CertStoreCfg::new().with_max_cert_cnt(3);
  let mut state = State::new(&cfg);
  let dup_key: Key = Rc::from("dup.example");
  for epoch in 1..=8u64 {
    let entry = dummy_entry(epoch, SystemTime::UNIX_EPOCH);
    state.exact.insert(Rc::clone(&dup_key), Rc::clone(&entry));
    state.s3fifo_insert(Place::Exact, Rc::clone(&dup_key), epoch);
    state.touch(Rc::clone(&dup_key), Place::Exact);
    assert_eq!(state.s3fifo.len(), state.entry_cnt());
  }
  assert_eq!(
    state.entry_cnt(),
    1,
    "reinserts never pile up stale entries"
  );

  for idx in 1..=32u64 {
    let key: Key = Rc::from(format!("h{idx}.example").as_str());
    let entry = dummy_entry(idx + 10, SystemTime::UNIX_EPOCH);
    state.exact.insert(Rc::clone(&key), Rc::clone(&entry));
    state.s3fifo_insert(Place::Exact, key, idx + 10);
    assert_eq!(state.s3fifo.len(), state.entry_cnt());
    assert!(state.entry_cnt() <= 3, "capacity stays bounded");
  }
  state.remove(Place::Exact, "h32.example");
  assert_eq!(state.s3fifo.len(), state.entry_cnt());
}

#[test]
fn an_unrepresentable_negative_ttl_is_not_cached() {
  let cfg = CertStoreCfg::new().with_max_neg_cnt(2);
  let mut state = State::new(&cfg);
  let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_767_225_600);
  state.neg_insert(Rc::from("h.example"), Duration::MAX, now);
  assert_eq!(state.neg.len(), 0, "the deadline is not representable");
  assert!(state.neg_queue.is_empty());
}

#[test]
fn the_negative_queue_stays_bounded_without_a_sweep() {
  let cfg = CertStoreCfg::new()
    .with_max_neg_cnt(2)
    .with_neg_ttl(Duration::from_secs(1));
  let mut state = State::new(&cfg);
  let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_767_225_600);
  for idx in 0..200u64 {
    let now = base + Duration::from_secs(idx * 2);
    let key: Key = Rc::from("hot.example");
    // The expired answer leaves the map but keeps its stale queue item.
    assert!(!state.neg_active(&key, now));
    state.neg_insert(key, Duration::from_secs(1), now);
  }
  assert!(state.neg.len() <= 2);
  assert!(state.neg_queue.len() <= state.max_neg_queue);
}

#[test]
fn s3fifo_stays_in_sync_across_ten_thousand_evictions_invalidations_and_sweeps() {
  let cfg = CertStoreCfg::new().with_max_cert_cnt(1024);
  let mut state = State::new(&cfg);
  let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
  let live_not_after = now + Duration::from_secs(7 * 86_400);

  // Phase 1: fill all 1024 slots with non-expiring entries, then force >8,000 genuine
  // S3-FIFO capacity evictions with matching non-zero epochs on Entry and EvictGuard.
  for epoch in 1..=9_500_u64 {
    let key: Key = Rc::from(format!("h{epoch}.example").as_str());
    let entry = dummy_entry(epoch, live_not_after);
    state.exact.insert(Rc::clone(&key), Rc::clone(&entry));
    state.s3fifo_insert(Place::Exact, key, epoch);
    if epoch >= 1024 {
      assert_eq!(state.entry_cnt(), 1024);
    }
    assert_eq!(state.s3fifo.len(), state.entry_cnt());
  }
  assert!(!state.exact.contains_key("h1.example"));
  assert!(state.exact.contains_key("h9500.example"));

  // Phase 2: interleave genuine capacity evictions, invalidations, and selective sweeps
  // where only specific expired batches are dropped by `sweep(now)`.
  for epoch in 9_501_u64..=12_000_u64 {
    let key: Key = Rc::from(format!("h{epoch}.example").as_str());
    let not_after = if epoch % 250 == 0 {
      now
    } else {
      live_not_after
    };
    let entry = dummy_entry(epoch, not_after);
    state.exact.insert(Rc::clone(&key), Rc::clone(&entry));
    state.s3fifo_insert(Place::Exact, key, epoch);
    if epoch % 5 == 0 {
      let stale = format!("h{}.example", epoch - 1);
      state.invalidate(&stale);
    }
    if epoch % 500 == 0 {
      let _ = state.sweep(now);
    }
    assert!(state.entry_cnt() <= 1024);
    assert_eq!(state.s3fifo.len(), state.entry_cnt());
  }
  assert!(state.entry_cnt() > 500);
  assert!(state.exact.contains_key("h11998.example"));
}
