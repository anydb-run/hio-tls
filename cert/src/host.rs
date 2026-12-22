//! Host keys shared by certificate loaders and the certificate cache.

use std::borrow::Cow;

/// Normalizes a request host into its cache key form.
///
/// Missing SNI maps to the empty key. ASCII uppercase letters are folded
/// to lowercase. All other inputs are borrowed without allocation.
/// This maps cache keys only and does not validate a DNS name.
#[must_use]
pub fn norm_host(host: Option<&str>) -> Cow<'_, str> {
  match host {
    None => Cow::Borrowed(""),
    Some(host) if !host.as_bytes().iter().any(u8::is_ascii_uppercase) => Cow::Borrowed(host),
    Some(host) => Cow::Owned(host.to_ascii_lowercase()),
  }
}

/// Returns the parent of a single-label child for wildcard certificate lookup.
///
/// Pass a normalized DNS name without a trailing dot. For example,
/// `api.example.com` yields `example.com`, while `example.com` has no
/// eligible suffix. This does not check DNS syntax or the public suffix list.
#[must_use]
pub fn wildcard_suffix(host: &str) -> Option<&str> {
  let (_, suffix) = host.split_once('.')?;
  suffix.contains('.').then_some(suffix)
}
