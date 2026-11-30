//! Typed errors for every crypto failure. No raw strings cross this crate.

/// Every way a crypto operation can fail.
#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    /// A base64 public key did not decode.
    #[error("invalid {0} public key")]
    BadKey(&'static str),

    /// The signed prekey's signature does not verify against the bundle's
    /// signing key.
    #[error("the signed prekey signature does not verify")]
    BadSignature,

    /// A ciphertext frame did not decode.
    #[error("the ciphertext frame did not decode")]
    BadCiphertext,

    /// Session setup failed: bad keys, mismatched identity or exhausted
    /// prekeys.
    #[error("could not set up the session")]
    SessionSetup,

    /// The identity has no signed prekey to publish.
    #[error("no signed prekey is available")]
    NoSignedPreKey,

    /// Encryption failed.
    #[error("could not encrypt the message")]
    Encrypt,

    /// Decryption failed. The UI offers "couldn't decrypt, ask them to
    /// resend" plus a session reset.
    #[error("could not decrypt the message")]
    Decrypt,

    /// A normal message arrived where a prekey message was expected.
    #[error("expected a prekey message")]
    ExpectedPreKey,

    /// An encrypted pickle did not open: wrong key or corrupt data.
    #[error("the stored key material did not open")]
    Pickle,

    /// A recovery phrase is not 12 known words with a good checksum.
    #[error("that is not a valid recovery phrase")]
    Phrase,
}
