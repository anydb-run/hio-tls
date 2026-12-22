use std::time::{Duration, UNIX_EPOCH};

use hio_fixture::{
  EXPIRING_2027_CERT_DER, EXPIRING_2027_SECS, EXPIRING_2050_CERT_DER, EXPIRING_2050_SECS,
};

use super::parse_not_after;

#[test]
fn reads_a_utc_time_expiry() {
  let expected = UNIX_EPOCH + Duration::from_secs(EXPIRING_2027_SECS);
  assert_eq!(parse_not_after(EXPIRING_2027_CERT_DER), Some(expected));
}

#[test]
fn reads_a_generalized_time_expiry() {
  let expected = UNIX_EPOCH + Duration::from_secs(EXPIRING_2050_SECS);
  assert_eq!(parse_not_after(EXPIRING_2050_CERT_DER), Some(expected));
}

#[test]
fn rejects_truncated_input() {
  assert_eq!(parse_not_after(&[]), None);
  assert_eq!(parse_not_after(&[0x30, 0x03, 0x30, 0x01, 0x00]), None);
}
