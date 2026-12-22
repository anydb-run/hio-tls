//! Record protection: decrypted traffic into a destination, plaintext into
//! sealed records.
//!
//! Every decrypted record takes one of three copy paths (contiguous, vectored,
//! parked); every sealed record grows its block once when rustls asks for more
//! room. [`decrypt`] holds the shared body of the copy paths and [`encrypt`]
//! the sealing paths, so a new destination or a new record kind plugs into one
//! loop instead of copying it.

mod decrypt;
mod encrypt;

use std::ptr::copy_nonoverlapping;

use hio_buf::BufPool;
use hio_trait::IoSliceMutRaw;
use rustls::{Error as RustlsError, unbuffered::ConnectionState};

use super::state::{PlainBuf, Step, Want};
use crate::error::{Result, TlsError};

/// Handles one state produced by the unbuffered machine.
pub(super) fn handle<Data>(
  state: ConnectionState<'_, '_, Data>,
  pool: &BufPool,
  plain: &mut PlainBuf,
  want: Want<'_>,
  rustls_plain: &mut bool,
) -> Result<Step> {
  match state {
    ConnectionState::ReadTraffic(traffic) => match want {
      Want::Copy(dst) => decrypt::copy_traffic(traffic, pool, plain, dst, rustls_plain),
      Want::CopyVec(entry_li) => {
        decrypt::copy_vec_traffic(traffic, pool, plain, entry_li, rustls_plain)
      }
      Want::Park | Want::Encrypt(_) | Want::EncryptVec(_) | Want::Close => {
        decrypt::park_traffic(traffic, pool, plain, rustls_plain)
      }
    },
    ConnectionState::WriteTraffic(mut traffic) => {
      // rustls reports a write state only while no decrypted record is queued.
      *rustls_plain = false;
      match want {
        Want::Encrypt(src) => encrypt::encrypt(&mut traffic, src, pool),
        Want::EncryptVec(src_li) => encrypt::encrypt_vec(&mut traffic, src_li, pool),
        Want::Close => encrypt::close(&mut traffic, pool),
        Want::Park | Want::Copy(_) | Want::CopyVec(_) => Ok(Step::Open),
      }
    }
    state => {
      // Handshake, close and idle states also report no queued plaintext.
      *rustls_plain = false;
      control(state, pool)
    }
  }
}

/// Copies `src` into the writable spans of `entry_li` from the entry cursor.
///
/// `idx` and `off` name the entry slot that the next byte occupies, so
/// successive calls keep filling where the previous record stopped. An
/// exhausted entry is skipped in place, so the copy continues into the later
/// entries and returns early only when the vector itself runs out of space;
/// the return value is the number of bytes written.
pub(super) fn fill_entry_li(
  entry_li: &[IoSliceMutRaw],
  idx: &mut usize,
  off: &mut usize,
  src: &[u8],
) -> usize {
  let mut done = 0usize;
  while done < src.len() {
    while *idx < entry_li.len() && *off >= entry_li[*idx].len {
      *idx += 1;
      *off = 0;
    }
    let Some(entry) = entry_li.get(*idx) else {
      break;
    };
    let take = (entry.len - *off).min(src.len() - done);
    // SAFETY: the token keeps every entry writable for `entry.len` bytes and
    // `src` holds the copied span readable where it does not overlap the entry.
    unsafe { copy_nonoverlapping(src[done..].as_ptr(), entry.ptr.add(*off), take) };
    *off += take;
    done += take;
  }
  done
}

/// Handles a handshake, close or future state.
///
/// Cold: these states own rustls handshake payloads, whose construction and
/// drop glue must not be emitted into the hot decryption path.
#[cold]
#[inline(never)]
fn control<Data>(state: ConnectionState<'_, '_, Data>, pool: &BufPool) -> Result<Step> {
  match state {
    ConnectionState::EncodeTlsData(mut encode) => {
      Ok(Step::Control(encrypt::encode_record(&mut encode, pool)?))
    }
    ConnectionState::TransmitTlsData(done) => {
      done.done();
      Ok(Step::Again)
    }
    ConnectionState::BlockedHandshake => Ok(Step::Input),
    ConnectionState::PeerClosed => Ok(Step::PeerClosed),
    ConnectionState::Closed => Ok(Step::Closed),
    // Early (0-RTT) data is never enabled by this crate, so no state can hand
    // it out; any state added by a future rustls release is refused instead of
    // being silently dropped.
    _ => Err(TlsError::UnexpectedState),
  }
}

/// Maps a rustls failure to the crate vocabulary.
///
/// Cold: the error owns `Arc`-backed state, so its construction stays out of
/// line with the rest of the parser's failure path.
#[cold]
#[inline(never)]
pub(super) fn rustls_err(err: RustlsError) -> TlsError {
  TlsError::from(err)
}
