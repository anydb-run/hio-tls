use core::slice::from_ref;

use super::{SniSniffer, parse_client_hello_sni};

/// Builds a minimal valid TLS ClientHello handshake message with optional SNI.
fn build_client_hello_msg(sni: Option<&str>) -> Vec<u8> {
  let mut body = Vec::new();
  body.extend_from_slice(&[0x03, 0x03]); // TLS 1.2 legacy_version
  body.extend_from_slice(&[0xAB; 32]); // random
  body.push(0); // session_id len
  body.extend_from_slice(&2u16.to_be_bytes());
  body.extend_from_slice(&[0x13, 0x01]); // TLS_AES_128_GCM_SHA256
  body.extend_from_slice(&[1, 0]); // compression methods: [0]

  let mut ext_buf = Vec::new();
  if let Some(host) = sni {
    let host_raw = host.as_bytes();
    let entry_len = 1 + 2 + host_raw.len();
    let ext_len = 2 + entry_len;
    ext_buf.extend_from_slice(&0u16.to_be_bytes()); // server_name
    ext_buf.extend_from_slice(&(ext_len as u16).to_be_bytes());
    ext_buf.extend_from_slice(&(entry_len as u16).to_be_bytes());
    ext_buf.push(0x00); // host_name
    ext_buf.extend_from_slice(&(host_raw.len() as u16).to_be_bytes());
    ext_buf.extend_from_slice(host_raw);
  }
  body.extend_from_slice(&(ext_buf.len() as u16).to_be_bytes());
  body.extend_from_slice(&ext_buf);

  let mut msg = Vec::with_capacity(4 + body.len());
  msg.push(0x01); // ClientHello
  let len = body.len();
  msg.push(((len >> 16) & 0xff) as u8);
  msg.push(((len >> 8) & 0xff) as u8);
  msg.push((len & 0xff) as u8);
  msg.extend_from_slice(&body);
  msg
}

fn wrap_record(payload: &[u8]) -> Vec<u8> {
  let mut out = Vec::with_capacity(5 + payload.len());
  out.push(0x16);
  out.extend_from_slice(&[0x03, 0x01]);
  out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
  out.extend_from_slice(payload);
  out
}

#[test]
fn single_record_client_hello_extracts_sni() {
  let msg = build_client_hello_msg(Some("tenant-a.example.com"));
  let record = wrap_record(&msg);
  let mut sniffer = SniSniffer::new();
  sniffer.feed(&record);
  assert!(sniffer.is_done());
  assert_eq!(sniffer.into_sni().as_deref(), Some("tenant-a.example.com"));
}

#[test]
fn absent_sni_extension_returns_none() {
  let msg = build_client_hello_msg(None);
  let record = wrap_record(&msg);
  let mut sniffer = SniSniffer::new();
  sniffer.feed(&record);
  assert!(sniffer.is_done());
  assert_eq!(sniffer.into_sni(), None);
}

#[test]
fn byte_by_byte_tcp_and_multi_tls_record_fragmentation() {
  let msg = build_client_hello_msg(Some("db.tenant-99.internal"));
  let mid = msg.len() / 2;
  let mut wire = wrap_record(&msg[..mid]);
  wire.extend_from_slice(&wrap_record(&msg[mid..]));

  let mut sniffer = SniSniffer::new();
  for byte in &wire {
    sniffer.feed(from_ref(byte));
  }
  assert!(sniffer.is_done());
  assert_eq!(sniffer.into_sni().as_deref(), Some("db.tenant-99.internal"));
}

#[test]
fn trailing_handshake_bytes_past_client_hello_do_not_overflow_cap() {
  let msg = build_client_hello_msg(Some("co-located.example.com"));
  let split = 20;
  let mut payload = msg.clone();
  payload.extend(vec![0xAA; 16 * 1024]);
  let record = wrap_record(&payload);

  let mut sniffer = SniSniffer::new();
  sniffer.feed(&record[..5 + split]);
  assert!(!sniffer.is_done());
  sniffer.feed(&record[5 + split..]);
  assert!(sniffer.is_done());
  assert_eq!(
    sniffer.into_sni().as_deref(),
    Some("co-located.example.com")
  );
}

#[test]
fn pure_slice_parser_reads_the_handshake_body() {
  let msg = build_client_hello_msg(Some("edge.example.com"));
  assert_eq!(
    parse_client_hello_sni(&msg[4..]).as_deref(),
    Some("edge.example.com")
  );
  assert_eq!(
    parse_client_hello_sni(&build_client_hello_msg(None)[4..]),
    None
  );
}

#[test]
fn pure_slice_parser_rejects_a_truncated_body() {
  let msg = build_client_hello_msg(Some("cut.example.com"));
  assert_eq!(parse_client_hello_sni(&msg[4..msg.len() - 1]), None);
  assert_eq!(parse_client_hello_sni(&[]), None);
}

#[test]
fn non_client_hello_or_truncated_input_never_panics() {
  let mut sniffer = SniSniffer::new();
  sniffer.feed(&[0x17, 0x03, 0x03, 0x00, 0x04, 1, 2, 3, 4]);
  assert!(sniffer.is_done());
  assert_eq!(sniffer.into_sni(), None);

  let mut server_hello = SniSniffer::new();
  server_hello.feed(&[0x16, 0x03, 0x03, 0x00, 0x06, 0x02, 0x00, 0x00, 0x10, 0, 0]);
  assert!(server_hello.is_done());
  assert_eq!(server_hello.into_sni(), None);

  let mut short = SniSniffer::new();
  short.feed(&[0x16, 0x03, 0x01, 0x00, 0x05, 0x01, 0x00, 0x00, 0x01, 0x00]);
  assert!(short.is_done());
  assert_eq!(short.into_sni(), None);
}
