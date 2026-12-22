//! Pure-Rust ASN.1 DER reader for the leaf certificate expiry.
//!
//! Only the path from the outer `Certificate` sequence to
//! `tbsCertificate.validity.notAfter` is followed, so no general ASN.1 schema
//! or X.509 parser enters the dependency graph. RFC 5280 profile times are
//! `UTCTime` with a two-digit year and `GeneralizedTime` with a four-digit year,
//! both in Zulu with seconds and no fractional part.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// ASN.1 tag of a `SEQUENCE`.
const TAG_SEQUENCE: u8 = 0x30;
/// ASN.1 tag of the explicit `[0]` version wrapper.
const TAG_VERSION: u8 = 0xa0;
/// ASN.1 tag of a `UTCTime`.
const TAG_UTC_TIME: u8 = 0x17;
/// ASN.1 tag of a `GeneralizedTime`.
const TAG_GENERALIZED_TIME: u8 = 0x18;
/// Length of an RFC 5280 `UTCTime`: `YYMMDDHHMMSSZ`.
const UTC_LEN: usize = 13;
/// Length of an RFC 5280 `GeneralizedTime`: `YYYYMMDDHHMMSSZ`.
const GENERALIZED_LEN: usize = 15;
/// Seconds in one day.
const SEC_PER_DAY: i64 = 86_400;

/// Reads `notAfter` from one DER certificate.
///
/// Returns `None` when the certificate is truncated, uses an unsupported time
/// encoding, or carries an out-of-range calendar time.
pub(crate) fn parse_not_after(cert_der: &[u8]) -> Option<SystemTime> {
  let mut cert = Der::new(cert_der);
  let (tag, cert_body) = cert.tlv()?;
  if tag != TAG_SEQUENCE {
    return None;
  }
  let mut cert_body = Der::new(cert_body);
  let (tag, tbs) = cert_body.tlv()?;
  if tag != TAG_SEQUENCE {
    return None;
  }

  let mut tbs = Der::new(tbs);
  let (tag, _) = tbs.tlv()?;
  if tag == TAG_VERSION {
    // Consume the explicit version; the serialNumber follows.
    tbs.tlv()?;
  }
  tbs.tlv()?; // signature AlgorithmIdentifier
  tbs.tlv()?; // issuer Name
  let (tag, validity) = tbs.tlv()?;
  if tag != TAG_SEQUENCE {
    return None;
  }

  let mut validity = Der::new(validity);
  validity.tlv()?; // notBefore
  let (tag, time) = validity.tlv()?;
  parse_time(tag, time)
}

/// Sequential DER reader.
struct Der<'a> {
  /// Bytes not yet consumed.
  buf: &'a [u8],
}

impl<'a> Der<'a> {
  /// Starts reading at `buf`.
  #[inline]
  fn new(buf: &'a [u8]) -> Self {
    Self { buf }
  }

  /// Reads one tag-length-value triple.
  fn tlv(&mut self) -> Option<(u8, &'a [u8])> {
    let (&tag, rest) = self.buf.split_first()?;
    let (len, rest) = length(rest)?;
    let (value, rest) = rest.split_at_checked(len)?;
    self.buf = rest;
    Some((tag, value))
  }
}

/// Reads a DER length and returns it with the remaining input.
fn length(buf: &[u8]) -> Option<(usize, &[u8])> {
  let (&first, rest) = buf.split_first()?;
  if first & 0x80 == 0 {
    return Some((usize::from(first), rest));
  }
  let cnt = usize::from(first & 0x7f);
  // Indefinite lengths and lengths beyond four bytes never appear in DER.
  if cnt == 0 || cnt > 4 {
    return None;
  }
  let (head, rest) = rest.split_at_checked(cnt)?;
  let len = head
    .iter()
    .fold(0usize, |acc, &byte| (acc << 8) | usize::from(byte));
  Some((len, rest))
}

/// Decodes one RFC 5280 `Time` into a system instant.
fn parse_time(tag: u8, time: &[u8]) -> Option<SystemTime> {
  match tag {
    TAG_UTC_TIME => {
      if time.len() != UTC_LEN || *time.last()? != b'Z' {
        return None;
      }
      let year = dec2(&time[0..2])?;
      let year = if year >= 50 { 1900 + year } else { 2000 + year };
      civil(year, time.get(2..UTC_LEN - 1)?)
    }
    TAG_GENERALIZED_TIME => {
      if time.len() != GENERALIZED_LEN || *time.last()? != b'Z' {
        return None;
      }
      let year = dec4(&time[0..4])?;
      civil(year, time.get(4..GENERALIZED_LEN - 1)?)
    }
    _ => None,
  }
}

/// Decodes `MMDDHHMMSS` after a year whose width is already known.
fn civil(year: i32, rest: &[u8]) -> Option<SystemTime> {
  if rest.len() != 10 {
    return None;
  }
  let month = dec2(&rest[0..2])?;
  let day = dec2(&rest[2..4])?;
  let hour = dec2(&rest[4..6])?;
  let minute = dec2(&rest[6..8])?;
  let second = dec2(&rest[8..10])?;
  if !(1..=12).contains(&month)
    || day == 0
    || day > month_day_cnt(year, month)
    || hour > 23
    || minute > 59
    || second > 59
  {
    return None;
  }
  let stamp = civil_day_cnt(year, month, day) * SEC_PER_DAY
    + i64::from(hour) * 3600
    + i64::from(minute) * 60
    + i64::from(second);
  let span = Duration::from_secs(stamp.unsigned_abs());
  if stamp >= 0 {
    UNIX_EPOCH.checked_add(span)
  } else {
    UNIX_EPOCH.checked_sub(span)
  }
}

/// Days in `month` of `year`.
fn month_day_cnt(year: i32, month: i32) -> i32 {
  match month {
    1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
    4 | 6 | 9 | 11 => 30,
    2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
    2 => 28,
    _ => 0,
  }
}

/// Days from the Unix epoch to `year-month-day`, by Howard Hinnant's civil
/// calendar algorithm.
fn civil_day_cnt(year: i32, month: i32, day: i32) -> i64 {
  let year = i64::from(year);
  let month = i64::from(month);
  let day = i64::from(day);
  let year = if month <= 2 { year - 1 } else { year };
  let era = if year >= 0 { year } else { year - 399 } / 400;
  let year_of_era = year - era * 400;
  let month_prime = (month + 9) % 12;
  let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
  let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
  era * 146_097 + day_of_era - 719_468
}

/// Decodes exactly two ASCII digits.
fn dec2(bytes: &[u8]) -> Option<i32> {
  let [hi, lo] = *bytes else {
    return None;
  };
  Some(i32::from(digit(hi)?) * 10 + i32::from(digit(lo)?))
}

/// Decodes exactly four ASCII digits.
fn dec4(bytes: &[u8]) -> Option<i32> {
  let [a, b, c, d] = *bytes else {
    return None;
  };
  Some(
    i32::from(digit(a)?) * 1000
      + i32::from(digit(b)?) * 100
      + i32::from(digit(c)?) * 10
      + i32::from(digit(d)?),
  )
}

/// Value of one ASCII digit.
#[inline]
fn digit(byte: u8) -> Option<u8> {
  byte.is_ascii_digit().then(|| byte - b'0')
}

#[cfg(test)]
#[path = "../tests/unit/der.rs"]
mod test;
