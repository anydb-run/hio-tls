//! Host keys shared by certificate loaders and the certificate cache.

use std::borrow::Cow;

/// Maximum byte length of a DNS hostname (RFC 1035).
pub(crate) const MAX_HOST_LEN: usize = 253;
/// Maximum byte length of one DNS label (RFC 1035).
const MAX_LABEL_LEN: usize = 63;

/// Whether `host` is a syntactically valid ASCII DNS hostname without a
/// trailing dot.
#[must_use]
pub(crate) fn is_valid_host(host: &str) -> bool {
  let raw = host.as_bytes();
  if raw.is_empty() || raw.len() > MAX_HOST_LEN {
    return false;
  }
  let mut label_len = 0usize;
  let mut prev_hyphen = false;
  for &byte in raw {
    match byte {
      b'.' => {
        if label_len == 0 || label_len > MAX_LABEL_LEN || prev_hyphen {
          return false;
        }
        label_len = 0;
        prev_hyphen = false;
      }
      b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => {
        label_len += 1;
        if label_len > MAX_LABEL_LEN {
          return false;
        }
        prev_hyphen = false;
      }
      b'-' => {
        if label_len == 0 || label_len >= MAX_LABEL_LEN {
          return false;
        }
        label_len += 1;
        prev_hyphen = true;
      }
      _ => return false,
    }
  }
  label_len > 0 && label_len <= MAX_LABEL_LEN && !prev_hyphen
}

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
  let host = host.strip_suffix('.').unwrap_or(host);
  if !host.as_bytes().iter().any(u8::is_ascii_uppercase) {
    Cow::Borrowed(host)
  } else {
    Cow::Owned(host.to_ascii_lowercase())
  }
}

/// Returns the parent of a single-label child for wildcard certificate lookup.
///
/// Rejects empty labels (leading, consecutive, or trailing dots), invalid
/// hostname characters, and overlong names so only a strict single-label child
/// yields a valid multi-label parent suffix.
#[must_use]
pub fn wildcard_suffix(host: &str) -> Option<&str> {
  if !is_valid_host(host) {
    return None;
  }
  let (_, suffix) = host.split_once('.')?;
  suffix.contains('.').then_some(suffix)
}
