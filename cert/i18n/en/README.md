[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![Simplified Chinese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio's single-core dynamic certificate cache.

A TLS listener or QUIC endpoint fetches the server-side configuration from the cache by hostname. A cold hostname triggers the load only once, and the load is completed by the `CertLoader` in [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md); concurrent requests for the same hostname share that single load, and a wildcard certificate covers all of its single-level subdomains with one copy.

The cache holds no cross-core primitives: state lives in `Rc`, `RefCell`, and `Cell`. Only the shared configuration required by the rustls constructor uses `Arc`.

## Core Features

- On-demand SNI loading: certificates are loaded through the async `CertLoader` contract in `hio_cert_trait`. Each certificate is parsed once; the private key is matched to the leaf certificate by the graviola provider, and every entry retains both a TCP and a QUIC server configuration.
- Concurrent cache misses for the same hostname share one load. In-flight loads are subject to a concurrency cap, and each individual load has a timeout. Once a load completes or is cancelled, the cache first removes the in-flight record and releases the mutable borrow, then sequentially wakes up waiters for the same host and all requests queued for slot availability. The wake-up callback can safely access the cache.
- Independent negative cache: "no certificate" and "loaded but already expired" are cached for one minute; transient loader errors use a shorter backoff, and `remove` is never called.
- Default S3-FIFO eviction: new entries enter the small queue, reused entries are promoted to the main queue, and pure scans do not pollute the main queue; LRU is also selectable, and `max_cert_cnt` caps the number of host entries.
- Expiration follows two paths: when an entry past its `not_after` is hit, it is removed, reported back to the loader, and reloaded once; if the reload is still expired, it is reported again and written to the negative cache. One scanner task per core removes entries expiring within a day, reports already-expired certificates, and cleans up idle entries and the negative cache.
- A wildcard certificate covers all single-level subdomains; the top-level domain is resolved separately. A default-scope certificate answers any host, including clients that do not send SNI.
- `resolve_tcp` and `resolve_quic` share the same entry but return configuration for their respective ALPN lists. After publishing a renewed certificate, call `invalidate` on each core to clear the host's exact entry and negative cache, any matching wildcard entry, and the shared default entry. Loads started before the invalidation can still service the original request but cannot repopulate these entries. Waiters that wake up will re-query; exact results and negative cache for other hosts remain writable.
- Leaf certificate validity is parsed by a pure-Rust DER reader supporting RFC 5280 `UTCTime` and `GeneralizedTime`; the leaf certificate fingerprint uses graviola's SHA-256.
- Read the coarse-grained wall clock cached by the current `hio` executor directly via `ExecClock` (falling back to the system clock when no runtime is available), avoiding frequent system calls on handshake and scan paths.
- Public submodules `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) and `client` (`ClientVerifyMode`, `client_config_builder`, `webpki_root_store`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) are exposed for downstream reuse of certificate parsing, kTLS server configuration, and trust verification.

## Sharing host keys with the loader

A custom `CertLoader` can call `hio_cert::host::norm_host` directly to produce a query key consistent with the cache. When SNI is absent, it returns an empty string; ASCII uppercase letters are folded to lowercase, and if no conversion is needed the input is borrowed as-is.

Pass a normalized domain without a trailing dot to `hio_cert::host::wildcard_suffix` to obtain the suffix used for single-level wildcard matching. For example, `api.example.com` returns `Some("example.com")` while `example.com` returns `None`. These two functions deal with cache keys only; domain format and public-suffix checks are the caller's responsibility.

## Configuration

Initial policy for `CertStoreCfg::new`:

- Defaults to `EvictPolicy::S3Fifo`.
- Exact and wildcard entries have count limits; idle lifetime is disabled by default.
- In-flight loads are bounded in count, and each load has a timeout.
- Results with no certificate and transient failures share `max_neg_cnt` negative-cache slots, with transient failures having a shorter retention. `with_max_neg_cnt` accepts any `usize`; setting it to 0 disables the negative cache.
- How far ahead of expiration entries are swept, and the interval between background scans.
- The ALPN lists for TCP and QUIC default to empty and must be set explicitly.

## Usage

The following example corresponds to `examples/static_cert.rs`.

```rust
//! Serves the same fixture certificate to TCP and QUIC through the cache.
//!
//! The default scope responds to both named hosts and clients that do not send SNI,
//! the cache builds TCP and QUIC server configurations for their respective ALPN lists in a single load.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]

use std::error::Error;

use hio::rt::Runtime;
use hio_cert::{CertStore, CertStoreCfg, StaticCert, SystemClock};
use hio_cert_trait::{CertBundle, CertScope};

fn main() -> Result<(), Box<dyn Error>> {
  let bundle = CertBundle::der(
    vec![hio_fixture::LOCALHOST_CERT_DER.to_vec().into_boxed_slice()],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  )
  .with_scope(CertScope::Default);
  let store = CertStore::new(
    StaticCert::new(bundle),
    SystemClock,
    CertStoreCfg::new()
      .with_alpn_tcp(vec![b"h2".to_vec(), b"http/1.1".to_vec()])
      .with_alpn_quic(vec![b"h3".to_vec()]),
  );

  Runtime::new()?.block_on(async {
    let tcp = store
      .resolve_tcp(Some("localhost"))
      .await
      .expect("tcp configuration");
    let quic = store.resolve_quic(None).await.expect("quic configuration");
    println!(
      "tcp ALPN {:?}, quic ALPN {:?}",
      tcp.alpn_protocols, quic.alpn_protocols
    );
  });
  Ok(())
}
```
