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

  let fqdn = norm_host(Some("Api.Example.COM."));
  assert_eq!(fqdn, "api.example.com");
  let borrowed_fqdn = norm_host(Some("api.example.com."));
  assert_eq!(borrowed_fqdn, "api.example.com");
  assert!(matches!(borrowed_fqdn, Cow::Borrowed("api.example.com")));
}

#[test]
fn wildcard_suffix_rejects_malformed_and_overlong_hosts() {
  for invalid in [
    "",
    ".",
    ".example.com",
    "a..example.com",
    "a.example..com",
    "a.b.",
    "a.example.com.",
    "example.com",
    "-a.example.com",
    "a-.example.com",
    "*.example.com",
    "a\0b.example.com",
    "127.0.0.1",
    "0.0.0.0",
    "999.999.999.999",
    "12345",
    "a.b.123",
  ] {
    assert_eq!(wildcard_suffix(invalid), None, "{invalid:?}");
  }

  let overlong = format!("a.{}.com", "b".repeat(250));
  assert!(overlong.len() > 253);
  assert_eq!(wildcard_suffix(&overlong), None);

  let long_label = format!("{}.example.com", "a".repeat(64));
  assert_eq!(wildcard_suffix(&long_label), None);

  assert_eq!(wildcard_suffix("api.example.com"), Some("example.com"));
  assert_eq!(wildcard_suffix("123.example.com"), Some("example.com"));
}
