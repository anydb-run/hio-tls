//! SNI extraction and fragmented ClientHello integration tests.

use core::{
  future::{Future, poll_fn},
  pin::pin,
  task::{Context, Poll, Waker},
};
use std::{cell::RefCell, collections::VecDeque, rc::Rc, sync::Arc};

use hio_buf::BufPool;
use hio_tls::{TlsAcceptor, TlsConnector, is_valid_dns_host, parse_client_hello_sni};
#[cfg(all(target_os = "linux", feature = "ktls"))]
use hio_trait::AsKtlsFd;
use hio_trait::{
  AsyncReadRent, AsyncReadRentVec, AsyncReadable, AsyncWriteRent, AsyncWriteRentVec, BufResult,
  ErrorKind, IoBuf, IoBufMut, IoError, IoResult, IoVecBuf, IoVecBufMut,
};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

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

#[derive(Default)]
struct PipeBuf {
  bytes: VecDeque<u8>,
  closed: bool,
}

#[derive(Clone)]
struct PipeEnd {
  rx: Rc<RefCell<PipeBuf>>,
  tx: Rc<RefCell<PipeBuf>>,
  max_read: usize,
}

fn pipe_pair(server_max_read: usize) -> (PipeEnd, PipeEnd) {
  let a_to_b = Rc::new(RefCell::new(PipeBuf::default()));
  let b_to_a = Rc::new(RefCell::new(PipeBuf::default()));
  (
    PipeEnd {
      rx: Rc::clone(&b_to_a),
      tx: Rc::clone(&a_to_b),
      max_read: usize::MAX,
    },
    PipeEnd {
      rx: a_to_b,
      tx: b_to_a,
      max_read: server_max_read,
    },
  )
}

impl AsyncReadRent for PipeEnd {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let res = poll_fn(|_cx| {
      let mut rx = self.rx.borrow_mut();
      if !rx.bytes.is_empty() {
        let cap = buf.buf_cap().min(self.max_read).min(rx.bytes.len());
        let dst = buf.buf_mut_ptr();
        for idx in 0..cap {
          let byte = rx.bytes.pop_front().unwrap_or(0);
          // SAFETY: `idx < cap <= buf.buf_cap()` stays inside the caller allocation.
          unsafe { dst.add(idx).write(byte) };
        }
        // SAFETY: `cap` bytes were initialized at `dst`.
        unsafe { buf.set_len(cap) };
        return Poll::Ready(Ok(cap));
      }
      if rx.closed {
        return Poll::Ready(Ok(0));
      }
      Poll::Pending
    })
    .await;
    (res, buf)
  }
}

impl AsyncReadRentVec for PipeEnd {
  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (Err(IoError::new(ErrorKind::Unsupported)), buf)
  }
}

impl AsyncWriteRent for PipeEnd {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let slice = buf.as_init();
    self.tx.borrow_mut().bytes.extend(slice);
    (Ok(slice.len()), buf)
  }

  async fn flush(&mut self) -> IoResult<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    self.tx.borrow_mut().closed = true;
    Ok(())
  }
}

impl AsyncWriteRentVec for PipeEnd {
  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    (Err(IoError::new(ErrorKind::Unsupported)), buf)
  }
}

impl AsyncReadable for PipeEnd {
  fn has_buffered_read(&self) -> bool {
    let rx = self.rx.borrow();
    !rx.bytes.is_empty() || rx.closed
  }

  async fn readable(&self) -> IoResult<()> {
    Ok(())
  }
}

#[cfg(all(target_os = "linux", feature = "ktls"))]
impl AsKtlsFd for PipeEnd {}

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut roots = RootCertStore::empty();
  roots.add(cert.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(roots)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn drive_pair<A: Future, B: Future>(first: A, second: B) -> (A::Output, B::Output) {
  let mut cx = Context::from_waker(Waker::noop());
  let mut first = pin!(first);
  let mut second = pin!(second);
  let mut out_a = None;
  let mut out_b = None;
  for _ in 0..8_192 {
    if out_a.is_none()
      && let Poll::Ready(val) = first.as_mut().poll(&mut cx)
    {
      out_a = Some(val);
    }
    if out_b.is_none()
      && let Poll::Ready(val) = second.as_mut().poll(&mut cx)
    {
      out_b = Some(val);
    }
    if let (Some(a), Some(b)) = (out_a.take(), out_b.take()) {
      return (a, b);
    }
  }
  panic!("pair futures did not settle");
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
fn byte_by_byte_fragmented_client_hello_extracts_sni() {
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = Rc::new(BufPool::new());
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let (client_io, server_io) = pipe_pair(1);
  let seen = RefCell::new(None);
  let (client, server) = drive_pair(
    connector.connect("localhost", client_io),
    TlsAcceptor::accept_with_resolver(&pool, server_io, |sni: Option<&str>| {
      seen.replace(sni.map(str::to_owned));
      let cfg = server_cfg.clone();
      async move { Some(cfg) }
    }),
  );
  assert!(client.is_ok());
  assert!(server.is_ok());
  assert_eq!(seen.borrow().as_deref(), Some("localhost"));
}

#[test]
fn non_client_hello_or_truncated_wire_fails_without_panic() {
  let (_, server_cfg) = pair_cfg();
  let pool = Rc::new(BufPool::new());
  let acceptor = TlsAcceptor::new(server_cfg, Rc::clone(&pool));
  let mut cx = Context::from_waker(Waker::noop());

  let cases: [&[u8]; 3] = [
    &[0x17, 0x03, 0x03, 0x00, 0x04, 1, 2, 3, 4],
    &[0x16, 0x03, 0x03, 0x00, 0x06, 0x02, 0x00, 0x00, 0x10, 0, 0],
    &[0x16, 0x03, 0x01, 0x00, 0x05, 0x01, 0x00, 0x00, 0x01, 0x00],
  ];

  for wire in cases {
    let (client_io, server_io) = pipe_pair(usize::MAX);
    client_io.tx.borrow_mut().bytes.extend(wire);
    client_io.tx.borrow_mut().closed = true;
    let mut fut = pin!(acceptor.accept_with_sni(server_io));
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(res) => assert!(res.is_err()),
      Poll::Pending => panic!("closed wire must finish synchronously"),
    }
  }
}

/// Builds a ClientHello body with raw `server_name` extension payload bytes.
fn build_client_hello_raw_sni_ext(ext_data: &[u8]) -> Vec<u8> {
  let mut body = Vec::new();
  body.extend_from_slice(&[0x03, 0x03]);
  body.extend_from_slice(&[0xAB; 32]);
  body.push(0);
  body.extend_from_slice(&2u16.to_be_bytes());
  body.extend_from_slice(&[0x13, 0x01]);
  body.extend_from_slice(&[1, 0]);

  let mut ext_buf = Vec::new();
  ext_buf.extend_from_slice(&0u16.to_be_bytes());
  ext_buf.extend_from_slice(&(ext_data.len() as u16).to_be_bytes());
  ext_buf.extend_from_slice(ext_data);
  body.extend_from_slice(&(ext_buf.len() as u16).to_be_bytes());
  body.extend_from_slice(&ext_buf);
  body
}

/// Builds one `ServerNameList` payload from `(name_type, name_bytes)` entries.
fn build_server_name_ext(entries: &[(u8, &[u8])], trailing: &[u8]) -> Vec<u8> {
  let mut list = Vec::new();
  for (kind, name) in entries {
    list.push(*kind);
    list.extend_from_slice(&(name.len() as u16).to_be_bytes());
    list.extend_from_slice(name);
  }
  let mut ext_data = Vec::new();
  ext_data.extend_from_slice(&(list.len() as u16).to_be_bytes());
  ext_data.extend_from_slice(&list);
  ext_data.extend_from_slice(trailing);
  ext_data
}

#[test]
fn sni_parser_rejects_invalid_dns_names_duplicates_and_trailing_bytes() {
  // Duplicate host_name entries inside one ServerNameList.
  let dup = build_server_name_ext(&[(0, b"a.example.com"), (0, b"b.example.com")], &[]);
  assert_eq!(
    parse_client_hello_sni(&build_client_hello_raw_sni_ext(&dup)),
    None
  );

  // Trailing garbage bytes after ServerNameList inside extension_data.
  let trailing = build_server_name_ext(&[(0, b"a.example.com")], &[0xDE, 0xAD]);
  assert_eq!(
    parse_client_hello_sni(&build_client_hello_raw_sni_ext(&trailing)),
    None
  );

  // Empty ServerNameList and empty host_name.
  assert_eq!(
    parse_client_hello_sni(&build_client_hello_raw_sni_ext(&build_server_name_ext(
      &[],
      &[]
    ))),
    None
  );
  assert_eq!(
    parse_client_hello_sni(&build_client_hello_raw_sni_ext(&build_server_name_ext(
      &[(0, b"")],
      &[]
    ))),
    None
  );

  // Control characters, NUL, whitespace, non-ASCII, empty labels, overlong names/labels.
  let overlong_host = format!(
    "{}.{}.{}.example",
    "a".repeat(60),
    "b".repeat(60),
    "c".repeat(126)
  );
  assert!(overlong_host.len() > 253);
  let overlong_label = format!("{}.example.com", "a".repeat(64));
  let invalid_hosts: [&[u8]; 16] = [
    b"bad\0.example.com",
    b"bad\n.example.com",
    b"bad name.example.com",
    b"bad_host.example.com",
    b".example.com",
    b"a..example.com",
    b"example.com.",
    b"-bad.example.com",
    b"bad-.example.com",
    b"*.example.com",
    b"127.0.0.1",
    b"0.0.0.0",
    b"999.999.999.999",
    b"12345",
    overlong_host.as_bytes(),
    overlong_label.as_bytes(),
  ];
  for raw in invalid_hosts {
    assert!(
      !is_valid_dns_host(raw),
      "{:?}",
      String::from_utf8_lossy(raw)
    );
    let ext = build_server_name_ext(&[(0, raw)], &[]);
    assert_eq!(
      parse_client_hello_sni(&build_client_hello_raw_sni_ext(&ext)),
      None,
      "must reject invalid host {:?}",
      String::from_utf8_lossy(raw)
    );
  }

  for legal in [
    b"localhost".as_slice(),
    b"api.example.com".as_slice(),
    b"123.example.com".as_slice(),
    b"a.1-2".as_slice(),
  ] {
    assert!(is_valid_dns_host(legal));
  }

  // Max legal length (253 bytes, 63-byte labels) is accepted.
  let legal_253 = format!(
    "{}.{}.{}.{}.com",
    "a".repeat(63),
    "b".repeat(63),
    "c".repeat(63),
    "d".repeat(57)
  );
  assert_eq!(legal_253.len(), 253);
  let ok_ext = build_server_name_ext(&[(0, legal_253.as_bytes())], &[]);
  assert_eq!(
    parse_client_hello_sni(&build_client_hello_raw_sni_ext(&ok_ext)).as_deref(),
    Some(legal_253.as_str())
  );
}
