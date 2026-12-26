//! ClientHello SNI extension extractor over raw TLS handshake ciphertext.
//!
//! Used by [`super::connector::TlsAcceptor::accept_with_sni`] while driving the
//! initial handshake reads so the negotiated SNI hostname is available without
//! duplicating handshake buffering or adding state to `TlsCore`.

use core::str::from_utf8;

/// Cap on a TLS ClientHello handshake message, framing excluded.
pub(super) const MAX_CLIENT_HELLO: usize = 16 * 1024;
/// Maximum byte length of a valid DNS `host_name` (RFC 1035 / 6066).
const MAX_DNS_HOST_LEN: usize = 253;
/// Maximum byte length of a single DNS label (RFC 1035).
const MAX_DNS_LABEL_LEN: usize = 63;
/// TLSPlaintext record content type for Handshake.
const CONTENT_HANDSHAKE: u8 = 0x16;
/// Handshake message type for ClientHello.
const HANDSHAKE_CLIENT_HELLO: u8 = 0x01;
/// TLS extension identifier for `server_name` (RFC 6066).
const EXT_SERVER_NAME: u16 = 0x0000;
/// `ServerNameList` `NameType` for DNS `host_name` (RFC 6066).
const NAME_TYPE_HOST: u8 = 0x00;

/// Incremental RFC 6066 / 8446 ClientHello SNI extractor.
pub(super) struct SniSniffer {
  /// Parser stage over TLS record framing and fragmented ClientHello bytes.
  stage: Stage,
  /// Fragmented ClientHello bytes when a record boundary or short read splits it.
  hs_buf: Vec<u8>,
}

/// Current byte-level framing state of [`SniSniffer`].
enum Stage {
  /// Reading the 5-byte TLSPlaintext record header.
  RecordHead {
    /// Header bytes accumulated so far.
    head: [u8; 5],
    /// Count of valid bytes inside `head`.
    filled: usize,
  },
  /// Consuming payload bytes of the current handshake record.
  RecordBody {
    /// Bytes remaining in the current TLSPlaintext record.
    remain: usize,
  },
  /// Inspection finished (either SNI extracted or ClientHello absent/complete).
  Done(Option<Box<str>>),
}

impl SniSniffer {
  /// Creates an idle sniffer ready for the first TLS ciphertext read.
  #[inline]
  pub(super) const fn new() -> Self {
    Self {
      stage: Stage::RecordHead {
        head: [0u8; 5],
        filled: 0,
      },
      hs_buf: Vec::new(),
    }
  }

  /// Whether SNI inspection has reached a terminal decision.
  #[inline]
  pub(super) const fn is_done(&self) -> bool {
    matches!(self.stage, Stage::Done(_))
  }

  /// Releases any scratch buffer and returns the captured SNI hostname, if any.
  #[inline]
  pub(super) fn into_sni(mut self) -> Option<Box<str>> {
    self.hs_buf = Vec::new();
    match self.stage {
      Stage::Done(sni) => sni,
      Stage::RecordHead { .. } | Stage::RecordBody { .. } => None,
    }
  }

  /// Advances the parser with newly received TLS ciphertext bytes.
  pub(super) fn feed(&mut self, mut input: &[u8]) {
    while !input.is_empty() {
      match &mut self.stage {
        Stage::Done(_) => return,
        Stage::RecordHead { head, filled } => {
          let take = input.len().min(head.len() - *filled);
          head[*filled..*filled + take].copy_from_slice(&input[..take]);
          *filled += take;
          input = &input[take..];
          if *filled == head.len() {
            let rec_len = u16::from_be_bytes([head[3], head[4]]) as usize;
            if head[0] != CONTENT_HANDSHAKE || rec_len == 0 {
              self.finish(None);
              return;
            }
            self.stage = Stage::RecordBody { remain: rec_len };
          }
        }
        Stage::RecordBody { remain } => {
          let take = input.len().min(*remain);
          let slice = &input[..take];
          input = &input[take..];
          *remain -= take;

          if !self.consume_record_slice(slice) {
            return;
          }

          if let Stage::RecordBody { remain: left } = &mut self.stage
            && *left == 0
          {
            self.stage = Stage::RecordHead {
              head: [0u8; 5],
              filled: 0,
            };
          }
        }
      }
    }
  }

  /// Consumes one slice from inside a handshake record; returns `false` when done.
  fn consume_record_slice(&mut self, slice: &[u8]) -> bool {
    if slice.is_empty() {
      return true;
    }

    if self.hs_buf.is_empty() && slice.len() >= 4 {
      let Some(end) = validated_hello_end(slice) else {
        self.finish(None);
        return false;
      };
      if let Some(full) = slice.get(4..end) {
        let sni = parse_client_hello_sni(full);
        self.finish(sni);
        return false;
      }
      self.hs_buf.extend_from_slice(slice);
      return true;
    }

    if self.hs_buf.len() < 4 {
      let head_need = 4 - self.hs_buf.len();
      let head_take = slice.len().min(head_need);
      self.hs_buf.extend_from_slice(&slice[..head_take]);
      if self.hs_buf.len() < 4 {
        return true;
      }
      let Some(end) = validated_hello_end(&self.hs_buf) else {
        self.finish(None);
        return false;
      };
      let rest = &slice[head_take..];
      let body_take = rest.len().min(end - self.hs_buf.len());
      self.hs_buf.extend_from_slice(&rest[..body_take]);
      if let Some(full) = self.hs_buf.get(4..end) {
        let sni = parse_client_hello_sni(full);
        self.finish(sni);
        return false;
      }
      return true;
    }

    let Some(end) = validated_hello_end(&self.hs_buf) else {
      self.finish(None);
      return false;
    };
    let take_hs = slice.len().min(end.saturating_sub(self.hs_buf.len()));
    self.hs_buf.extend_from_slice(&slice[..take_hs]);
    if let Some(full) = self.hs_buf.get(4..end) {
      let sni = parse_client_hello_sni(full);
      self.finish(sni);
      return false;
    }
    true
  }

  /// Drops any transient buffer and moves to [`Stage::Done`].
  fn finish(&mut self, sni: Option<Box<str>>) {
    self.hs_buf = Vec::new();
    self.stage = Stage::Done(sni);
  }
}

/// Validates a `ClientHello` handshake header and returns `4 + body_len` when within `MAX_CLIENT_HELLO`.
#[inline]
fn validated_hello_end(buf: &[u8]) -> Option<usize> {
  let &[HANDSHAKE_CLIENT_HELLO, b0, b1, b2, ..] = buf else {
    return None;
  };
  let body_len = ((b0 as usize) << 16) | ((b1 as usize) << 8) | (b2 as usize);
  let end = body_len.checked_add(4)?;
  (end <= MAX_CLIENT_HELLO).then_some(end)
}

/// Extracts the first UTF-8 DNS `host_name` from a TLS ClientHello body.
///
/// `hs_payload` is the handshake message body, after the one-byte message type
/// and the three-byte length. QUIC callers parse the same payload out of the
/// Initial `CRYPTO` stream, so the record layer framing stays out of the parser.
/// A missing, malformed or non-UTF-8 `server_name` extension reads `None`.
pub fn parse_client_hello_sni(mut body: &[u8]) -> Option<Box<str>> {
  // legacy_version (2) + random (32)
  body = body.get(34..)?;

  // legacy_session_id (u8 len + bytes)
  let (&sid_len, rest) = body.split_first()?;
  body = rest.get(usize::from(sid_len)..)?;

  // cipher_suites (u16 len + bytes)
  body = skip_u16_vec(body)?;

  // legacy_compression_methods (u8 len + bytes)
  let (&comp_len, rest) = body.split_first()?;
  body = rest.get(usize::from(comp_len)..)?;

  // extensions (u16 total len + extension entries)
  let ext_span = take_u16_slice(&mut body)?;
  if !body.is_empty() {
    return None;
  }
  let mut cursor = ext_span;
  let mut sni = None;
  while !cursor.is_empty() {
    let ext_type = read_u16(&mut cursor)?;
    let ext_data = take_u16_slice(&mut cursor)?;
    if ext_type == EXT_SERVER_NAME {
      if sni.is_some() {
        return None;
      }
      sni = Some(parse_server_name_ext(ext_data)?);
    }
  }
  sni
}

/// Whether `raw` is a valid ASCII DNS hostname without a trailing dot.
///
/// Enforces the 253-byte name limit, 63-byte label limit, non-empty labels
/// (rejecting leading, trailing or consecutive dots), ASCII LDH hostname
/// syntax without control characters, whitespace, or leading/trailing hyphens,
/// and rejects an all-numeric final label (covering IPv4 literals such as
/// `127.0.0.1`).
#[must_use]
pub fn is_valid_dns_host(raw: &[u8]) -> bool {
  if raw.is_empty() || raw.len() > MAX_DNS_HOST_LEN {
    return false;
  }
  let mut label_len = 0usize;
  let mut prev_hyphen = false;
  let mut label_all_digit = true;
  for &byte in raw {
    match byte {
      b'.' => {
        if label_len == 0 || label_len > MAX_DNS_LABEL_LEN || prev_hyphen {
          return false;
        }
        label_len = 0;
        prev_hyphen = false;
        label_all_digit = true;
      }
      b'0'..=b'9' => {
        label_len += 1;
        if label_len > MAX_DNS_LABEL_LEN {
          return false;
        }
        prev_hyphen = false;
      }
      b'a'..=b'z' | b'A'..=b'Z' => {
        label_len += 1;
        if label_len > MAX_DNS_LABEL_LEN {
          return false;
        }
        prev_hyphen = false;
        label_all_digit = false;
      }
      b'-' => {
        if label_len == 0 || label_len >= MAX_DNS_LABEL_LEN {
          return false;
        }
        label_len += 1;
        prev_hyphen = true;
        label_all_digit = false;
      }
      _ => return false,
    }
  }
  label_len > 0 && label_len <= MAX_DNS_LABEL_LEN && !prev_hyphen && !label_all_digit
}

/// Parses RFC 6066 `ServerNameList` extension payload for `host_name`.
fn parse_server_name_ext(mut data: &[u8]) -> Option<Box<str>> {
  let mut list = take_u16_slice(&mut data)?;
  if !data.is_empty() || list.is_empty() {
    return None;
  }
  let mut host: Option<&str> = None;
  while !list.is_empty() {
    let (&name_type, rest) = list.split_first()?;
    list = rest;
    let item = take_u16_slice(&mut list)?;
    if name_type == NAME_TYPE_HOST {
      if host.is_some() || !is_valid_dns_host(item) {
        return None;
      }
      host = Some(from_utf8(item).ok()?);
    }
  }
  host.map(Box::from)
}

/// Reads a big-endian `u16` and advances `cursor`.
#[inline]
fn read_u16(cursor: &mut &[u8]) -> Option<u16> {
  let (&[hi, lo], rest) = cursor.split_at_checked(2)? else {
    return None;
  };
  *cursor = rest;
  Some(u16::from_be_bytes([hi, lo]))
}

/// Skips a `u16`-length-prefixed byte slice and returns the remainder.
#[inline]
fn skip_u16_vec(slice: &[u8]) -> Option<&[u8]> {
  let (head, rest) = slice.split_at_checked(2)?;
  let len = u16::from_be_bytes([head[0], head[1]]) as usize;
  rest.get(len..)
}

/// Reads a `u16`-length-prefixed slice from `cursor` and advances past it.
#[inline]
fn take_u16_slice<'a>(cursor: &mut &'a [u8]) -> Option<&'a [u8]> {
  let len = read_u16(cursor)? as usize;
  let (item, rest) = cursor.split_at_checked(len)?;
  *cursor = rest;
  Some(item)
}
