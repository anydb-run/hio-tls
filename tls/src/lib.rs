//! Unbuffered TLS for hio.
//!
//! The crate drives the rustls unbuffered state machine directly over any
//! ownership-lending stream, so a connection keeps no 16 KB record buffers at
//! rest. Ciphertext is read into a pooled block and handed to rustls in place;
//! rustls hands each decrypted record back as an owned chunk, which is copied
//! into the caller's buffer (or parked in one pooled block while a vectored
//! reader catches up); and every block returns to the pool the moment it is
//! drained. An idle keep-alive connection holds no buffer at all, which keeps
//! ten thousand of them far below the usual buffered-client footprint.
//!
//! [`TlsStream`] implements the rental read and write contracts, forwards
//! [`hio_trait::AsDriverSock`] to the wrapped transport, and can hand its
//! traffic keys to the Linux kernel right after the handshake: record
//! protection then lives in the socket, the userspace TLS memory drops to zero,
//! and zero-copy senders such as `hio_fs::send_file` reach the encrypted
//! connection directly.
//!
//! An offloaded stream leaves post-handshake traffic keys to the caller. The
//! kernel decrypts every record, so a TLS 1.3 `KeyUpdate` or `NewSessionTicket`
//! never reaches the userspace machine, and kTLS offers no interface to install
//! an updated key. An offloaded connection therefore does not follow a
//! `KeyUpdate` and does not track the cipher-suite confidentiality limit:
//! rebuild a long-lived connection before that limit, or keep it on userspace
//! TLS.
//!
//! [`TlsStream::alpn_protocol`] reports the application protocol the handshake
//! negotiated, retaining both standard and custom protocols after kernel offload.
//! [`TlsStream::into_split_with`] divides a stream into [`TlsReadHalf`] and
//! [`TlsWriteHalf`] over a caller-supplied transport split, so a reader and a
//! writer make progress at the same time without the crate depending on any
//! concrete socket type.

mod error;
mod ktls;
mod stream;

/// Reports whether this build can hand TLS records to the Linux kernel.
///
/// The answer folds the target and the `ktls` feature into a compile-time
/// constant, so a caller can shape its expectation without probing the
/// kernel itself.
pub const fn ktls_compiled() -> bool {
  cfg!(all(target_os = "linux", feature = "ktls"))
}

pub use error::{Result, TlsError};
pub use ktls::{ktls_cipher, ktls_key_of_raw, ktls_key_of_secret, ktls_version};
pub use stream::{
  KtlsState, SecretExtract, SniFuture, SniResolve, TlsAcceptor, TlsConnector, TlsIo, TlsReadHalf,
  TlsReadIo, TlsSplit, TlsSplitPair, TlsState, TlsStream, TlsWriteHalf, USER_TLS_SIZE,
  is_valid_dns_host, parse_client_hello_sni,
};
