//! Loader-side key derivation uses the same rules as the cache.

use std::borrow::Cow;

use hio_cert::host::{norm_host, wildcard_suffix};

#[test]
fn exact_and_wildcard_key_share_ascii_case_folding() {
  let key = norm_host(Some("API.Eu.Example.COM"));
  assert_eq!(key, "api.eu.example.com");
  assert_eq!(wildcard_suffix(&key), Some("eu.example.com"));
  assert!(matches!(norm_host(Some(&key)), Cow::Borrowed(_)));
  assert_eq!(wildcard_suffix("example.com"), None);
  assert!(matches!(norm_host(None), Cow::Borrowed("")));
}
