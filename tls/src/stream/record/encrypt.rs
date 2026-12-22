//! Plaintext into sealed records, packed into pooled blocks.

use core::{result::Result as CoreResult, slice::from_raw_parts};
use std::ptr::copy_nonoverlapping;

use hio_buf::{BufPool, PooledBuf};
use hio_trait::IoSliceRaw;
use rustls::unbuffered::{EncodeError, EncodeTlsData, EncryptError, WriteTraffic};

use crate::{
  error::{Result, TlsError},
  stream::{HANDSHAKE_BLOCK, RECORD_OVERHEAD_MAX, RECORD_PLAIN_MAX, WRITE_BATCH_MAX, state::Step},
};

/// Encrypts up to [`WRITE_BATCH_MAX`] bytes of `src` into one pooled block.
///
/// Every length goes through the batch state machine: `src` splits into
/// records of at most [`RECORD_PLAIN_MAX`] bytes, and up to four of them pack
/// into one `K64` block.
pub(super) fn encrypt<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src: &[u8],
  pool: &BufPool,
) -> Result<Step> {
  let mut batch = Batch::new(pool, src.len())?;
  for chunk in src.chunks(RECORD_PLAIN_MAX) {
    if !batch.seal(traffic, chunk)? {
      break;
    }
  }
  Ok(batch.finish())
}

/// One pooled block being filled with sealed records.
///
/// Both plaintext sources share this state machine: each only yields successive
/// chunks of at most [`RECORD_PLAIN_MAX`] bytes while the batch tracks the
/// ciphertext offset, the sealed plaintext and the block itself.
struct Batch<'a> {
  pool: &'a BufPool,
  block: Option<PooledBuf>,
  /// End of the sealed ciphertext in `block`.
  cipher: usize,
  /// Plaintext sealed into the batch so far.
  plain: usize,
}

impl<'a> Batch<'a> {
  /// Rents a block sized for `total` plaintext bytes split into records.
  fn new(pool: &'a BufPool, total: usize) -> Result<Self> {
    let record_cnt = total.div_ceil(RECORD_PLAIN_MAX);
    let need = total + record_cnt * RECORD_OVERHEAD_MAX;
    Ok(Self {
      pool,
      block: Some(pool.alloc_for(need).ok_or(TlsError::RecordOverflow)?),
      cipher: 0,
      plain: 0,
    })
  }

  /// Seals `chunk` after the records already packed, reporting whether the
  /// batch still has room for another chunk.
  ///
  /// The whole remaining block is offered to rustls, so a chunk that a smaller
  /// `max_fragment_size` splits into several records still packs. A block with
  /// no room left stops the batch at its sealed prefix; before any record is
  /// sealed a size request may instead replace the block with one of the size
  /// rustls asked for, because the send sequence has not advanced yet.
  fn seal<Data>(&mut self, traffic: &mut WriteTraffic<'_, Data>, chunk: &[u8]) -> Result<bool> {
    let block = self
      .block
      .as_mut()
      .expect("a batch keeps its block until finish");
    if self.cipher == block.cap() {
      return Ok(false);
    }
    let window = block.cap() - self.cipher;
    match traffic.encrypt(chunk, open_out_at(block, self.cipher, window)) {
      Ok(cnt) => {
        self.cipher += cnt;
        self.plain += chunk.len();
        Ok(true)
      }
      Err(EncryptError::InsufficientSize(missing)) if self.plain == 0 => {
        // Release the block first, so the pool may hand its room to the retry.
        self.block = None;
        let block = reseal(traffic, chunk, self.pool, missing.required_size)?;
        self.cipher = block.len();
        self.plain = chunk.len();
        self.block = Some(block);
        Ok(true)
      }
      // Records already sealed advanced the send sequence, so their prefix must
      // be transmitted instead of being dropped.
      Err(EncryptError::InsufficientSize(_)) => Ok(false),
      Err(err) => Err(encrypt_err(err)),
    }
  }

  /// Ends the batch at its sealed prefix.
  fn finish(self) -> Step {
    if self.plain == 0 {
      return Step::Open;
    }
    let mut block = self
      .block
      .expect("a batch with sealed records keeps its block");
    block.truncate(self.cipher);
    Step::Record(block, self.plain)
  }
}

/// Encrypts the entries of a vector straight into one pooled block.
///
/// Entries too small for a record are coalesced in a rented stage block up to
/// [`RECORD_PLAIN_MAX`], so a batch of small buffers becomes one record and
/// still needs neither a plaintext block nor a second ciphertext block. An
/// entry of at least one record is sealed directly from its owner, with no
/// copy at all. A full block ends the batch with a short plaintext count,
/// which the caller simply retries.
pub(super) fn encrypt_vec<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src_li: &[IoSliceRaw],
  pool: &BufPool,
) -> Result<Step> {
  let total = src_li
    .iter()
    .fold(0usize, |acc, entry| acc.saturating_add(entry.len))
    .min(WRITE_BATCH_MAX);
  if total == 0 {
    return Ok(Step::Open);
  }
  let mut batch = Batch::new(pool, total)?;
  // Stage block for small entries, rented on first use so a batch of
  // record-sized entries never pays for one.
  let mut stage: Option<PooledBuf> = None;
  let mut stage_len = 0usize;
  let mut left = total;
  'entry: for entry in src_li {
    if entry.len == 0 {
      continue;
    }
    // SAFETY: the vector token keeps every entry readable for `entry.len` bytes
    // while `src_li` is borrowed, which outlives this call.
    let src = unsafe { from_raw_parts(entry.ptr, entry.len) };
    let mut off = 0usize;
    while off < src.len() && left > 0 {
      let rest = &src[off..];
      if stage_len == 0 && rest.len() >= RECORD_PLAIN_MAX {
        // A full record reads straight from the caller's buffer.
        let take = RECORD_PLAIN_MAX.min(left);
        if !batch.seal(traffic, &rest[..take])? {
          break 'entry;
        }
        off += take;
        left -= take;
        continue;
      }
      // Small entries accumulate until one whole record is ready.
      if stage.is_none() {
        stage = Some(
          pool
            .alloc_for(RECORD_PLAIN_MAX)
            .ok_or(TlsError::RecordOverflow)?,
        );
      }
      let take = (RECORD_PLAIN_MAX - stage_len).min(rest.len()).min(left);
      // SAFETY: the stage block has `stage_len + take <= RECORD_PLAIN_MAX`
      // writable bytes and `rest` does not overlap it.
      unsafe {
        let rent = stage.as_mut().expect("the stage block was just rented");
        copy_nonoverlapping(rest.as_ptr(), rent.as_mut_ptr().add(stage_len), take);
      }
      stage_len += take;
      off += take;
      left -= take;
      if stage_len < RECORD_PLAIN_MAX {
        continue;
      }
      // SAFETY: exactly the first `stage_len` bytes were initialized above.
      let pending = unsafe {
        from_raw_parts(
          stage
            .as_ref()
            .expect("a filled stage keeps its block")
            .as_ptr(),
          stage_len,
        )
      };
      if !batch.seal(traffic, pending)? {
        stage_len = 0;
        break 'entry;
      }
      stage_len = 0;
    }
  }
  if stage_len > 0 {
    // SAFETY: exactly the first `stage_len` bytes were initialized above.
    let pending = unsafe {
      from_raw_parts(
        stage
          .as_ref()
          .expect("a filled stage keeps its block")
          .as_ptr(),
        stage_len,
      )
    };
    let _ = batch.seal(traffic, pending)?;
  }
  Ok(batch.finish())
}

/// Re-seals `src` in a fresh block of the size rustls asked for.
///
/// Only valid when no earlier record of the current batch was sealed, because a
/// fresh block restarts at offset zero. The returned block is trimmed to the
/// sealed length.
fn reseal<Data>(
  traffic: &mut WriteTraffic<'_, Data>,
  src: &[u8],
  pool: &BufPool,
  required: usize,
) -> Result<PooledBuf> {
  let mut buf = pool.alloc_for(required).ok_or(TlsError::RecordOverflow)?;
  let cnt = traffic
    .encrypt(src, open_out_at(&mut buf, 0, required))
    .map_err(encrypt_err)?;
  buf.truncate(cnt);
  Ok(buf)
}

/// Queues a close notification into one pool block.
pub(super) fn close<Data>(traffic: &mut WriteTraffic<'_, Data>, pool: &BufPool) -> Result<Step> {
  let buf = pool.alloc(HANDSHAKE_BLOCK);
  let cap = buf.cap();
  let buf = fill_grow(pool, buf, cap, |out| {
    traffic.queue_close_notify(out).map_err(grow_encrypt)
  })?;
  if buf.is_empty() {
    Ok(Step::Open)
  } else {
    Ok(Step::Control(buf))
  }
}

/// Encodes one pending handshake record into a pool block.
pub(super) fn encode_record<Data>(
  encode: &mut EncodeTlsData<'_, Data>,
  pool: &BufPool,
) -> Result<PooledBuf> {
  let buf = pool.alloc(HANDSHAKE_BLOCK);
  let cap = buf.cap();
  fill_grow(pool, buf, cap, |out| {
    encode.encode(out).map_err(grow_encode)
  })
}

/// Fills an output block, growing it once to the size rustls requested.
///
/// `fill` returns `Err(Some(required))` when rustls needs a larger block and
/// `Err(None)` for a failure a retry cannot fix. The returned block is trimmed
/// to the encoded length.
fn fill_grow(
  pool: &BufPool,
  mut buf: PooledBuf,
  window: usize,
  mut fill: impl FnMut(&mut [u8]) -> CoreResult<usize, Option<usize>>,
) -> Result<PooledBuf> {
  match fill(open_out_at(&mut buf, 0, window)) {
    Ok(cnt) => Ok(finish(buf, cnt)),
    Err(Some(required)) => {
      drop(buf);
      let mut next = pool.alloc_for(required).ok_or(TlsError::RecordOverflow)?;
      let cnt = fill(open_out_at(&mut next, 0, required)).map_err(|err| match err {
        Some(_) => TlsError::RecordOverflow,
        None => TlsError::UnexpectedState,
      })?;
      Ok(finish(next, cnt))
    }
    Err(None) => Err(TlsError::UnexpectedState),
  }
}

/// Required size of a growable encryption failure, or `None` when a retry
/// cannot fix it.
fn grow_encrypt(err: EncryptError) -> Option<usize> {
  match err {
    EncryptError::InsufficientSize(missing) => Some(missing.required_size),
    EncryptError::EncryptExhausted => None,
  }
}

/// Required size of a growable encoding failure, or `None` when a retry cannot
/// fix it.
fn grow_encode(err: EncodeError) -> Option<usize> {
  match err {
    EncodeError::InsufficientSize(missing) => Some(missing.required_size),
    EncodeError::AlreadyEncoded => None,
  }
}

/// Exposes `offset..offset + need` of `buf` as an initialized output slice.
///
/// Defers to [`PooledBuf::open_mut`], so clean pooled blocks avoid zero-filling
/// before encryption while still tracking any caller that used `as_uninit_mut`.
#[inline]
fn open_out_at(buf: &mut PooledBuf, offset: usize, need: usize) -> &mut [u8] {
  buf.open_mut(offset, need)
}

/// Hides the bytes past the encoded prefix.
fn finish(mut buf: PooledBuf, cnt: usize) -> PooledBuf {
  buf.truncate(cnt);
  buf
}

/// Maps an encryption failure to the crate vocabulary.
fn encrypt_err(err: EncryptError) -> TlsError {
  match err {
    EncryptError::InsufficientSize(_) => TlsError::RecordOverflow,
    EncryptError::EncryptExhausted => TlsError::UnexpectedState,
  }
}
