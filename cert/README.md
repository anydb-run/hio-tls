[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

Single-core dynamic certificate cache for hio.

A TLS listener or QUIC endpoint asks the cache for the server configuration of one host name. A cold name triggers one load through a `CertLoader` from [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md), concurrent requests for the same name share that load, and a wildcard bundle answers every single-label child without a second copy.

The cache owns no cross-core primitive: state lives in `Rc`, `RefCell` and `Cell`. rustls keeps its shared configuration in the `Arc` its constructors require.

- [Features](#features)
- [Configuration](#configuration)
- [Usage](#usage)

## Features

- Lazy SNI loading through the async `CertLoader` contract of `hio_cert_trait`. A bundle is parsed once, its private key is matched against the leaf through the graviola provider, and the cache keeps one TCP and one QUIC server configuration per entry.
- Singleflight shares one miss between concurrent requests. A per-host `Notify` wakes every waiter, a bounded in-flight map caps concurrent loads, and releasing a slot wakes every request queued for one.
- A separate negative cache bounds failures. A missing certificate and a certificate that is already expired stay cached for one minute; a transient loader error uses a shorter backoff and never calls `remove`.
- S3-FIFO eviction is the default: new entries enter a small queue, a reused entry moves to the main queue, and a pure scan never pollutes it. An LRU policy is available, and `max_cert_cnt` bounds the host entries.
- Expiry has two paths. A cache hit past `not_after` removes the entry, reports it to the loader and reloads once; a still-expired reload is reported again and negatively cached. A single per-core sweep task drops entries that would expire within the one-day lead, reports certificates that already expired, and sweeps idle entries and negative answers.
- A wildcard bundle covers every single-label child, and the apex is answered separately. A default-scoped bundle answers every host, including a client without SNI.
- `resolve_tcp` and `resolve_quic` share one entry but return configurations with their own ALPN lists. `invalidate` drops a host and its negative answer before a renewal is published elsewhere. It also clears the shared default entry, so other hosts that relied on it reload on their next request.
- The leaf expiry is parsed from DER in pure Rust with a compact RFC 5280 `UTCTime` and `GeneralizedTime` reader, and the leaf fingerprint is a graviola SHA-256.

## Configuration

`CertStoreCfg::new` starts from:

- `EvictPolicy::S3Fifo`.
- A bound on exact and wildcard entries, with no idle lifetime until one is set.
- A bound on concurrent loads and a timeout for each loader call.
- A lifetime for a negative answer and a shorter one for a transient failure, each with its own bound.
- A window before expiry in which the sweep drops an entry, and the background sweep interval.
- Empty ALPN lists until the TCP and QUIC lists are set.

## Usage

The following example matches `examples/static_cert.rs`.

```rust
//! Serves one generated certificate through the cache for TCP and QUIC.
//!
//! The certificate is generated in-process, the default scope answers both a
//! named host and a client without SNI, and the cache builds the two server
//! configurations with their own ALPN lists from one load.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]

use std::error::Error;

use hio::rt::Runtime;
use hio_cert::{CertStore, CertStoreCfg, StaticCert, SystemClock};
use hio_cert_trait::{CertBundle, CertScope};
use rcgen::{CertificateParams, KeyPair};

fn main() -> Result<(), Box<dyn Error>> {
  let key = KeyPair::generate()?;
  let param = CertificateParams::new(vec!["localhost".to_owned()])?;
  let cert = param.self_signed(&key)?;
  let bundle = CertBundle::der(
    vec![cert.der().to_vec().into_boxed_slice()],
    key.serialize_der().into_boxed_slice(),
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
