//! Byte-layout checks of the traffic-key conversion for the kernel offload.
//!
//! The conversion is plain Rust and runs on every platform, so the keys handed
//! to a kernel are checked here without an operating-system socket; the
//! end-to-end offload lives in `tests/ktls.rs`.

use hio_tls::{TlsError, ktls_cipher, ktls_key_of_raw, ktls_key_of_secret, ktls_version};
use hio_trait::{KtlsCipher, KtlsVersion};
use rustls::{
  CipherSuite, ConnectionTrafficSecrets, ProtocolVersion,
  crypto::cipher::{AeadKey, Iv},
};

/// Nonce base every case shares.
const NONCE: [u8; 12] = [
  0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
];

/// Key bytes of one direction.
fn key_material() -> [u8; 32] {
  let mut key = [0u8; 32];
  for (idx, slot) in key.iter_mut().enumerate() {
    *slot = idx as u8;
  }
  key
}

#[test]
fn version_maps_only_to_kernel_protocol() {
  assert_eq!(
    ktls_version(ProtocolVersion::TLSv1_2).expect("TLS 1.2 is offloadable"),
    KtlsVersion::Tls12
  );
  assert_eq!(
    ktls_version(ProtocolVersion::TLSv1_3).expect("TLS 1.3 is offloadable"),
    KtlsVersion::Tls13
  );
  assert!(matches!(
    ktls_version(ProtocolVersion::TLSv1_1),
    Err(TlsError::UnsupportedKtls)
  ));
}

#[test]
fn cipher_maps_every_kernel_aead() {
  assert_eq!(
    ktls_cipher(CipherSuite::TLS13_AES_128_GCM_SHA256),
    Some(KtlsCipher::Aes128Gcm)
  );
  assert_eq!(
    ktls_cipher(CipherSuite::TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384),
    Some(KtlsCipher::Aes256Gcm)
  );
  assert_eq!(
    ktls_cipher(CipherSuite::TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256),
    Some(KtlsCipher::Chacha20Poly1305)
  );
  assert_eq!(
    ktls_cipher(CipherSuite::TLS_ECDHE_RSA_WITH_AES_128_CBC_SHA256),
    None
  );
}

#[test]
fn aes_gcm_splits_the_nonce_into_salt_and_vector() {
  let key = key_material();
  let aes128 = ktls_key_of_raw(
    ProtocolVersion::TLSv1_3,
    KtlsCipher::Aes128Gcm,
    &key[..16],
    &NONCE,
    7,
  )
  .expect("AES-128-GCM key");
  assert_eq!(aes128.version, KtlsVersion::Tls13);
  assert_eq!(aes128.key_slice().len(), 16);
  assert_eq!(aes128.key_slice(), &key[..16]);
  assert_eq!(aes128.iv_slice().len(), 8);
  assert_eq!(aes128.iv_slice(), &NONCE[4..]);
  assert_eq!(aes128.salt, NONCE[..4]);
  assert_eq!(aes128.seq, 7);

  let aes256 = ktls_key_of_raw(
    ProtocolVersion::TLSv1_2,
    KtlsCipher::Aes256Gcm,
    &key,
    &NONCE,
    9,
  )
  .expect("AES-256-GCM key");
  assert_eq!(aes256.version, KtlsVersion::Tls12);
  assert_eq!(aes256.key_slice().len(), 32);
  assert_eq!(aes256.key_slice(), &key[..]);
  // TLS 1.2 lets the kernel publish the vector as the explicit nonce, so the
  // first record's sequence number is folded in here.
  let mut expected = [0u8; 8];
  expected.copy_from_slice(&NONCE[4..]);
  for (slot, byte) in expected.iter_mut().zip(9u64.to_be_bytes()) {
    *slot ^= byte;
  }
  assert_eq!(aes256.iv_slice(), &expected);
  assert_eq!(aes256.salt, NONCE[..4]);
}

#[test]
fn chacha_keeps_the_whole_nonce() {
  let key = key_material();
  let chacha = ktls_key_of_raw(
    ProtocolVersion::TLSv1_3,
    KtlsCipher::Chacha20Poly1305,
    &key,
    &NONCE,
    0,
  )
  .expect("ChaCha20-Poly1305 key");
  assert_eq!(chacha.key_slice().len(), 32);
  assert_eq!(chacha.iv_slice().len(), 12);
  assert_eq!(chacha.iv_slice(), &NONCE[..]);
  assert_eq!(chacha.salt, [0; 4]);
}

#[test]
fn a_short_key_is_refused() {
  let key = key_material();
  assert!(matches!(
    ktls_key_of_raw(
      ProtocolVersion::TLSv1_3,
      KtlsCipher::Aes256Gcm,
      &key[..16],
      &NONCE,
      0
    ),
    Err(TlsError::UnsupportedKtls)
  ));
}

#[test]
fn extracted_secret_convert_for_every_supported_aead() {
  let key = key_material();
  let aes = ConnectionTrafficSecrets::Aes256Gcm {
    key: AeadKey::from(key),
    iv: Iv::from(NONCE),
  };
  let converted =
    ktls_key_of_secret(3, &aes, ProtocolVersion::TLSv1_3).expect("AES-256-GCM secret");
  assert_eq!(converted.cipher, KtlsCipher::Aes256Gcm);
  assert_eq!(converted.iv_slice(), &NONCE[4..]);
  assert_eq!(converted.salt, NONCE[..4]);
  assert_eq!(converted.seq, 3);

  let chacha = ConnectionTrafficSecrets::Chacha20Poly1305 {
    key: AeadKey::from(key),
    iv: Iv::from(NONCE),
  };
  let converted =
    ktls_key_of_secret(0, &chacha, ProtocolVersion::TLSv1_2).expect("ChaCha20-Poly1305 secret");
  assert_eq!(converted.cipher, KtlsCipher::Chacha20Poly1305);
  assert_eq!(converted.iv_slice(), &NONCE[..]);
  assert_eq!(converted.version, KtlsVersion::Tls12);
}
