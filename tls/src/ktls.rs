//! Traffic-key conversion for the kernel TLS offload.
//!
//! The conversion is plain Rust and runs on every platform, so the byte layout
//! handed to a kernel can be unit-tested without an operating-system socket.
//! The offload probe and the socket install are part of the transport contract
//! ([`hio_trait::AsKtlsFd`]), so this crate never names a platform package.

use hio_trait::{KtlsCipher, KtlsKey, KtlsVersion};
use rustls::{CipherSuite, ConnectionTrafficSecrets, ProtocolVersion};

use crate::error::{Result, TlsError};

/// Nonce length every supported AEAD algorithm uses.
const NONCE_LEN: usize = 12;
/// Largest key any supported AEAD algorithm uses.
const KEY_MAX: usize = 32;
/// AES-GCM salt length, the part of the nonce the sequence number never touches.
const SALT_LEN: usize = 4;

/// Kernel TLS version of a negotiated protocol version.
pub fn ktls_version(version: ProtocolVersion) -> Result<KtlsVersion> {
  match version {
    ProtocolVersion::TLSv1_2 => Ok(KtlsVersion::Tls12),
    ProtocolVersion::TLSv1_3 => Ok(KtlsVersion::Tls13),
    _ => Err(TlsError::UnsupportedKtls),
  }
}

/// Kernel record cipher of a negotiated cipher suite.
///
/// Returns `None` for every suite the kernel cannot protect, so the caller
/// stays on the userspace path instead of consuming its state machine.
pub fn ktls_cipher(suite: CipherSuite) -> Option<KtlsCipher> {
  match suite {
    CipherSuite::TLS13_AES_128_GCM_SHA256
    | CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256
    | CipherSuite::TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256 => Some(KtlsCipher::Aes128Gcm),
    CipherSuite::TLS13_AES_256_GCM_SHA384
    | CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384
    | CipherSuite::TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384 => Some(KtlsCipher::Aes256Gcm),
    CipherSuite::TLS13_CHACHA20_POLY1305_SHA256
    | CipherSuite::TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256
    | CipherSuite::TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256 => {
      Some(KtlsCipher::Chacha20Poly1305)
    }
    _ => None,
  }
}

/// Converts one extracted traffic secret into kernel key material.
///
/// `seq` is the record sequence number the first record after the hand-off
/// carries, so the kernel continues the same nonce counter rustls would use.
pub fn ktls_key_of_secret(
  seq: u64,
  secret: &ConnectionTrafficSecrets,
  version: ProtocolVersion,
) -> Result<KtlsKey> {
  let (cipher, key, iv) = match secret {
    ConnectionTrafficSecrets::Aes128Gcm { key, iv } => {
      (KtlsCipher::Aes128Gcm, key.as_ref(), iv.as_ref())
    }
    ConnectionTrafficSecrets::Aes256Gcm { key, iv } => {
      (KtlsCipher::Aes256Gcm, key.as_ref(), iv.as_ref())
    }
    ConnectionTrafficSecrets::Chacha20Poly1305 { key, iv } => {
      (KtlsCipher::Chacha20Poly1305, key.as_ref(), iv.as_ref())
    }
    _ => return Err(TlsError::UnsupportedKtls),
  };
  ktls_key_of_raw(version, cipher, key, iv, seq)
}

/// Builds kernel key material from the raw secret bytes of one direction.
///
/// A kernel AES-GCM record takes the fixed nonce prefix as a four-byte salt and
/// the remaining eight bytes as the initialization vector; the nonce it
/// protects each record with is `salt || iv` XOR the record sequence number.
/// rustls stores the whole twelve-byte nonce base in one value, so the two
/// halves are split here.
///
/// TLS 1.2 AES-GCM is the one case the kernel does not fold the sequence number
/// into: it transmits the eight-byte vector as the explicit nonce and advances
/// it by one per record, while rustls XORs the sequence number itself. The
/// first record is therefore pre-folded here so both sides agree on it.
/// Records after the first carry a narrow theoretical collision window: the
/// additive walk over the folded vector can in theory reach a nonce the pure
/// XOR walk of the userspace machine would have picked for a different
/// sequence number. The window is harmless, because an offloaded direction
/// never mixes the two walks, so the nonce sequence it actually sends stays
/// unique and the AEAD remains self-consistent.
/// ChaCha20-Poly1305 uses all twelve bytes as its initialization vector, no
/// salt, and always lets the kernel fold the sequence number in.
pub fn ktls_key_of_raw(
  version: ProtocolVersion,
  cipher: KtlsCipher,
  key: &[u8],
  iv: &[u8],
  seq: u64,
) -> Result<KtlsKey> {
  let key_len = cipher.key_len();
  if key.len() != key_len || iv.len() != NONCE_LEN {
    return Err(TlsError::UnsupportedKtls);
  }
  let mut out = KtlsKey {
    version: ktls_version(version)?,
    cipher,
    key: [0; KEY_MAX],
    iv: [0; NONCE_LEN],
    salt: [0; SALT_LEN],
    seq,
  };
  out.key[..key_len].copy_from_slice(key);
  match cipher {
    KtlsCipher::Aes128Gcm | KtlsCipher::Aes256Gcm => {
      out.salt.copy_from_slice(&iv[..SALT_LEN]);
      out.iv[..cipher.iv_len()].copy_from_slice(&iv[SALT_LEN..]);
      if matches!(out.version, KtlsVersion::Tls12) {
        for (slot, byte) in out.iv[..cipher.iv_len()].iter_mut().zip(seq.to_be_bytes()) {
          *slot ^= byte;
        }
      }
    }
    KtlsCipher::Chacha20Poly1305 => out.iv.copy_from_slice(iv),
  }
  Ok(out)
}
