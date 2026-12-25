//! Cache behaviour under a controllable clock and a recording loader.

use core::{
  future::{Future, poll_fn},
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{
  cell::{Cell, RefCell},
  pin::{Pin, pin},
  rc::Rc,
  sync::Arc,
  task::Wake,
  time::{Instant, SystemTime, UNIX_EPOCH},
};

use graviola_quic::hashing::{Hash, HashOutput, Sha256};
use hio_cert::{CertStore, CertStoreCfg, Clock, SharedCfg};
use hio_cert_trait::{CertBundle, CertLoader, CertScope, ExpiredCert};
use hio_exec::{Executor, join, sleep, timeout, yield_now};
#[cfg(target_os = "linux")]
use hio_linux::{LinuxDriver as PlatDriver, LinuxWake as PlatWake};
#[cfg(target_os = "macos")]
use hio_mac::{MacDriver as PlatDriver, MacWake as PlatWake};
use hio_signal::ShutdownFlag;
use hio_tls::SniResolve;
use hio_trait::{DriverCfg, IoResult};
use ihash::{HashMap, HashMapExt};

/// Minimal single-core runtime wrapper backed by the native platform driver.
struct Runtime {
  driver: Rc<PlatDriver>,
  _wake: PlatWake,
}

impl Runtime {
  fn new() -> IoResult<Self> {
    let (driver, wake) = PlatDriver::new(&DriverCfg::new())?;
    Ok(Self {
      driver,
      _wake: wake,
    })
  }

  fn block_on<F: Future>(&self, fut: F) -> F::Output {
    Executor::new(Rc::clone(&self.driver)).block_on(fut)
  }
}

/// Mock wall clock that only moves when a test advances it.
#[derive(Clone)]
struct TestClock {
  /// Current instant.
  now: Rc<Cell<SystemTime>>,
}

impl TestClock {
  /// Starts at `secs` seconds after the Unix epoch.
  fn new(secs: u64) -> Self {
    Self {
      now: Rc::new(Cell::new(UNIX_EPOCH + Duration::from_secs(secs))),
    }
  }

  /// Moves the clock forward by `secs`.
  fn advance(&self, secs: u64) {
    self.now.set(self.now.get() + Duration::from_secs(secs));
  }
}

impl Clock for TestClock {
  #[inline]
  fn now(&self) -> SystemTime {
    self.now.get()
  }
}

/// One removal report the loader observed.
struct Removed {
  /// Host the bundle was loaded for.
  host: Option<String>,
  /// Reported expiry.
  not_after: SystemTime,
  /// Reported leaf digest.
  sha256: [u8; 32],
}

/// State shared by the loader and the test that inspects it.
struct LoaderInner {
  /// Bundles keyed by host.
  bundle_map: RefCell<HashMap<Box<str>, CertBundle>>,
  /// Bundle returned for any host without an exact entry, and for a host-less
  /// load.
  fallback: RefCell<Option<CertBundle>>,
  /// Load calls.
  load_cnt: Cell<usize>,
  /// Removal reports.
  removed: RefCell<Vec<Removed>>,
  /// Whether the next load fails.
  fail: Cell<bool>,
  /// Whether the next load never answers.
  hang: Cell<bool>,
  /// Whether the next load yields once before answering.
  yield_once: Cell<bool>,
  /// Whether every load yields while tracking concurrency.
  track: Cell<bool>,
  /// Loads currently inside the loader.
  active: Cell<usize>,
  /// Highest concurrent load count observed.
  peak: Cell<usize>,
}

/// Recording certificate loader.
#[derive(Clone)]
struct TestLoader {
  /// Shared state.
  inner: Rc<LoaderInner>,
}

impl TestLoader {
  /// Builds an empty loader.
  fn new() -> Self {
    Self {
      inner: Rc::new(LoaderInner {
        bundle_map: RefCell::new(HashMap::new()),
        fallback: RefCell::new(None),
        load_cnt: Cell::new(0),
        removed: RefCell::new(Vec::new()),
        fail: Cell::new(false),
        hang: Cell::new(false),
        yield_once: Cell::new(false),
        track: Cell::new(false),
        active: Cell::new(0),
        peak: Cell::new(0),
      }),
    }
  }

  /// Registers `bundle` for `host`.
  fn add(&self, host: &str, bundle: CertBundle) {
    self
      .inner
      .bundle_map
      .borrow_mut()
      .insert(host.into(), bundle);
  }

  /// Answers every unknown host with `bundle`.
  fn set_fallback(&self, bundle: CertBundle) {
    *self.inner.fallback.borrow_mut() = Some(bundle);
  }

  /// Number of load calls so far.
  fn load_cnt(&self) -> usize {
    self.inner.load_cnt.get()
  }

  /// Removal reports so far.
  fn removed(&self) -> usize {
    self.inner.removed.borrow().len()
  }

  /// Makes the next load fail.
  fn fail_next(&self) {
    self.inner.fail.set(true);
  }

  /// Makes the next load never answer.
  fn hang_next(&self) {
    self.inner.hang.set(true);
  }

  /// Makes every load yield while tracking concurrent entries.
  fn track(&self) {
    self.inner.track.set(true);
  }

  /// Highest concurrent load count observed.
  fn peak(&self) -> usize {
    self.inner.peak.get()
  }

  /// Makes the next load yield once, so a second resolver joins the flight.
  fn yield_next(&self) {
    self.inner.yield_once.set(true);
  }
}

impl CertLoader for TestLoader {
  type Err = &'static str;

  fn load(
    &self,
    host: Option<&str>,
  ) -> impl Future<Output = Result<Option<CertBundle>, Self::Err>> {
    let host = host.map(str::to_owned);
    let inner = Rc::clone(&self.inner);
    let yield_once = inner.yield_once.replace(false);
    let fail = inner.fail.replace(false);
    let hang = inner.hang.replace(false);
    let track = inner.track.get();
    async move {
      inner.load_cnt.set(inner.load_cnt.get() + 1);
      if hang {
        sleep(Duration::from_secs(3600)).await;
      }
      if track {
        let active = inner.active.get() + 1;
        inner.active.set(active);
        inner.peak.set(inner.peak.get().max(active));
        yield_now().await;
        inner.active.set(active - 1);
      }
      if yield_once {
        yield_now().await;
      }
      if fail {
        return Err("store down");
      }
      let exact = host
        .as_deref()
        .and_then(|host| inner.bundle_map.borrow().get(host).cloned());
      Ok(exact.or_else(|| inner.fallback.borrow().clone()))
    }
  }

  fn remove(&self, cert: &ExpiredCert<'_>) -> impl Future<Output = Result<(), Self::Err>> {
    let inner = Rc::clone(&self.inner);
    let host = cert.host.map(str::to_owned);
    let not_after = cert.not_after;
    let sha256 = cert.sha256;
    async move {
      yield_now().await;
      inner.removed.borrow_mut().push(Removed {
        host,
        not_after,
        sha256,
      });
      Ok(())
    }
  }
}

/// One generated certificate bundle and its leaf facts.
struct TestCert {
  /// Bundle handed to the loader.
  bundle: CertBundle,
  /// Leaf expiry.
  expiry: SystemTime,
  /// Leaf DER digest.
  sha256: [u8; 32],
}

/// One fixture leaf and its Unix expiry.
#[derive(Clone, Copy)]
struct Leaf {
  /// Leaf certificate DER.
  der: &'static [u8],
  /// Expiry in seconds since the Unix epoch.
  secs: u64,
}

/// Leaf expiring 2026-01-02, short enough to cross the renewal window.
const LEAF_2026: Leaf = Leaf {
  der: hio_fixture::EXPIRING_2026_CERT_DER,
  secs: hio_fixture::EXPIRING_2026_SECS,
};

/// Leaf expiring 2027-01-01, outside the renewal window at test start.
const LEAF_2027: Leaf = Leaf {
  der: hio_fixture::EXPIRING_2027_CERT_DER,
  secs: hio_fixture::EXPIRING_2027_SECS,
};

/// Builds a bundle from a fixture leaf, valid from 2025-01-01 to its expiry.
fn cert(leaf: Leaf, scope: Option<CertScope>) -> TestCert {
  let expiry = UNIX_EPOCH + Duration::from_secs(leaf.secs);
  let sha256 = match Sha256::hash(leaf.der) {
    HashOutput::Sha256(digest) => digest,
    HashOutput::Sha384(_) | HashOutput::Sha512(_) => panic!("SHA-256 output"),
  };
  let mut bundle = CertBundle::der(
    vec![leaf.der.to_vec().into_boxed_slice()],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  );
  if let Some(scope) = scope {
    bundle = bundle.with_scope(scope);
  }
  TestCert {
    bundle,
    expiry,
    sha256,
  }
}

/// 2026-01-01 12:00 UTC in seconds since the epoch.
const BASE_SEC: u64 = 1_767_225_600 + 43_200;

/// Runs one future on a fresh host runtime.
fn run<F: Future>(fut: F) -> F::Output {
  Runtime::new().expect("host runtime").block_on(fut)
}

/// Polls once with the runtime waker so the loader can yield.
async fn poll_pending<F: Future>(mut fut: Pin<&mut F>) {
  poll_fn(|cx| {
    assert!(fut.as_mut().poll(cx).is_pending());
    Poll::Ready(())
  })
  .await;
}

/// Builds the cache under test.
fn store(
  loader: &TestLoader,
  clock: &TestClock,
  cfg: CertStoreCfg,
) -> CertStore<TestLoader, TestClock> {
  CertStore::new(loader.clone(), clock.clone(), cfg)
}

#[test]
fn sni_resolver_caches_per_host() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, None);
  loader.add("a.example.com", leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(
      SniResolve::resolve(&store, Some("a.example.com"))
        .await
        .is_some()
    );
    assert!(
      SniResolve::resolve(&store, Some("a.example.com"))
        .await
        .is_some()
    );
  });
  assert_eq!(loader.load_cnt(), 1, "the resolver reuses the cache");
}

#[test]
fn a_cold_host_loads_once_and_serves_the_cache_afterwards() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, None);
  loader.add("a.example.com", leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_some());
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_some());
    assert!(store.resolve_quic(Some("a.example.com")).await.is_some());
  });
  assert_eq!(loader.load_cnt(), 1);
  assert_eq!(store.cert_cnt(), 1);
}

#[test]
fn concurrent_misses_share_one_load() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  loader.yield_next();
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    let (a, b) = join(
      store.resolve_tcp(Some("sf.example.com")),
      store.resolve_tcp(Some("sf.example.com")),
    )
    .await;
    assert!(a.is_some(), "the owner resolves");
    assert!(b.is_some(), "the waiter reuses the owner's result");
  });
  assert_eq!(loader.load_cnt(), 1, "one load serves both requests");
}

#[test]
fn a_wildcard_bundle_answers_sibling_hosts() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, Some(CertScope::Wildcard));
  loader.add("a.example.com", leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_some());
    assert!(store.resolve_tcp(Some("b.example.com")).await.is_some());
    assert!(
      store
        .resolve_tcp(Some("deep.b.example.com"))
        .await
        .is_none(),
      "a two-label child is outside the wildcard"
    );
  });
  assert_eq!(
    loader.load_cnt(),
    2,
    "one wildcard entry serves the siblings"
  );
  assert_eq!(store.cert_cnt(), 1, "no duplicate entry per subdomain");
}

#[test]
fn the_apex_is_not_served_by_its_wildcard() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, Some(CertScope::Wildcard));
  loader.add("a.example.com", leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_some());
    assert!(store.resolve_tcp(Some("example.com")).await.is_none());
  });
  assert_eq!(loader.load_cnt(), 2, "the apex triggers its own lookup");
}

#[test]
fn s3fifo_keeps_a_reused_entry_through_a_scan() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  let cfg = CertStoreCfg::new().with_max_cert_cnt(10);
  let store = store(&loader, &clock, cfg);

  run(async {
    for _ in 0..4 {
      assert!(store.resolve_tcp(Some("hot.example.com")).await.is_some());
    }
    let before = loader.load_cnt();
    for idx in 0..30 {
      let host = format!("scan{idx}.example.com");
      assert!(store.resolve_tcp(Some(&host)).await.is_some());
    }
    assert!(
      store.resolve_tcp(Some("hot.example.com")).await.is_some(),
      "the reused entry survives the scan"
    );
    assert_eq!(loader.load_cnt(), before + 30, "the scan never reloads hot");
  });
  assert!(store.cert_cnt() <= 10);
}

#[test]
fn a_reentered_key_survives_the_single_slot_cache() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  let cfg = CertStoreCfg::new().with_max_cert_cnt(1);
  let store = store(&loader, &clock, cfg);

  run(async {
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_some());
    assert!(store.resolve_tcp(Some("b.example.com")).await.is_some());
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_some());
    assert_eq!(loader.load_cnt(), 3);
    assert!(
      store.resolve_tcp(Some("a.example.com")).await.is_some(),
      "the re-entered key owns the only slot"
    );
    assert_eq!(
      loader.load_cnt(),
      3,
      "a ghost admission must not evict itself"
    );
  });
  assert_eq!(store.cert_cnt(), 1);
}

#[test]
fn max_cert_cnt_bounds_the_cache() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  let cfg = CertStoreCfg::new().with_max_cert_cnt(4);
  let store = store(&loader, &clock, cfg);

  run(async {
    for idx in 0..10 {
      let host = format!("c{idx}.example.com");
      assert!(store.resolve_tcp(Some(&host)).await.is_some());
    }
    assert_eq!(store.cert_cnt(), 4, "the bound holds after ten misses");
    let before = loader.load_cnt();
    assert!(store.resolve_tcp(Some("c9.example.com")).await.is_some());
    assert_eq!(loader.load_cnt(), before, "the newest entry is cached");
    assert!(store.resolve_tcp(Some("c0.example.com")).await.is_some());
    assert_eq!(
      loader.load_cnt(),
      before + 1,
      "the oldest entry was evicted"
    );
  });
}

#[test]
fn a_sweep_drops_soon_expiring_entries_without_removing_them() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  // Midnight after the 12:00 base leaves twelve hours of validity.
  let leaf = cert(LEAF_2026, None);
  loader.add("soon.example.com", leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("soon.example.com")).await.is_some());
    store.sweep().await;
  });
  assert_eq!(store.cert_cnt(), 0, "the entry was evicted");
  assert_eq!(
    loader.removed(),
    0,
    "a near-expiry eviction keeps the store"
  );
}

#[test]
fn a_sweep_reports_an_expired_entry_and_negatively_caches_the_reload() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2026, None);
  let expiry = leaf.expiry;
  let sha256 = leaf.sha256;
  loader.add("exp.example.com", leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("exp.example.com")).await.is_some());
  });
  clock.advance(48 * 3600);
  run(store.sweep());
  assert_eq!(store.cert_cnt(), 0, "the expired entry left the cache");
  assert_eq!(loader.removed(), 1, "the loader saw the expiry");
  {
    let removed = loader.inner.removed.borrow();
    assert_eq!(removed[0].host.as_deref(), Some("exp.example.com"));
    assert_eq!(removed[0].not_after, expiry);
    assert_eq!(removed[0].sha256, sha256);
  }

  run(async {
    assert!(
      store.resolve_tcp(Some("exp.example.com")).await.is_none(),
      "the stale certificate is rejected on load"
    );
    assert_eq!(loader.removed(), 2, "the stale load reports expiry again");
    let before = loader.load_cnt();
    assert!(store.resolve_tcp(Some("exp.example.com")).await.is_none());
    assert_eq!(loader.load_cnt(), before, "the negative answer is reused");
  });
  assert_eq!(store.neg_cnt(), 1);

  clock.advance(61);
  run(async {
    let before = loader.load_cnt();
    assert!(store.resolve_tcp(Some("exp.example.com")).await.is_none());
    assert_eq!(loader.load_cnt(), before + 1, "the negative answer expired");
  });
}

#[test]
fn a_cache_hit_past_expiry_removes_and_reloads_once() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let stale = cert(LEAF_2026, None);
  loader.add("renew.example.com", stale.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("renew.example.com")).await.is_some());
  });
  let fresh = cert(LEAF_2027, None);
  loader.add("renew.example.com", fresh.bundle);
  clock.advance(48 * 3600);
  run(async {
    assert!(
      store.resolve_tcp(Some("renew.example.com")).await.is_some(),
      "the hit reloaded a fresh certificate"
    );
  });
  assert_eq!(loader.removed(), 1, "the stale hit was reported once");
  assert_eq!(store.cert_cnt(), 1);
}

#[test]
fn a_cache_hit_that_stays_expired_returns_none_without_looping() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let stale = cert(LEAF_2026, None);
  loader.add("stay.example.com", stale.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("stay.example.com")).await.is_some());
  });
  clock.advance(48 * 3600);
  run(async {
    assert!(store.resolve_tcp(Some("stay.example.com")).await.is_none());
  });
  assert_eq!(loader.removed(), 2, "both the hit and the reload reported");
  assert_eq!(store.neg_cnt(), 1);
}

#[test]
fn a_transient_failure_uses_a_short_negative_answer_and_never_removes() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  loader.fail_next();
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("err.example.com")).await.is_none());
  });
  assert_eq!(loader.removed(), 0, "a transient error is not an expiry");
  assert_eq!(store.neg_cnt(), 1);

  run(async {
    let before = loader.load_cnt();
    assert!(store.resolve_tcp(Some("err.example.com")).await.is_none());
    assert_eq!(loader.load_cnt(), before, "the short answer is reused");
  });
  clock.advance(6);
  run(async {
    let before = loader.load_cnt();
    assert!(store.resolve_tcp(Some("err.example.com")).await.is_some());
    assert_eq!(loader.load_cnt(), before + 1, "the retry succeeds");
  });
}

#[test]
fn a_mixed_case_host_shares_the_normalized_key() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let raw = "MiXeD.Example.COM";
  loader.add(raw, cert(LEAF_2027, None).bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some(raw)).await.is_some());
    let before = loader.load_cnt();
    assert!(
      store.resolve_tcp(Some("mixed.example.com")).await.is_some(),
      "the lower-case host hits the same entry"
    );
    assert_eq!(loader.load_cnt(), before, "no second load");
  });
  store.invalidate("mixed.EXAMPLE.com");
  assert_eq!(store.cert_cnt(), 0, "invalidate drops the entry");
}

#[test]
fn a_pem_bundle_loads_like_a_der_bundle() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.add(
    "pem.example.com",
    CertBundle::pem(hio_fixture::LOCALHOST_CERT_PEM, hio_fixture::KEY_PEM),
  );
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("pem.example.com")).await.is_some());
  });
  assert_eq!(loader.load_cnt(), 1);
  assert_eq!(store.cert_cnt(), 1);
}

#[test]
fn max_inflight_load_bounds_concurrent_loads() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  loader.track();
  let cfg = CertStoreCfg::new().with_max_inflight_load(1);
  let store = store(&loader, &clock, cfg);

  run(async {
    let (a, b) = join(
      store.resolve_tcp(Some("cap-a.example.com")),
      store.resolve_tcp(Some("cap-b.example.com")),
    )
    .await;
    assert!(a.is_some() && b.is_some());
  });
  assert_eq!(loader.peak(), 1, "the second load waits for a slot");
  assert_eq!(loader.load_cnt(), 2);
}

#[test]
fn a_zero_inflight_bound_answers_misses_as_absent() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  let cfg = CertStoreCfg::new().with_max_inflight_load(0);
  let store = store(&loader, &clock, cfg);

  run(async {
    assert!(store.resolve_tcp(Some("none.example.com")).await.is_none());
  });
  assert_eq!(loader.load_cnt(), 0, "zero slots never start a load");
  assert_eq!(store.cert_cnt(), 0);
}

thread_local! {
  // The callback runs on the owner thread. Keep the single-core store there.
  static WAKE_STORE: Cell<Option<CertStore<TestLoader, TestClock>>> = const { Cell::new(None) };
}

/// Reads the cache from the synchronous wake callback.
struct ReadStore;

impl Wake for ReadStore {
  #[expect(
    clippy::disallowed_types,
    reason = "Wake requires Arc for its receiver"
  )]
  fn wake(self: Arc<Self>) {
    let store = WAKE_STORE.take().expect("registered store");
    let _ = store.cert_cnt();
  }
}

#[test]
fn a_flight_waiter_can_read_the_cache_when_woken() {
  #[expect(clippy::disallowed_types, reason = "Waker::from requires Arc for Wake")]
  let waker = Waker::from(Arc::new(ReadStore));
  let host = Some("wake.example.com");
  for cancel in [false, true] {
    let loader = TestLoader::new();
    loader.set_fallback(cert(LEAF_2027, None).bundle);
    loader.yield_next();
    let store = store(&loader, &TestClock::new(BASE_SEC), CertStoreCfg::new());

    run(async {
      let mut owner = Box::pin(store.resolve_tcp(host));
      poll_pending(owner.as_mut()).await;
      let mut waiter = pin!(store.resolve_quic(host));
      WAKE_STORE.set(Some(store.clone()));
      assert!(
        waiter
          .as_mut()
          .poll(&mut Context::from_waker(&waker))
          .is_pending()
      );
      if cancel {
        drop(owner);
      } else {
        assert!(owner.await.is_some());
      }
      assert!(WAKE_STORE.take().is_none(), "the waiter was woken");
      assert!(waiter.await.is_some());
    });
  }
}

#[test]
fn a_cancelled_owner_releases_the_flight() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  loader.hang_next();
  let cfg = CertStoreCfg::new().with_load_timeout(Duration::from_secs(3600));
  let store = store(&loader, &clock, cfg);

  run(async {
    {
      let mut fut = pin!(store.resolve_tcp(Some("cancel.example.com")));
      let mut cx = Context::from_waker(Waker::noop());
      assert!(
        fut.as_mut().poll(&mut cx).is_pending(),
        "the hung load keeps the resolve pending"
      );
      // Dropping the future must release the flight for the next request.
    }
    let out = timeout(
      Duration::from_secs(2),
      store.resolve_tcp(Some("cancel.example.com")),
    )
    .await;
    assert!(
      out.expect("the released flight loads again").is_some(),
      "the second request resolves"
    );
  });
  assert_eq!(loader.load_cnt(), 2);
}

#[test]
fn a_hung_load_times_out_into_the_error_cache() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.hang_next();
  let cfg = CertStoreCfg::new().with_load_timeout(Duration::from_millis(20));
  let store = store(&loader, &clock, cfg);

  let start = Instant::now();
  run(async {
    assert!(store.resolve_tcp(Some("hang.example.com")).await.is_none());
  });
  assert!(start.elapsed() < Duration::from_secs(5));
  assert_eq!(store.neg_cnt(), 1, "the timeout is a transient failure");
}

#[test]
fn an_idle_entry_is_swept_after_its_ttl() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  let cfg = CertStoreCfg::new().with_idle_ttl(Duration::from_secs(3600));
  let store = store(&loader, &clock, cfg);

  run(async {
    assert!(store.resolve_tcp(Some("idle.example.com")).await.is_some());
  });
  clock.advance(7200);
  run(store.sweep());
  assert_eq!(store.cert_cnt(), 0);
  assert_eq!(loader.removed(), 0);
}

#[test]
fn invalidate_drops_the_entry_and_the_next_request_reloads() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, None);
  loader.add("gone.example.com", leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(Some("gone.example.com")).await.is_some());
  });
  store.invalidate("gone.example.com");
  assert_eq!(store.cert_cnt(), 0);
  run(async {
    let before = loader.load_cnt();
    assert!(store.resolve_tcp(Some("gone.example.com")).await.is_some());
    assert_eq!(loader.load_cnt(), before + 1);
  });
}

#[test]
fn invalidate_blocks_only_an_overlapping_flight_result() {
  let host = "a.example.com";
  let sibling = "b.example.com";
  let other = "a.other.com";
  for (loading, scope, invalidated, reload) in [
    (Some(host), None, host, true),
    (Some(sibling), Some(CertScope::Wildcard), host, true),
    (None, None, host, true),
    (Some(other), Some(CertScope::Default), host, true),
    (
      Some("localhost"),
      Some(CertScope::Wildcard),
      "localhost",
      true,
    ),
    (Some(sibling), Some(CertScope::Exact), host, false),
    (Some(other), Some(CertScope::Wildcard), host, false),
    (
      Some("localhost"),
      Some(CertScope::Wildcard),
      "example.com",
      false,
    ),
  ] {
    let loader = TestLoader::new();
    loader.set_fallback(cert(LEAF_2026, scope).bundle);
    loader.yield_next();
    let store = store(&loader, &TestClock::new(BASE_SEC), CertStoreCfg::new());
    run(async {
      let mut owner = pin!(store.resolve_tcp(loading));
      poll_pending(owner.as_mut()).await;
      store.invalidate(&invalidated.to_ascii_uppercase());
      store.invalidate("unrelated.test");
      assert!(owner.await.is_some());
      loader.set_fallback(cert(LEAF_2027, None).bundle);
      let next = if reload { Some(invalidated) } else { loading };
      assert!(store.resolve_quic(next).await.is_some());
      assert!(store.resolve_tcp(next).await.is_some());
      assert_eq!(loader.load_cnt(), 1 + usize::from(reload), "{loading:?}");
    });
  }
}

#[test]
fn invalidate_checks_negative_answer_after_load_or_expired_removal() {
  let host = "miss.example.com";
  for (fail, expired, invalidate) in [
    (false, false, host),
    (true, false, host),
    (false, true, host),
    (false, false, "other.example.com"),
  ] {
    let loader = TestLoader::new();
    if expired {
      loader.set_fallback(cert(LEAF_2026, None).bundle);
    } else {
      loader.yield_next();
    }
    if fail {
      loader.fail_next();
    }
    let store = store(
      &loader,
      &TestClock::new(LEAF_2026.secs + 1),
      CertStoreCfg::new(),
    );
    run(async {
      let mut owner = pin!(store.resolve_tcp(Some(host)));
      poll_pending(owner.as_mut()).await;
      store.invalidate(invalidate);
      assert!(owner.await.is_none());
      assert_eq!(loader.removed(), usize::from(expired));
      assert_eq!(store.neg_cnt(), usize::from(invalidate != host));
      loader.set_fallback(cert(LEAF_2027, None).bundle);
      assert_eq!(
        store.resolve_quic(Some(host)).await.is_some(),
        invalidate == host
      );
      assert_eq!(
        store.resolve_tcp(Some(host)).await.is_some(),
        invalidate == host
      );
      assert_eq!(loader.load_cnt(), 1 + usize::from(invalidate == host));
    });
  }
}

#[test]
fn invalidate_keeps_same_key_and_slot_waiters_live() {
  let loader = TestLoader::new();
  loader.set_fallback(cert(LEAF_2027, None).bundle);
  loader.yield_next();
  let cfg = CertStoreCfg::new().with_max_inflight_load(1);
  let store = store(&loader, &TestClock::new(BASE_SEC), cfg);
  run(async {
    let host = "a.example.com";
    let mut owner = pin!(store.resolve_tcp(Some(host)));
    let mut same = pin!(store.resolve_quic(Some(host)));
    let mut slot = pin!(store.resolve_tcp(Some("b.example.com")));
    poll_pending(owner.as_mut()).await;
    poll_pending(same.as_mut()).await;
    poll_pending(slot.as_mut()).await;
    store.invalidate(host);
    assert!(owner.await.is_some());
    assert!(same.await.is_some());
    assert!(slot.await.is_some());
    assert_eq!(loader.load_cnt(), 3);
  });
}

#[test]
fn tcp_and_quic_share_one_entry_but_keep_their_alpn_lists() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, None);
  loader.add("alpn.example.com", leaf.bundle);
  let cfg = CertStoreCfg::new()
    .with_alpn_tcp(vec![b"h2".to_vec(), b"http/1.1".to_vec()])
    .with_alpn_quic(vec![b"h3".to_vec()]);
  let store = store(&loader, &clock, cfg);

  run(async {
    let tcp = store
      .resolve_tcp(Some("alpn.example.com"))
      .await
      .expect("tcp configuration");
    let quic = store
      .resolve_quic(Some("alpn.example.com"))
      .await
      .expect("quic configuration");
    assert_eq!(tcp.alpn_protocols, [b"h2".to_vec(), b"http/1.1".to_vec()]);
    assert_eq!(quic.alpn_protocols, [b"h3".to_vec()]);
  });
  assert_eq!(loader.load_cnt(), 1);
}

#[test]
fn a_default_bundle_answers_a_hostless_request_and_every_host() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, Some(CertScope::Default));
  loader.set_fallback(leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    assert!(store.resolve_tcp(None).await.is_some());
    assert!(store.resolve_tcp(Some("any.example.com")).await.is_some());
  });
  assert_eq!(loader.load_cnt(), 1, "one default entry answers both");
}

#[test]
fn invalidate_drops_the_default_entry_that_answered_a_host() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, Some(CertScope::Default));
  loader.set_fallback(leaf.bundle);
  let store = store(&loader, &clock, CertStoreCfg::new());

  run(async {
    // A host-less load populates the default entry, which then answers any
    // host without another load.
    assert!(store.resolve_tcp(None).await.is_some());
    assert!(
      store
        .resolve_quic(Some("renew.example.com"))
        .await
        .is_some()
    );
    assert_eq!(loader.load_cnt(), 1, "the default entry answered both");

    // Invalidating the host also drops the shared default entry, so the next
    // QUIC resolution reloads instead of serving the stale bundle.
    store.invalidate("renew.example.com");
    assert!(
      store
        .resolve_quic(Some("renew.example.com"))
        .await
        .is_some()
    );
    assert_eq!(loader.load_cnt(), 2, "the invalidated host reloads");

    // TCP reuses the entry the reload produced.
    assert!(store.resolve_tcp(Some("renew.example.com")).await.is_some());
    assert_eq!(loader.load_cnt(), 2, "tcp reuses the reloaded entry");
  });
}

#[test]
fn negative_cache_capacity_extreme() {
  let host = Some("unknown.example.com");
  for cap in [usize::MAX, usize::MAX / 2 - 31, 0] {
    let loader = TestLoader::new();
    let cfg = CertStoreCfg::new().with_max_neg_cnt(cap);
    let store = store(&loader, &TestClock::new(BASE_SEC), cfg);
    run(async {
      assert!(store.resolve_tcp(host).await.is_none());
      assert!(store.resolve_quic(host).await.is_none());
    });
    assert_eq!(loader.load_cnt(), if cap == 0 { 2 } else { 1 });
    assert_eq!(store.neg_cnt(), usize::from(cap != 0));
  }
}

#[test]
fn the_negative_cache_is_bounded() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let cfg = CertStoreCfg::new().with_max_neg_cnt(2);
  let store = store(&loader, &clock, cfg);

  run(async {
    for idx in 0..5 {
      let host = format!("miss{idx}.example.com");
      assert!(store.resolve_tcp(Some(&host)).await.is_none());
    }
  });
  assert!(store.neg_cnt() <= 2);
}

#[test]
fn a_reinserted_negative_answer_survives_stale_queue_eviction() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let cfg = CertStoreCfg::new()
    .with_max_neg_cnt(2)
    .with_neg_ttl(Duration::from_secs(10));
  let store = store(&loader, &clock, cfg);

  run(async {
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_none());
    assert!(store.resolve_tcp(Some("b.example.com")).await.is_none());
    let before = loader.load_cnt();
    clock.advance(11);
    // A expires and is reinserted, leaving its stale queue item behind.
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_none());
    assert_eq!(loader.load_cnt(), before + 1);
    // C evicts the oldest live answer, which is B rather than the reinserted A.
    assert!(store.resolve_tcp(Some("c.example.com")).await.is_none());
    let after = loader.load_cnt();
    assert!(store.resolve_tcp(Some("a.example.com")).await.is_none());
    assert_eq!(loader.load_cnt(), after, "A stays cached");
    assert!(store.resolve_tcp(Some("b.example.com")).await.is_none());
    assert_eq!(loader.load_cnt(), after + 1, "B was evicted");
  });
}

#[test]
fn the_negative_cache_is_bounded_without_a_sweep() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let cfg = CertStoreCfg::new()
    .with_max_neg_cnt(2)
    .with_neg_ttl(Duration::from_secs(1));
  let store = store(&loader, &clock, cfg);

  run(async {
    for _ in 0..200 {
      assert!(store.resolve_tcp(Some("hot.example.com")).await.is_none());
      clock.advance(2);
    }
  });
  assert!(store.neg_cnt() <= 2);
}

#[test]
fn the_background_sweep_evicts_a_soon_expiring_entry() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2026, None);
  loader.add("tick.example.com", leaf.bundle);
  let cfg = CertStoreCfg::new().with_sweep_interval(Duration::from_millis(10));
  let store = store(&loader, &clock, cfg);

  run(async {
    assert!(store.resolve_tcp(Some("tick.example.com")).await.is_some());
    let sweep = store.spawn_sweep(ShutdownFlag::new());
    sleep(Duration::from_millis(80)).await;
    sweep.stop();
    assert_eq!(store.cert_cnt(), 0, "the background task swept the entry");
  });
}

#[test]
fn a_slot_release_wakes_every_waiter_behind_a_cache_hit() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, Some(CertScope::Wildcard));
  loader.add("a.example.test", leaf.bundle);
  // The wildcard load yields once so the two other requests queue for the slot.
  loader.yield_next();
  let cfg = CertStoreCfg::new().with_max_inflight_load(1);
  let store = store(&loader, &clock, cfg);

  run(async {
    let out = timeout(
      Duration::from_secs(5),
      join(
        join(
          store.resolve_tcp(Some("a.example.test")),
          store.resolve_tcp(Some("b.example.test")),
        ),
        store.resolve_tcp(Some("other.test")),
      ),
    )
    .await
    .expect("every waiter wakes after the slot release");
    let ((a, b), c) = out;
    assert!(a.is_some(), "the wildcard owner resolves");
    assert!(b.is_some(), "the sibling answers from the wildcard cache");
    assert!(
      c.is_none(),
      "the unknown host finishes its own load instead of parking"
    );
  });
  assert_eq!(
    loader.load_cnt(),
    2,
    "only the wildcard and the unknown host reach the loader"
  );
}

#[test]
fn a_cancelled_slot_waiter_does_not_strand_the_queue() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf = cert(LEAF_2027, Some(CertScope::Wildcard));
  loader.add("a.example.test", leaf.bundle);
  // The owner parks in the loader, keeping the only slot occupied.
  loader.hang_next();
  let cfg = CertStoreCfg::new().with_max_inflight_load(1);
  let store = store(&loader, &clock, cfg);

  run(async {
    let mut cx = Context::from_waker(Waker::noop());
    let mut a = Box::pin(store.resolve_tcp(Some("a.example.test")));
    assert!(
      a.as_mut().poll(&mut cx).is_pending(),
      "the hung owner holds the slot"
    );
    let mut b = Box::pin(store.resolve_tcp(Some("b.example.test")));
    assert!(
      b.as_mut().poll(&mut cx).is_pending(),
      "the sibling queues for the only slot"
    );
    let mut c = pin!(store.resolve_tcp(Some("other.test")));
    assert!(
      c.as_mut().poll(&mut cx).is_pending(),
      "the unknown host queues behind the sibling"
    );
    // Cancelling the owner broadcasts the freed slot to both waiters.
    drop(a);
    // Drop the sibling after it was woken: the wakeup must reach the host
    // queued behind it instead of being consumed by a task that never claims.
    drop(b);
    match c.as_mut().poll(&mut cx) {
      Poll::Ready(out) => assert!(out.is_none(), "the unknown host resolves absent"),
      Poll::Pending => panic!("the queued task lost the slot wakeup"),
    }
  });
  assert_eq!(
    loader.load_cnt(),
    2,
    "the unknown host still reaches the loader"
  );
}

#[test]
fn hundred_rotations_keep_old_and_new_sessions_isolated() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let leaf_a = cert(LEAF_2027, None);
  let leaf_b = cert(LEAF_2026, None);
  loader.add("rotate.example.com", leaf_a.bundle.clone());
  let store = store(&loader, &clock, CertStoreCfg::new());

  let mut versions = Vec::with_capacity(101);
  run(async {
    let initial = store
      .resolve_tcp(Some("rotate.example.com"))
      .await
      .expect("initial load");
    versions.push(initial);

    for round in 1..=100_usize {
      let next_bundle = if round % 2 == 1 {
        leaf_b.bundle.clone()
      } else {
        leaf_a.bundle.clone()
      };
      loader.add("rotate.example.com", next_bundle);
      store.invalidate("rotate.example.com");
      let rotated = store
        .resolve_tcp(Some("rotate.example.com"))
        .await
        .expect("rotated load");
      let cached = store
        .resolve_tcp(Some("rotate.example.com"))
        .await
        .expect("cached load");
      assert!(SharedCfg::ptr_eq(&rotated, &cached));
      assert!(!SharedCfg::ptr_eq(versions.last().expect("prev"), &rotated));
      versions.push(rotated);
    }
  });

  // Every retained old session handle remains distinct from its successor and
  // from the latest rotated version.
  assert_eq!(versions.len(), 101);
  assert_eq!(loader.load_cnt(), 101);
  for pair in versions.windows(2) {
    assert!(!SharedCfg::ptr_eq(&pair[0], &pair[1]));
  }
}

#[test]
fn an_unrepresentable_negative_ttl_is_not_cached() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let cfg = CertStoreCfg::new()
    .with_max_neg_cnt(2)
    .with_neg_ttl(Duration::MAX);
  let store = store(&loader, &clock, cfg);

  run(async {
    assert!(store.resolve_tcp(Some("h.example")).await.is_none());
    assert_eq!(store.neg_cnt(), 0, "the deadline is not representable");
    assert!(store.resolve_tcp(Some("h.example")).await.is_none());
    assert_eq!(loader.load_cnt(), 2);
  });
}

#[test]
fn high_churn_evictions_invalidations_and_sweeps_stay_bounded() {
  let clock = TestClock::new(BASE_SEC);
  let loader = TestLoader::new();
  let live = cert(LEAF_2027, None);
  let expired = cert(LEAF_2026, None);
  let cfg = CertStoreCfg::new()
    .with_max_cert_cnt(64)
    .with_evict_lead(Duration::from_secs(60));
  let store = store(&loader, &clock, cfg);

  run(async {
    for round in 1..=512_usize {
      let host = format!("h{round}.example");
      let bundle = if round % 32 == 0 {
        expired.bundle.clone()
      } else {
        live.bundle.clone()
      };
      loader.add(&host, bundle);
      assert!(store.resolve_tcp(Some(&host)).await.is_some());
      assert!(store.cert_cnt() <= 64);
      if round % 5 == 0 {
        let stale = format!("h{}.example", round - 1);
        store.invalidate(&stale);
      }
      if round % 64 == 0 {
        store.sweep().await;
      }
    }
    assert!(store.cert_cnt() <= 64);
    assert!(store.resolve_tcp(Some("h511.example")).await.is_some());
  });
}
