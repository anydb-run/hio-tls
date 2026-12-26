//! Server bundle preparation, client TLS connectors and `ExecClock` tests.

use std::{
  env,
  ffi::OsString,
  fs, io,
  path::{Path, PathBuf},
  process,
  rc::Rc,
  time::{Duration, SystemTime, UNIX_EPOCH},
};

use hio_buf::BufPool;
use hio_cert::{
  CertError, CertStoreCfg, Clock, ExecClock,
  bundle::{build_ktls_server_cfg, build_server_config, prepare, server_config_builder},
  client::{
    ClientVerifyMode, NoVerify, VerifyChain, client_config_builder, load_system_root_store,
    tls_connector, webpki_root_store,
  },
};
use hio_cert_trait::CertBundle;
use rustls::{
  client::danger::ServerCertVerifier,
  pki_types::{CertificateDer, ServerName, UnixTime},
};
use rustls_graviola_quic::default_provider;

struct EnvGuard {
  file: Option<OsString>,
  dir: Option<OsString>,
  root: PathBuf,
}

impl EnvGuard {
  fn new() -> io::Result<Self> {
    let stamp = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .unwrap_or_default()
      .as_nanos();
    let root = env::temp_dir().join(format!("hio_cert_client_{}_{stamp}", process::id()));
    fs::create_dir_all(root.join("ca_dir"))?;
    Ok(Self {
      file: env::var_os("SSL_CERT_FILE"),
      dir: env::var_os("SSL_CERT_DIR"),
      root,
    })
  }

  fn set_file(&self, path: &Path) {
    // SAFETY: all environment tests in this binary run inside this single test function.
    unsafe {
      env::set_var("SSL_CERT_FILE", path);
      env::remove_var("SSL_CERT_DIR");
    }
  }

  fn set_dir(&self, val: OsString) {
    // SAFETY: all environment tests in this binary run inside this single test function.
    unsafe {
      env::set_var("SSL_CERT_DIR", val);
      env::remove_var("SSL_CERT_FILE");
    }
  }
}

impl Drop for EnvGuard {
  fn drop(&mut self) {
    // SAFETY: restoring prior env vars cleanly on unwind or completion.
    unsafe {
      match &self.file {
        Some(value) => env::set_var("SSL_CERT_FILE", value),
        None => env::remove_var("SSL_CERT_FILE"),
      }
      match &self.dir {
        Some(value) => env::set_var("SSL_CERT_DIR", value),
        None => env::remove_var("SSL_CERT_DIR"),
      }
    }
    let _ = fs::remove_dir_all(&self.root);
  }
}

#[test]
fn server_and_client_builder_prepare_valid_cfg() {
  let bundle = CertBundle::pem(
    hio_fixture::LOCALHOST_CERT_PEM.to_owned(),
    hio_fixture::KEY_PEM.to_owned(),
  );
  let cfg = build_server_config(bundle.clone(), vec![b"h2".to_vec()]).unwrap();
  assert_eq!(cfg.alpn_protocols, vec![b"h2".to_vec()]);

  let ktls = build_ktls_server_cfg(bundle, vec![b"postgresql".to_vec()]).unwrap();
  assert!(ktls.enable_secret_extraction);
  assert_eq!(ktls.send_tls13_tickets, 0);
  assert_eq!(ktls.alpn_protocols, vec![b"postgresql".to_vec()]);

  let _ = server_config_builder().unwrap();
  let _ = client_config_builder().unwrap();
  let _ = tls_connector(ClientVerifyMode::NoVerify, Rc::new(BufPool::new())).unwrap();
}

#[test]
fn exec_clock_returns_nonzero_epoch_outside_runtime() {
  let now = ExecClock.now();
  assert!(now > UNIX_EPOCH);
}

#[test]
fn root_store_loading_and_verifier_enforce_policy() {
  let guard = EnvGuard::new().unwrap();
  let ca_path = guard.root.join("ca.pem");
  let bad_path = guard.root.join("bad.pem");
  let ca_dir = guard.root.join("ca_dir");
  fs::write(&ca_path, hio_fixture::LOCALHOST_CERT_PEM).unwrap();
  fs::write(&bad_path, b"not a pem certificate").unwrap();
  fs::write(ca_dir.join("leaf.pem"), hio_fixture::LOCALHOST_CERT_PEM).unwrap();

  guard.set_file(&ca_path);
  let _ = tls_connector(ClientVerifyMode::VerifyCa, Rc::new(BufPool::new())).unwrap();
  let _ = tls_connector(ClientVerifyMode::VerifyFull, Rc::new(BufPool::new())).unwrap();

  let store = load_system_root_store().unwrap();
  let alg = default_provider().signature_verification_algorithms;
  let chain_verifier = VerifyChain::new(store, alg);
  let no_verify = NoVerify::new(alg);
  let cert = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER.to_vec());
  let other_host = ServerName::try_from("wrong.example.test").unwrap();
  // `EXPIRING_2027_CERT_DER` and `LOCALHOST_CERT_DER` are valid starting from 2025-01-01.
  let now = UnixTime::since_unix_epoch(Duration::from_secs(
    hio_fixture::EXPIRING_2027_SECS - 86_400,
  ));

  chain_verifier
    .verify_server_cert(&cert, &[], &other_host, &[], now)
    .expect("VerifyChain accepts valid self-signed trust anchor regardless of host");
  no_verify
    .verify_server_cert(&cert, &[], &other_host, &[], now)
    .expect("NoVerify accepts any certificate");

  let missing_dir = guard.root.join("missing_dir");
  guard.set_dir(env::join_paths([missing_dir, ca_dir]).unwrap());
  let _ = load_system_root_store().unwrap();

  guard.set_file(&bad_path);
  assert!(matches!(
    tls_connector(ClientVerifyMode::VerifyFull, Rc::new(BufPool::new())),
    Err(CertError::TrustStore(_))
  ));

  let webpki = webpki_root_store();
  assert!(!webpki.is_empty());
}

#[test]
fn prepare_reads_utc_and_generalized_time_expiry() {
  let cfg = CertStoreCfg::new();
  let utc = CertBundle::der(
    vec![
      hio_fixture::EXPIRING_2027_CERT_DER
        .to_vec()
        .into_boxed_slice(),
    ],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  );
  let prepared_utc = prepare(utc, &cfg).expect("UTCTime certificate prepares");
  assert_eq!(
    prepared_utc.not_after,
    UNIX_EPOCH + Duration::from_secs(hio_fixture::EXPIRING_2027_SECS)
  );

  let gen_time = CertBundle::der(
    vec![
      hio_fixture::EXPIRING_2050_CERT_DER
        .to_vec()
        .into_boxed_slice(),
    ],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  );
  let prepared_gen = prepare(gen_time, &cfg).expect("GeneralizedTime certificate prepares");
  assert_eq!(
    prepared_gen.not_after,
    UNIX_EPOCH + Duration::from_secs(hio_fixture::EXPIRING_2050_SECS)
  );

  let invalid = CertBundle::der(
    vec![vec![0x30, 0x03, 0x30, 0x01, 0x00].into_boxed_slice()],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  );
  assert!(prepare(invalid, &cfg).is_err());
}

#[test]
fn prepare_applies_ktls_switch_only_to_tcp() {
  let default_cfg = CertStoreCfg::new();
  assert!(!default_cfg.ktls());
  let default_bundle = CertBundle::der(
    vec![
      hio_fixture::EXPIRING_2027_CERT_DER
        .to_vec()
        .into_boxed_slice(),
    ],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  );
  let prepared_default = prepare(default_bundle, &default_cfg).expect("default prepare succeeds");
  assert!(!prepared_default.tcp.enable_secret_extraction);
  assert!(prepared_default.tcp.send_tls13_tickets > 0);
  assert!(!prepared_default.quic.enable_secret_extraction);

  let ktls_cfg = CertStoreCfg::new()
    .with_alpn_tcp(vec![b"postgresql".to_vec()])
    .with_ktls(true);
  assert!(ktls_cfg.ktls());
  let ktls_bundle = CertBundle::der(
    vec![
      hio_fixture::EXPIRING_2027_CERT_DER
        .to_vec()
        .into_boxed_slice(),
    ],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  );
  let prepared_ktls = prepare(ktls_bundle, &ktls_cfg).expect("kTLS prepare succeeds");
  assert!(prepared_ktls.tcp.enable_secret_extraction);
  assert_eq!(prepared_ktls.tcp.send_tls13_tickets, 0);
  assert_eq!(
    prepared_ktls.tcp.alpn_protocols,
    vec![b"postgresql".to_vec()]
  );
  assert!(!prepared_ktls.quic.enable_secret_extraction);
}
