//! The queue seal: how a message that is waiting to be sent is written to disk.
//!
//! A queued message is the one piece of text a client has to keep after it has been typed, so it is stored sealed
//! rather than in the clear: the words live in the clear only for as long as it takes to send them. The construction is
//! in this crate, in one place, because two clients write this format: the desktop, Android and iOS apps through
//! `kokogram-client-core`, and the browser through the wasm build of this crate. A row written by one has to open in the
//! other, so there is one derivation, one cipher, one nonce length and one prefix, and the tests below pin the values a
//! shipped build produced.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::ChaCha20Poly1305;

/// Every sealed row starts with this, so a reader can tell a sealed payload from one an older build left in the clear.
pub const PREFIX: &str = "enc:v1:";

/// The nonce length the format was written with. It is part of the format: a sealed row's first twelve bytes after the
/// prefix are the nonce.
pub const NONCE_LEN: usize = 12;

/// The subkey the queue is sealed under, derived from the device's storage key so the two are never the same key twice.
pub fn payload_key(storage_key: &[u8; 32]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"kokogram outbox payload v1");
    h.update(storage_key);
    h.finalize().into()
}

/// Seals one queued payload, or returns `None` if the cipher refused it.
///
/// The nonce is the caller's because the browser has no operating-system randomness inside the wasm build and takes it
/// from the page's own generator; the native clients take theirs from the operating system. Either way it must never
/// repeat under one key, and an all-zero nonce is refused here, which is what a caller that forgot to fill it in passes.
pub fn seal(key: &[u8; 32], nonce: &[u8; NONCE_LEN], plain: &str) -> Option<String> {
    use base64::Engine as _;
    if nonce.iter().all(|b| *b == 0) {
        return None;
    }
    let cipher = ChaCha20Poly1305::new(key.into());
    let ct = cipher.encrypt(nonce.into(), plain.as_bytes()).ok()?;
    let mut all = Vec::with_capacity(NONCE_LEN + ct.len());
    all.extend_from_slice(nonce);
    all.extend_from_slice(&ct);
    Some(format!("{PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(all)))
}

/// Why a stored row could not be read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    /// The row carries the prefix but is not a sealed row: not base64, or too short to hold a nonce and a tag.
    #[error("the sealed row is not in the format this build writes")]
    Malformed,
    /// The row is sealed, but not under this key. Another device's key, or a database restored without its key.
    #[error("the row is sealed under another key")]
    WrongKey,
}

/// Reads one stored payload back.
///
/// A row without the prefix was written by a build that stored the text in the clear; it comes back as it is, which is
/// what keeps a queue written before sealing existed sendable after the change.
pub fn open(key: &[u8; 32], stored: &str) -> Result<String, OpenError> {
    use base64::Engine as _;
    let Some(b64) = stored.strip_prefix(PREFIX) else {
        return Ok(stored.to_string());
    };
    let all = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|_| OpenError::Malformed)?;
    if all.len() < NONCE_LEN + 1 {
        return Err(OpenError::Malformed);
    }
    let (nonce, ct) = all.split_at(NONCE_LEN);
    let cipher = ChaCha20Poly1305::new(key.into());
    let pt = cipher.decrypt(nonce.into(), ct).map_err(|_| OpenError::WrongKey)?;
    String::from_utf8(pt).map_err(|_| OpenError::Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values a build before this move produced, quoted from its output rather than from reading the code. The row
    /// was sealed from the words below under the subkey of a storage key of `[7u8; 32]`. A shipped build has queues
    /// sealed exactly this way, so this test is the move's condition: change the derivation, the cipher, the nonce
    /// length, the associated data or the format and it goes red.
    const STORAGE_KEY: [u8; 32] = [7u8; 32];
    const PAYLOAD_KEY_HEX: &str = "6e0e6c3b54ad5099e927d667206775bcac9a5fd7bbb69d1ddf38a8f609e0505c";
    const SEALED_ROW: &str = "enc:v1:8+CG3H0ufESe1cMm8VuXxX4QMN9fOwyWFGOZjQfzACXowy8cJ4TUSuEuFUkaPg==";
    const ROW_PLAINTEXT: &str = "the captured words";

    fn key() -> [u8; 32] {
        payload_key(&STORAGE_KEY)
    }

    #[test]
    fn the_subkey_derivation_is_the_one_shipped_builds_used() {
        let hex: String = key().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, PAYLOAD_KEY_HEX, "the derivation changed, so every queue sealed by a shipped build is unreadable");
    }

    #[test]
    fn a_row_sealed_by_the_build_before_the_move_still_opens() {
        assert_eq!(open(&key(), SEALED_ROW), Ok(ROW_PLAINTEXT.to_string()));
    }

    #[test]
    fn what_this_build_seals_it_reads_back() {
        let nonce = [9u8; NONCE_LEN];
        let sealed = seal(&key(), &nonce, "a message that has not gone out yet").unwrap();
        assert!(sealed.starts_with(PREFIX), "sealed rows carry the format prefix: {sealed}");
        assert_eq!(open(&key(), &sealed), Ok("a message that has not gone out yet".to_string()));
        // The nonce leads the row, so the format is the reader's to state and the writer's to follow.
        assert_eq!(sealed, seal(&key(), &nonce, "a message that has not gone out yet").unwrap(), "the same nonce and key produce the same row");
    }

    #[test]
    fn a_row_from_before_sealing_comes_back_as_it_is() {
        assert_eq!(open(&key(), "plain words from an older build"), Ok("plain words from an older build".to_string()));
    }

    #[test]
    fn another_key_does_not_open_the_row() {
        let mut other = key();
        other[0] ^= 1;
        assert_eq!(open(&other, SEALED_ROW), Err(OpenError::WrongKey));
    }

    #[test]
    fn a_broken_row_is_malformed_and_not_a_wrong_key() {
        assert_eq!(open(&key(), "enc:v1:not base64 at all!"), Err(OpenError::Malformed));
        assert_eq!(open(&key(), "enc:v1:AAAA"), Err(OpenError::Malformed));
    }

    #[test]
    fn a_zero_nonce_is_refused() {
        assert_eq!(seal(&key(), &[0u8; NONCE_LEN], "x"), None);
    }
}
