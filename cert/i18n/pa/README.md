[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![ਸਧਾਰਣ ਚੀਨੀ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio ਦਾ ਸਿੰਗਲ-ਕੋਰ ਡਾਇਨਾਮਿਕ ਸਰਟੀਫਿਕੇਟ ਕੈਸ਼।

TLS ਲਿਸ਼ਟਨਰ ਜਾਂ QUIC ਐਂਡਪੁਆਇੰਟ ਹੋਸਟਨੇਮ ਦੇ ਹਿਸਾਬ ਨਾਲ ਕੈਸ਼ ਤੋਂ ਸਰਵਰ ਸੰfigਰੇਸ਼ਨ ਮੰਗਦੇ ਹਨ। ਕੋਲਡ ਹੋਸਟਨੇਮ ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਲੋਡ ਟਰਿਗਰ ਕਰਦਾ ਹੈ, ਲੋਡਿੰਗ [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) ਦੇ `CertLoader` ਰਾਹੀਂ ਹੁੰਦੀ ਹੈ; ਉਸੇ ਹੋਸਟਨੇਮ ਲਈ ਸਮਾਂਤਰਲ ਬੇਨਤੀਆਂ ਇਸੇ ਲੋਡ ਨੂੰ ਸਾਂਝਾ ਕਰਦੀਆਂ ਹਨ, ਅਤੇ ਵਾਈਲਡਕਾਰਡ ਸਰਟੀਫਿਕੇਟ ਇੱਕ ਕਾਪੀ ਨਾਲ ਆਪਣੇ ਸਾਰੇ ਐਕਸ਼-ਲੇਵਲ ਸਬ-ਡੋਮੇਨਾਂ ਨੂੰ ਕਵਰ ਕਰਦਾ ਹੈ।

ਕੈਸ਼ ਕ੍ਰਾਸ-ਕੋਰ ਪ੍ਰਾਈਮਿਵ ਹੋਲਡ ਨਹੀਂ ਕਰਦਾ: ਸਟੇਟ `Rc`, `RefCell` ਅਤੇ `Cell` ਵਿੱਚ ਰੱਖੀ ਜਾਂਦੀ ਹੈ। ਸਿਰਫ਼ rustls ਕੰਸਟਰਕਟਰ ਦੁਆਰਾ ਮੰਗੀ ਗਈ ਸਾਂਝੀ ਸੰfigਰੇਸ਼ਨ ਲਈ `Arc` ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਆਵਸ਼ਿਆਤ ਅਨੁਸਾਰ SNI ਲੋਡਿੰਗ: `hio_cert_trait` ਦੇ async `CertLoader` ਕੰਟਰੈਕਟ ਰਾਹੀਂ ਲੋਡ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਸਰਟੀਫਿਕੇਟ ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਪ੍ਰਸਤੁਤ ਹੁੰਦਾ ਹੈ, ਪ੍ਰਾਈਵੇਟ ਕੀ graviola ਪ੍ਰੋਵਾਈਡਰ ਰਾਹੀਂ ਲੀਫ ਸਰਟੀਫਿਕੇਟ ਨਾਲ ਮਿਲਾਈ ਜਾਂਦੀ ਹੈ, ਹਰ ਐਂਟਰੀ TCP ਅਤੇ QUIC ਦੋਵੇਂ ਸਰਵਰ ਸੰfigਰੇਸ਼ਨ ਰੱਖਦੀ ਹੈ।
- ਸਮਕਾਲੀ ਬ੍ਰੇਕਥ੍ਰੂ ਸੁਰੱਖਿਆ: ਇੱਕੋ ਹੋਸਟਨਾਮ ਦੇ ਸਮਕਾਲੀ ਮਿਸਾਂ ਲਈ ਸਿਰਫ਼ ਇੱਕ ਲੋਡ ਹੀ ਨਿਭਾਇਆ ਜਾਂਦਾ ਹੈ। ਹਰੇਕ ਹੋਸਟ ਲਈ ਇੱਕ `Notify` ਸਾਰੇ ਉਡੀਕ ਵਾਲਿਆਂ ਨੂੰ ਜਗਾਉਂਦਾ ਹੈ; ਰਸਤੇ ਵਿੱਚ ਲੋਡ ਟੇਬਲ ਦੀ ਇੱਕ ਉੱਪਰੀ ਸੀਮਾ ਹੈ, ਸਲਾਟ ਖਾਲੀ ਕਰਨ ’ਤੇ ਕਤਾਰ ਵਿੱਚ ਸਾਰੇ ਅਨੁਰੋਧ ਜਗਾਏ ਜਾਂਦੇ ਹਨ, ਅਤੇ ਹਰੇਕ ਲੋਡ ਦਾ ਇੱਕ ਟਾਈਮਆਉਟ ਹੈ।
- ਅਲੱਗ ਨੈਗੇਟਿਵ ਕੈਸ਼: "ਕੋਈ ਸਰਟੀਫਿਕੇਟ ਨਹੀਂ" ਅਤੇ "ਲੋਡ ਕਰਦੇ ਹੀ ਕੁਰੇਸ਼" ਐਂਟਰੀਆਂ ਇੱਕ ਮਿੰਟ ਤੱਕ ਕੈਸ਼ ਹੁੰਦੀਆਂ ਹਨ; ਲੋਡਰ ਦੀਆਂ ਟਰਾਂਸੀਐਂਟ ਗਲਤੀਆਂ ਲਈ ਹੋਰ ਛੋਟੀ ਬੈਕਔਫ਼ ਵਰਤੀ ਜਾਂਦੀ ਹੈ, ਅਤੇ `remove` ਕਦੇ ਵੀ ਨਹੀਂ ਕਿਹਾ ਜਾਂਦਾ।
- ਡਿਫੌਲਟ S3-FIFO ਏਵਿਕਸ਼ਨ: ਨਵੀਆਂ ਐਂਟਰੀਆਂ ਛੋਟੀ ਕਤਾਰ ਵਿੱਚ ਪ੍ਰਵੇਸ਼ ਕਰਦੀਆਂ ਹਨ, ਦੁਬਾਰਾ ਵਰਤੇ ਗਏ ਐਂਟਰੀ ਮੁੱਖ ਕਤਾਰ ਵਿੱਚ ਸ਼ਾਮਲ ਹੁੰਦੀਆਂ ਹਨ, ਸਿਰਫ਼ ਸਕੈਨ ਮੁੱਖ ਕਤਾਰ ਨੂੰ ਪ੍ਰਦੂਸ਼ਿਤ ਨਹੀਂ ਕਰਦਾ; LRU ਵੀ ਚੁਣਿਆ ਜਾ ਸਕਦਾ ਹੈ, `max_cert_cnt` ਹੋਸਟ ਐਂਟਰੀਆਂ ਦੀ ਗਿਣਤੀ ਨੂੰ ਸੀਮਿਤ ਕਰਦਾ ਹੈ।
- ਕੁਰੇਸ਼ਨ ਦੀਆਂ ਦੋ ਰਾਹੇਂ ਹਨ: ਜਦੋਂ ਕਿਸੇ ਐਂਟਰੀ ਦਾ `not_after` ਪਾਸ ਹੋ ਚੁੱਕਿਆ ਹੋਵੇ ਤਾਂ ਉਸਨੂੰ ਹਟਾਇਆ ਜਾਂਦਾ ਹੈ, ਲੋਡਰ ਨੂੰ ਸੂਚਿਤ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਅਤੇ ਇੱਕ ਵਾਰ ਦੁਬਾਰਾ ਲੋਡ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਜੇ ਦੁਬਾਰਾ ਲੋਡ ਹੋਇਆ ਸਰਟੀਫਿਕੇਟ ਵੀ ਕੁਰੇਸ਼ ਚੁੱਕਿਆ ਹੋਵੇ ਤਾਂ ਮੁੜ ਸੂਚਿਤ ਕਰਕੇ ਨੈਗੇਟਿਵ ਕੈਸ਼ ਵਿੱਚ ਲਿਖਿਆ ਜਾਂਦਾ ਹੈ। ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਸਕੈਨਿੰਗ ਕੋਰੂਟਾਈਨ ਇੱਕ ਦਿਨ ਅੰਦਰ ਕੁਰੇਸ਼ ਹੋਣ ਵਾਲੀਆਂ ਐਂਟਰੀਆਂ ਨੂੰ ਹਟਾਉਣ, ਪਹਿਲਾਂ ਹੀ ਕੁਰੇਸ਼ ਚੁੱਕੇ ਸਰਟੀਫਿਕੇਟਾਂ ਬਾਰੇ ਸੂਚਿਤ ਕਰਨ, ਅਤੇ ਆਈਡਲ ਐਂਟਰੀਆਂ ਅਤੇ ਨੈਗੇਟਿਵ ਕੈਸ਼ ਨੂੰ ਸਾਫ਼ ਕਰਨ ਦੇ ਕੰਮ ਕਰਦੀ ਹੈ।
- ਵਾਈਲਡਕਾਰਡ ਸਰਟੀਫਿਕੇਟ ਸਾਰੇ ਐਕਸ਼-ਲੇਵਲ ਸਬ-ਡੋਮੇਨਾਂ ਨੂੰ ਕਵਰ ਕਰਦਾ ਹੈ, ਟਾਪ-ਲੇਵਲ ਡੋਮੇਨ ਅਲੱਗ ਪ੍ਰਸਤੁਤ ਹੁੰਦਾ ਹੈ; ਡਿਫੌਲਟ ਸਕੋਪ ਸਰਟੀਫਿਕੇਟ ਕਿਸੇ ਵੀ ਹੋਸਟ ਦਾ ਜਵਾਬ ਦਿੰਦਾ ਹੈ, ਸਮੇਤ ਉਹ ਕਲਾਇੰਟ ਜੋ SNI ਭੇਜਦੇ ਨਹੀਂ ਹਨ।
- `resolve_tcp` ਅਤੇ `resolve_quic` ਇੱਕੋ ਐਂਟਰੀ ਸਾਂਝੀ ਕਰਦੇ ਹਨ, ਪਰ ਹਰੇਕ ਆਪਣੀ ALPN ਸੂਚੀ ਵਾਲੀ ਕਾਨਫ਼ਿਗਰੇਸ਼ਨ ਵਾਪਸ ਕਰਦਾ ਹੈ; ਹੋਰ ਕੋਰਾਂ ਵੱਲੋਂ ਨਵੀਨੀਕਰਤ ਸਰਟੀਫਿਕੇਟ ਜਾਰੀ ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ `invalidate` ਰਾਹੀਂ ਉਸ ਹੋਸਟ, ਉਸਦੇ ਨਕਾਰਾਤਮਕ ਜਵਾਬ ਅਤੇ ਸਾਂਝੀ ਡਿਫਾਲਟ ਐਂਟਰੀ ਨੂੰ ਫਿਆਲ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ। ਡਿਫਾਲਟ ਐਂਟਰੀ ਸਾਰੇ ਹੋਸਟਾਂ ਲਈ ਸੇਵਾ ਪ੍ਰਦਾਨ ਕਰਦੀ ਹੈ, ਇਸ ਲਈ ਇਸ ’ਤੇ ਨਿਰਭਰ ਹੋਰ ਹੋਸਟ ਵੀ ਅਗਲੀ ਵਾਰ ਰੈਜ਼ੋਲਿਊਸ਼ਨ ਕਰਦੇ ਸਮੇਂ ਮੁੜ ਲੋਡ ਹੋਣਗੇ।
- ਲੀਫ ਸਰਟੀਫਿਕੇਟ ਦੀ ਮੌਸੂਮੀਅਤ ਖੁਰਸ਼ Rust DER ਰੀਡਰ ਰਾਹੀਂ ਪ੍ਰਸਤੁਤ ਹੁੰਦੀ ਹੈ, RFC 5280 ਦੇ `UTCTime` ਅਤੇ `GeneralizedTime` ਦਾ ਸਮਰਥਨ ਹੈ; ਲੀਫ ਸਰਟੀਫਿਕੇਟ ਫਿੰਗਰਪ੍ਰਿੰਟ ਲਈ graviola ਦਾ SHA-256 ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ।
- `ExecClock` ਰਾਹੀਂ ਮੌਜੂਦਾ `hio` ਇਜ਼ੈਕਿਊਟਰ ਦੇ ਕੈਸ਼ ਕੀਤੇ ਕੋਰਸ-ਗ੍ਰੈਨੂਲੈਰਿਟੀ ਵਾਲੇ ਵਾਲ-ਕਲੌਕ ਨੂੰ ਸਿੱਧਾ ਪੜ੍ਹਿਆ ਜਾਂਦਾ ਹੈ (ਰਨਟਾਈਮ ਨਾ ਮਿਲੇ ਤਾਂ ਸਿਸਟਮ ਕਲੌਕ ਉੱਤੇ ਵਾਪਸ ਜਾਇਆ ਜਾਂਦਾ ਹੈ), ਤਾਂ ਜੋ ਹੈਂਡਸ਼ੇਕ ਅਤੇ ਸਕੈਨ ਪਥਾਂ ਉੱਤੇ ਵਾਰ-ਵਾਰ ਸਿਸਟਮ ਕਾਲਾਂ ਨਾਲੋਂ ਬਚਾਅ ਹੋ ਸਕੇ।
- ਸਬ-ਮੋਡਿਊਲ `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) ਅਤੇ `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) ਜਨਤਕ ਕੀਤੇ ਗਏ ਹਨ, ਤਾਂ ਜੋ ਡਾਊਨਸਟ੍ਰੀਮ ਮੋਡਿਊਲ ਸਰਟੀਫਿਕੇਟ ਪਾਰਸਿੰਗ, kTLS ਸਰਵਰ ਕਾਨਫਿਗ ਅਤੇ `SSL_CERT_FILE`/`SSL_CERT_DIR` ਕਲਾਇੰਟ ਟ੍ਰੱਸਟ ਵੈਰੀਫਿਕੇਸ਼ਨ ਨੂੰ ਮੁੜ ਵਰਤ ਸਕਣ।

## ਸੰfigਰੇਸ਼ਨ

`CertStoreCfg::new` ਦੀ ਸ਼ੁਰੂਆਤੀ ਨੀਤੀ:

- ਡਿਫੌਲਟ ਨਾਲ `EvictPolicy::S3Fifo` ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ।
- ਇੰਕਸ ਕਤਾਰ ਅਤੇ ਵਾਈਲਡਕਾਰਡ ਡੋਮੇਨ ਐਂਟਰੀਆਂ ਲਈ ਗਿਣਤੀ ਦੀ ਹੱਦ ਹੁੰਦੀ ਹੈ, ਡਿਫੌਲਟ ਨਾਲ ਆਈਡਲ ਲਾਈਫਟਾਈਮ ਸਰਿਹਾ ਨਹੀਂ ਹੁੰਦਾ।
- In-flight ਲੋਡਿੰਗ ਲਈ ਗਿਣਤੀ ਦੀ ਹੱਦ ਹੁੰਦੀ ਹੈ, ਇੱਕ ਸਿੰਗਲ ਲੋਡ ਲਈ ਟਾਈਮਆਉਟ ਹੁੰਦਾ ਹੈ।
- ਨੈਗੇਟਿਵ ਜਵਾਬਾਂ ਲਈ ਲਾਈਫਟਾਈਮ ਹੁੰਦਾ ਹੈ, ਟਰਾਂਸੀਐਂਟ ਫੇਲ੍ਹ ਲਈ ਹੋਰ ਛੋਟਾ ਲਾਈਫਟਾਈਮ ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ, ਦੋਵਾਂ ਲਈ ਆਪਣੀ-ਆਪਣੀ ਗਿਣਤੀ ਦੀ ਹੱਦ ਹੁੰਦੀ ਹੈ।
- ਸਕੈਨ ਕੁਰੇਸ਼ ਤੋਂ ਕਿੰਨੇ ਸਮੇਂ ਪਹਿਲਾਂ ਐਂਟਰੀਆਂ ਨੂੰ ਹਟਾਉਂਦਾ ਹੈ, ਅਤੇ ਬੈਕਗ੍ਰਾਊਂਡ ਸਕੈਨ ਦਾ ਅੰਤਰਾਲ।
- TCP ਅਤੇ QUIC ਦੀਆਂ ALPN ਸੂਚੀਆਂ ਡਿਫੌਲਟ ਨਾਲ ਖਾਲੀ ਹੁੰਦੀਆਂ ਹਨ, ਉਨ੍ਹਾਂ ਨੂੰ ਸਪਸ਼ਟ ਤੌਰ 'ਤੇ ਸੈੱਟ ਕਰਨਾ ਪੈਂਦਾ ਹੈ।

## ਵਰਤੋਂ

ਹੇਠਾਂ ਦਿੱਤਾ ਉਦਾਹਰਨ `examples/static_cert.rs` ਨਾਲ ਸੰਬੰਧਿਤ ਹੈ।

```rust
//! ਕੈਸ਼ ਰਾਹੀਂ TCP ਅਤੇ QUIC ਲਈ ਉਸੇ fixture ਸਰਟੀਫਿਕੇਟ ਦਾ ਪ੍ਰਦਾਨ।
//!
//! ਡਿਫੌਲਟ ਸਕੋਪ ਨਾਮਿਕ ਹੋਸਟਾਂ ਅਤੇ ਉਹਨਾਂ ਕਲਾਇੰਟਾਂ ਦਾ ਵੀ ਜਵਾਬ ਦਿੰਦਾ ਹੈ ਜੋ SNI ਭੇਜਦੇ ਨਹੀਂ ਹਨ,
//! ਕੈਸ਼ ਇੱਕ ਲੋਡ ਨਾਲ TCP ਅਤੇ QUIC ਸਰਵਰ ਸੰfigਰੇਸ਼ਨ ਬਣਾਉਂਦਾ ਹੈ ਜਿਨ੍ਹਾਂ ਵਿੱਚ ਆਪਣੀਆਂ ਆਪਣੀਆਂ ALPN ਸੂਚੀਆਂ ਹੁੰਦੀਆਂ ਹਨ।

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
