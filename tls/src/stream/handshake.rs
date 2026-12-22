//! Handshake, flush and shutdown loops over one [`Session`].

use core::ptr::copy_nonoverlapping;

use hio_buf::PooledBuf;

use super::{
  drive::Session,
  sni::SniSniffer,
  state::{Step, Want},
};
use crate::error::{Result, TlsError};

/// Appends `next` onto `pending`, returning an overflowed chunk to transmit first.
fn append_control<D: Session>(
  session: &mut D,
  pending: &mut Option<PooledBuf>,
  next: PooledBuf,
) -> Option<PooledBuf> {
  let Some(cur) = pending.as_mut() else {
    *pending = Some(next);
    return None;
  };
  let cur_len = cur.len();
  let next_len = next.len();
  let need = cur_len.saturating_add(next_len);
  if need <= cur.cap() {
    let dst = cur.open_mut(cur_len, next_len);
    // SAFETY: `dst` offers `next_len` writable bytes and `next` does not overlap `cur`.
    unsafe { copy_nonoverlapping(next.as_slice().as_ptr(), dst.as_mut_ptr(), next_len) };
    // SAFETY: `need` bytes are now initialized in `cur`.
    unsafe { cur.set_len(need) };
    return None;
  }
  let grown = session.with_core(|core| {
    let pool = core.pool()?;
    let mut larger = pool.alloc_for(need)?;
    let dst = larger.open_mut(0, need);
    // SAFETY: `larger` offers `need` writable bytes; `cur` and `next` are disjoint.
    unsafe {
      copy_nonoverlapping(cur.as_slice().as_ptr(), dst.as_mut_ptr(), cur_len);
      copy_nonoverlapping(
        next.as_slice().as_ptr(),
        dst.as_mut_ptr().add(cur_len),
        next_len,
      );
    }
    // SAFETY: `need` bytes were written above.
    unsafe { larger.set_len(need) };
    Some(larger)
  });
  if let Some(larger) = grown {
    *pending = Some(larger);
    None
  } else {
    pending.replace(next)
  }
}

/// Flushes any coalesced handshake control block.
#[inline]
async fn flush_pending<D: Session>(session: &mut D, pending: &mut Option<PooledBuf>) -> Result<()> {
  if let Some(buf) = pending.take() {
    session.transmit(buf).await?;
  }
  Ok(())
}

/// Drives the machine until the handshake can carry application data.
pub(super) async fn handshake_via<D: Session>(
  mut session: D,
  mut sniffer: Option<&mut SniSniffer>,
) -> Result<()> {
  let mut pending: Option<PooledBuf> = None;
  loop {
    let step = match session.step(Want::Park) {
      Ok(step) => step,
      Err(err) => {
        let _ = flush_pending(&mut session, &mut pending).await;
        return Err(err);
      }
    };
    match step {
      Step::Control(buf) => {
        if let Some(overflow) = append_control(&mut session, &mut pending, buf) {
          session.transmit(overflow).await?;
        }
      }
      Step::Record(..) | Step::Again | Step::Read(_) => {}
      Step::Parked { left } => {
        flush_pending(&mut session, &mut pending).await?;
        // Application data inside the last handshake packet means the
        // handshake itself finished; the parked bytes are served first.
        if left {
          return Ok(());
        }
      }
      Step::Open => {
        flush_pending(&mut session, &mut pending).await?;
        return Ok(());
      }
      Step::Input => {
        flush_pending(&mut session, &mut pending).await?;
        let cnt = session.fill().await?;
        if cnt == 0 {
          return Err(TlsError::UnexpectedEof);
        }
        if let Some(sniffer) = sniffer.as_deref_mut()
          && !sniffer.is_done()
        {
          session.with_core_ref(|core| {
            if let Some(tail) = core.rx_tail(cnt) {
              sniffer.feed(tail);
            }
          });
        }
      }
      Step::PeerClosed => {
        flush_pending(&mut session, &mut pending).await?;
        // A close notification that arrives together with the last handshake
        // message still leaves a usable stream: reads report the end.
        if session.handshaking() {
          return Err(TlsError::HandshakeIncomplete);
        }
        return Ok(());
      }
      Step::Closed => {
        let _ = flush_pending(&mut session, &mut pending).await;
        return Err(TlsError::HandshakeIncomplete);
      }
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Step::Kernel => {
        flush_pending(&mut session, &mut pending).await?;
        return Ok(());
      }
    }
  }
}

/// Pushes every buffered control record towards the transport.
pub(super) async fn flush_via<D: Session>(mut session: D) -> Result<()> {
  session.check_alive()?;
  if !session.needs_flush_step() {
    return session.flush_io().await.map_err(TlsError::from);
  }
  loop {
    match session.step(Want::Park)? {
      Step::Control(buf) => session.transmit(buf).await?,
      Step::Record(..) => {}
      Step::Again | Step::Read(_) => {}
      Step::Parked { left } => {
        if left {
          break;
        }
      }
      Step::Open | Step::Input | Step::PeerClosed | Step::Closed => break,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Step::Kernel => break,
    }
  }
  session.flush_io().await.map_err(TlsError::from)
}

/// Queues a close notification and half-closes the transport.
///
/// A stream a cancelled transfer desynchronised skips the notification and
/// only closes the transport, so the peer observes the truncation it would have
/// received anyway.
///
/// A failed close notification does not stop the half-close: the write direction
/// must still end, because a peer waiting for the end of the stream would
/// otherwise block on a transport that is already unusable. The first error is
/// kept and returned after the transport shutdown ran.
pub(super) async fn shutdown_via<D: Session>(mut session: D) -> Result<()> {
  let mut first_err = None;
  while !session.broken() {
    let step = match session.step(Want::Close) {
      Ok(step) => step,
      Err(err) => {
        first_err = Some(err);
        break;
      }
    };
    match step {
      Step::Control(buf) => {
        if let Err(err) = session.transmit(buf).await {
          first_err = Some(err);
          break;
        }
      }
      Step::Record(..) => {}
      // A pending peer close notification is consumed so the loop can still
      // reach the write direction and queue our own notification.
      Step::Again | Step::Read(_) | Step::PeerClosed => {}
      Step::Parked { left } => {
        if left {
          break;
        }
      }
      Step::Open | Step::Input | Step::Closed => break,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Step::Kernel => break,
    }
  }
  let shutdown = session.shutdown_io().await.map_err(TlsError::from);
  match first_err {
    // The notification failure is the reason the caller asked about, and the
    // shutdown error is a consequence of the same dead transport.
    Some(err) => Err(err),
    None => shutdown,
  }
}
