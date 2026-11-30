//! The recovery phrase: 12 words that stand in for the password when it is lost.
//!
//! The phrase is 128 random bits plus a 4 bit checksum, written with the 2048 word BIP-39 English list,
//! so a mistyped word is caught on the device before anything is sent. The server never sees the phrase.
//! It gets a verifier, a hash of the phrase under a fixed label, and keeps a slow hash of that.
//! The phrase only recovers access to the account. It holds no message keys, so history on a lost
//! device stays lost. docs/decisions.md has the reasoning.

use crate::CryptoError;
use sha2::{Digest, Sha256};

const WORDS: &str = include_str!("wordlist.txt");
const COUNT: usize = 12;
const LABEL: &[u8] = b"kokogram recovery v1\n";

fn list() -> Vec<&'static str> {
    WORDS.lines().collect()
}

/// The 12 word phrase for 16 bytes of entropy. Callers draw the bytes from the platform's random source.
pub fn phrase_from_entropy(entropy: [u8; 16]) -> String {
    let words = list();
    let check = Sha256::digest(entropy)[0] >> 4;
    let bit = |n: usize| -> u16 {
        match n {
            0..=127 => u16::from(entropy.get(n / 8).copied().unwrap_or(0) >> (7 - n % 8) & 1),
            _ => u16::from(check >> (131 - n) & 1),
        }
    };
    let all: Vec<u16> = (0..COUNT).map(|w| (0..11).fold(0, |acc, k| (acc << 1) | bit(w * 11 + k))).collect();
    all.iter().filter_map(|i| words.get(usize::from(*i)).copied()).collect::<Vec<_>>().join(" ")
}

/// The phrase in its one canonical form: lower case, single spaces. Fails on a wrong word count,
/// an unknown word or a bad checksum.
pub fn normalize(phrase: &str) -> Result<String, CryptoError> {
    let words = list();
    let given: Vec<String> = phrase.split_whitespace().map(str::to_lowercase).collect();
    if given.len() != COUNT {
        return Err(CryptoError::Phrase);
    }
    let mut bits: Vec<bool> = Vec::with_capacity(COUNT * 11);
    for w in &given {
        let i = words.iter().position(|x| x == w).ok_or(CryptoError::Phrase)?;
        bits.extend((0..11).map(|k| i >> (10 - k) & 1 == 1));
    }
    let mut entropy = [0u8; 16];
    for (n, b) in bits.iter().take(128).enumerate() {
        if let Some(byte) = entropy.get_mut(n / 8) {
            *byte |= u8::from(*b) << (7 - n % 8);
        }
    }
    let check = bits.iter().skip(128).fold(0u8, |acc, b| (acc << 1) | u8::from(*b));
    if Sha256::digest(entropy)[0] >> 4 != check {
        return Err(CryptoError::Phrase);
    }
    Ok(given.join(" "))
}

/// What the client sends the server in place of the phrase, as hex.
pub fn verifier(phrase: &str) -> Result<String, CryptoError> {
    let canon = normalize(phrase)?;
    let mut h = Sha256::new();
    h.update(LABEL);
    h.update(canon.as_bytes());
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bip39_test_vectors_match() {
        assert_eq!(
            phrase_from_entropy([0; 16]),
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
        );
        assert_eq!(phrase_from_entropy([0x7f; 16]), "legal winner thank year wave sausage worth useful legal winner thank yellow");
        assert_eq!(phrase_from_entropy([0xff; 16]), "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong");
    }

    #[test]
    fn a_phrase_survives_case_and_spacing() {
        let p = phrase_from_entropy([9; 16]);
        let messy = format!("  {}  ", p.to_uppercase().replace(' ', "   "));
        assert_eq!(normalize(&messy).ok(), Some(p.clone()));
        assert_eq!(verifier(&messy).ok(), verifier(&p).ok());
    }

    #[test]
    fn a_typo_or_a_short_phrase_is_refused() {
        let p = phrase_from_entropy([3; 16]);
        let mut w: Vec<&str> = p.split(' ').collect();
        w.swap(0, 1);
        assert!(normalize(&w.join(" ")).is_err(), "swapped words break the checksum");
        assert!(normalize(&w[..11].join(" ")).is_err());
        assert!(normalize(&p.replace("a", "q")).is_err());
    }

    #[test]
    fn different_phrases_have_different_verifiers() {
        assert_ne!(verifier(&phrase_from_entropy([1; 16])).ok(), verifier(&phrase_from_entropy([2; 16])).ok());
        assert_eq!(verifier(&phrase_from_entropy([1; 16])).map(|v| v.len()).ok(), Some(64));
    }
}
