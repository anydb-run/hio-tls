//! Host keys shared by certificate loaders and the certificate cache.

use std::borrow::Cow;

use hio_tls::is_valid_dns_host;

/// Normalizes a request host into its cache key form.
///
/// Missing SNI maps to the empty key. A single trailing dot is stripped and
/// ASCII uppercase letters are folded to lowercase. All other inputs are
/// borrowed without allocation. This maps cache keys only and does not validate
/// a DNS name.
#[must_use]
pub fn norm_host(host: Option<&str>) -> Cow<'_, str> {
  let Some(host) = host else {
    return Cow::Borrowed("");
  };
  let host = if let Some(trimmed) = host.strip_suffix('.') {
    trimmed
  } else {
    host
  };
  if !host.as_bytes().iter().any(u8::is_ascii_uppercase) {
    Cow::Borrowed(host)
  } else {
    Cow::Owned(host.to_ascii_lowercase())
  }
}

/// Returns the parent of a single-label child for wildcard certificate lookup.
///
/// Rejects empty labels (leading, consecutive, or trailing dots), invalid
/// hostname characters, overlong names, and all-numeric final labels so only a
/// strict single-label child yields a valid multi-label parent suffix.
#[must_use]
pub fn wildcard_suffix(host: &str) -> Option<&str> {
  if !is_valid_dns_host(host.as_bytes()) {
    return None;
  }
  let (_, suffix) = host.split_once('.')?;
  suffix.contains('.').then_some(suffix)
}
