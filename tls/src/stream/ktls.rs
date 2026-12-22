//! Kernel TLS hand-off of a completed handshake.
//!
//! The hand-off consumes the userspace machine, so every check runs before it
//! and a failure poisons the stream instead of silently running unencrypted.

use super::{TlsIo, TlsStream};
use crate::{
  error::{Result, TlsError},
  ktls::{ktls_cipher, ktls_key_of_secret},
  stream::{
    KtlsState,
    state::{TlsMode, UserConn, UserTlsState},
  },
};

impl<S: TlsIo> TlsStream<S> {
  /// Hands the traffic keys to the kernel when the machine is idle.
  ///
  /// The userspace machine only gives up its state when nothing is buffered and
  /// secret extraction was enabled. The transport must also have drained its
  /// own ciphertext window: bytes parked there were encrypted before the switch
  /// and would otherwise be handed back as plaintext after it. A buffered
  /// transport defers the hand-off to the next call, which retries after the
  /// userspace machine consumes those bytes.
  pub(super) fn offload(&mut self) -> Result<()> {
    if !self.core.can_offload() {
      return Ok(());
    }
    if self.io.has_buffered_read() {
      return Ok(());
    }
    self.offload_kernel()
  }

  /// Moves record protection into the kernel.
  ///
  /// Every check runs before the userspace machine is consumed, so a kernel
  /// without the module or without a matching suite leaves the stream on the
  /// userspace path. Once the machine is gone the stream is poisoned: any
  /// failure reports [`ErrorKind::ConnectionAborted`](hio_trait::ErrorKind::ConnectionAborted)
  /// on every later operation instead of masquerading as a clean end of the
  /// transport.
  fn offload_kernel(&mut self) -> Result<()> {
    let version = {
      let Some(TlsMode::User(user)) = self.core.state.as_mut() else {
        return Ok(());
      };
      let Some(version) = user.conn.protocol_version() else {
        return Ok(());
      };
      let Some(suite) = user.conn.cipher_suite() else {
        return Ok(());
      };
      if ktls_cipher(suite).is_none() {
        user.extract = false;
        self.core.ktls = KtlsState::CipherUnsupported;
        return Ok(());
      }
      version
    };
    if self.io.ktls_raw_fd().is_none() || !self.io.ktls_supported() {
      if let Some(TlsMode::User(user)) = self.core.state.as_mut() {
        user.extract = false;
      }
      self.core.ktls = KtlsState::Unsupported;
      return Ok(());
    }
    self.core.broken = true;
    // The machine is consumed from here on, so a later `?` leaves the stream
    // poisoned and must report the failed hand-off instead of userspace TLS.
    self.core.ktls = KtlsState::Failed;
    let Some(TlsMode::User(user)) = self.core.state.take() else {
      unreachable!("the user machine was checked above");
    };
    let UserTlsState { conn, .. } = *user;
    // Everything that could keep the userspace machine alive is gone, so the
    // conversion must succeed; a failure leaves the stream poisoned instead of
    // silently running unencrypted.
    //
    // The returned `KernelConnection` is dropped with the machine. Keeping it
    // could not make the stream handle a post-handshake message: once kTLS owns
    // record protection the kernel decrypts every record, so a TLS 1.3
    // `KeyUpdate` or `NewSessionTicket` never reaches userspace as a handshake
    // message, and `update_rx_secret` would only help if this stream could
    // install the new key back into the socket, which the transport interface
    // does not expose. The stream documents that boundary instead of carrying a
    // connection that cannot observe the events it exists for.
    let alpn = super::Alpn::from_proto(conn.alpn_protocol());
    let extracted = match conn {
      UserConn::Client(conn) => conn
        .dangerous_into_kernel_connection()
        .map(|(extracted, _kernel)| extracted),
      UserConn::Server(conn) => conn
        .dangerous_into_kernel_connection()
        .map(|(extracted, _kernel)| extracted),
    };
    let extracted = extracted.map_err(TlsError::Rustls)?;
    let tx = ktls_key_of_secret(extracted.tx.0, &extracted.tx.1, version)?;
    let rx = ktls_key_of_secret(extracted.rx.0, &extracted.rx.1, version)?;
    self.io.install_ktls(&tx, &rx)?;
    self.core.state = Some(TlsMode::Kernel(alpn));
    self.core.broken = false;
    self.core.ktls = KtlsState::Offloaded;
    Ok(())
  }
}
