//! Kokogram's end-to-end encryption: identity keys, prekey bundles and
//! Double Ratchet sessions, all over the audited vodozemac crate.
//!
//! One device holds one [`DeviceIdentity`]. It publishes a key bundle per
//! device; a peer fetches the bundle, verifies the signed prekey and opens
//! a [`ChatSession`]. The server only ever sees opaque base64 ciphertext.
//!
//! The protocol is Olm's triple-DH handshake plus the Double Ratchet, the
//! same primitive family as the Signal protocol. docs/crypto.md has the
//! justification and the threat model.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vodozemac::olm::{
    Account, AccountPickle, OlmMessage, PreKeyMessage, Session, SessionConfig, SessionPickle,
};
use vodozemac::{Curve25519PublicKey, Ed25519PublicKey, Ed25519Signature};

mod error;
mod group;
pub mod recovery;
pub mod seal;
#[cfg(feature = "wasm")]
mod wasm;
pub use error::CryptoError;
pub use group::{GroupReceiver, GroupSender};

/// How many one-time prekeys a device uploads per batch, and the low-water
/// mark for replenishment.
pub const ONE_TIME_KEY_BATCH: usize = 50;

/// A one-time prekey, public half only.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreKey {
    pub id: u64,
    pub key: String,
}

/// The long-lived prekey, signed by the device's Ed25519 key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SignedPreKey {
    pub id: u64,
    pub key: String,
    pub signature: String,
}

/// What a device uploads to the server: everything a peer needs to start a
/// session, plus a fresh batch of one-time prekeys.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleUpload {
    pub identity_key: String,
    pub signing_key: String,
    pub signed_prekey: SignedPreKey,
    pub one_time_prekeys: Vec<PreKey>,
}

/// What the server hands a peer: one device's bundle with at most one
/// one-time prekey, which is claimed and deleted on the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicBundle {
    pub identity_key: String,
    pub signing_key: String,
    pub signed_prekey: SignedPreKey,
    pub one_time_prekey: Option<PreKey>,
}

/// A ciphertext frame on the wire. `prekey` frames also open the session on
/// the receiving device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WireMessage {
    pub prekey: bool,
    pub body: String,
}

fn curve_from_b64(s: &str) -> Result<Curve25519PublicKey, CryptoError> {
    Curve25519PublicKey::from_base64(s).map_err(|_| CryptoError::BadKey("curve25519"))
}

fn key_id_num(id: vodozemac::KeyId) -> u64 {
    // KeyId's string form is base64 of its counter. Its serde form is the counter itself.
    serde_json::to_value(id).ok().and_then(|v| v.as_u64()).unwrap_or(u64::MAX)
}

/// One device's cryptographic identity. Keep it in the OS keystore, pickled
/// and encrypted.
pub struct DeviceIdentity {
    account: Account,
}

impl DeviceIdentity {
    /// A brand new identity with no published keys yet.
    pub fn new() -> Self {
        Self {
            account: Account::new(),
        }
    }

    /// The public identity keys: (Curve25519, Ed25519), base64.
    pub fn public_keys(&self) -> (String, String) {
        let keys = self.account.identity_keys();
        (keys.curve25519.to_base64(), keys.ed25519.to_base64())
    }

    /// Build a bundle for upload: rotates the signed prekey when there is no
    /// unpublished one, tops up one-time prekeys, and signs the signed
    /// prekey. Call [`mark_published`](Self::mark_published) only after the
    /// server has accepted the upload.
    pub fn upload_bundle(&mut self) -> Result<BundleUpload, CryptoError> {
        if self.account.fallback_key().is_empty() {
            self.account.generate_fallback_key();
        }
        self.account.generate_one_time_keys(ONE_TIME_KEY_BATCH);

        let (identity_key, signing_key) = self.public_keys();
        let mut one_time_prekeys: Vec<PreKey> = self
            .account
            .one_time_keys()
            .into_iter()
            .map(|(id, key)| PreKey {
                id: key_id_num(id),
                key: key.to_base64(),
            })
            .collect();
        one_time_prekeys.sort_by_key(|k| k.id);

        let (fid, fkey) = self
            .account
            .fallback_key()
            .into_iter()
            .next()
            .map(|(id, k)| (key_id_num(id), k))
            .ok_or(CryptoError::NoSignedPreKey)?;
        let signature = self.account.sign(fkey.as_bytes()).to_base64();
        let signed_prekey = SignedPreKey {
            id: fid,
            key: fkey.to_base64(),
            signature,
        };

        Ok(BundleUpload {
            identity_key,
            signing_key,
            signed_prekey,
            one_time_prekeys,
        })
    }

    /// How many one-time prekeys are unpublished right now.
    pub fn unpublished_one_time_keys(&self) -> usize {
        self.account.one_time_keys().len()
    }

    /// Call once the server confirms it stored the bundle.
    pub fn mark_published(&mut self) {
        self.account.mark_keys_as_published();
    }

    /// Open a session to a peer device from its bundle. Verifies the signed
    /// prekey against the bundle's signing key first.
    pub fn create_outbound(&self, bundle: &PublicBundle) -> Result<ChatSession, CryptoError> {
        verify_bundle(bundle)?;
        let identity_key = curve_from_b64(&bundle.identity_key)?;
        let prekey = match &bundle.one_time_prekey {
            Some(k) => curve_from_b64(&k.key)?,
            None => curve_from_b64(&bundle.signed_prekey.key)?,
        };
        let session = self
            .account
            .create_outbound_session(SessionConfig::version_1(), identity_key, prekey)
            .map_err(|_| CryptoError::SessionSetup)?;
        Ok(ChatSession {
            session,
            their_identity: bundle.identity_key.clone(),
        })
    }

    /// Open a session from an incoming prekey message, consuming the
    /// one-time prekey it used. Returns the session and the plaintext.
    pub fn create_inbound(
        &mut self,
        their_identity: &str,
        msg: &WireMessage,
    ) -> Result<(ChatSession, Vec<u8>), CryptoError> {
        if !msg.prekey {
            return Err(CryptoError::ExpectedPreKey);
        }
        let pre = PreKeyMessage::from_base64(&msg.body).map_err(|_| CryptoError::BadCiphertext)?;
        let identity_key = curve_from_b64(their_identity)?;
        let result = self
            .account
            .create_inbound_session(SessionConfig::version_1(), identity_key, &pre)
            .map_err(|_| CryptoError::SessionSetup)?;
        Ok((
            ChatSession {
                session: result.session,
                their_identity: their_identity.to_string(),
            },
            result.plaintext,
        ))
    }

    /// Encrypt the identity with a 32-byte key for storage.
    pub fn to_encrypted(&self, key: &[u8; 32]) -> String {
        self.account.pickle().encrypt(key)
    }

    /// Restore an identity from its encrypted pickle.
    pub fn from_encrypted(pickled: &str, key: &[u8; 32]) -> Result<Self, CryptoError> {
        let pickle =
            AccountPickle::from_encrypted(pickled, key).map_err(|_| CryptoError::Pickle)?;
        Ok(Self {
            account: Account::from_pickle(pickle),
        })
    }
}

impl Default for DeviceIdentity {
    fn default() -> Self {
        Self::new()
    }
}

/// Verify a bundle's signed prekey against its signing key.
pub fn verify_bundle(bundle: &PublicBundle) -> Result<(), CryptoError> {
    let signing = Ed25519PublicKey::from_base64(&bundle.signing_key)
        .map_err(|_| CryptoError::BadKey("ed25519"))?;
    let key = curve_from_b64(&bundle.signed_prekey.key)?;
    let sig = Ed25519Signature::from_base64(&bundle.signed_prekey.signature)
        .map_err(|_| CryptoError::BadSignature)?;
    signing
        .verify(key.as_bytes(), &sig)
        .map_err(|_| CryptoError::BadSignature)
}

/// A live Double Ratchet session with one peer device.
pub struct ChatSession {
    session: Session,
    their_identity: String,
}

impl ChatSession {
    /// Encrypt plaintext. The first message on an outbound session is a
    /// prekey message; later ones are normal ratchet messages.
    pub fn encrypt(&mut self, plaintext: &[u8]) -> Result<WireMessage, CryptoError> {
        match self
            .session
            .encrypt(plaintext)
            .map_err(|_| CryptoError::Encrypt)?
        {
            OlmMessage::PreKey(m) => Ok(WireMessage {
                prekey: true,
                body: m.to_base64(),
            }),
            OlmMessage::Normal(m) => Ok(WireMessage {
                prekey: false,
                body: m.to_base64(),
            }),
        }
    }

    /// Decrypt a frame. Prekey frames that belong to this session (the peer
    /// keeps sending them until it hears back from us) decrypt here too; a
    /// frame for a session we don't have fails with [`CryptoError::Decrypt`]
    /// and belongs to [`DeviceIdentity::create_inbound`].
    pub fn decrypt(&mut self, msg: &WireMessage) -> Result<Vec<u8>, CryptoError> {
        let inner = if msg.prekey {
            let pre =
                PreKeyMessage::from_base64(&msg.body).map_err(|_| CryptoError::BadCiphertext)?;
            OlmMessage::PreKey(pre)
        } else {
            let m = vodozemac::olm::Message::from_base64(&msg.body)
                .map_err(|_| CryptoError::BadCiphertext)?;
            OlmMessage::Normal(m)
        };
        self.session
            .decrypt(&inner)
            .map_err(|_| CryptoError::Decrypt)
    }

    /// The peer device's Curve25519 identity key, base64.
    pub fn their_identity(&self) -> &str {
        &self.their_identity
    }

    /// A 60-digit safety number for the two devices, the same on both sides.
    pub fn safety_number(&self, own_identity: &str) -> String {
        safety_number(own_identity, &self.their_identity)
    }

    /// Encrypt the session with a 32-byte key for storage.
    pub fn to_encrypted(&self, key: &[u8; 32]) -> String {
        self.session.pickle().encrypt(key)
    }

    /// Restore a session from its encrypted pickle.
    pub fn from_encrypted(
        pickled: &str,
        key: &[u8; 32],
        their_identity: &str,
    ) -> Result<Self, CryptoError> {
        let pickle =
            SessionPickle::from_encrypted(pickled, key).map_err(|_| CryptoError::Pickle)?;
        Ok(Self {
            session: Session::from_pickle(pickle),
            their_identity: their_identity.to_string(),
        })
    }
}

/// The safety number for two identity keys, shown on both devices. The two
/// keys are hashed in sorted order so both sides compute the same digits,
/// then expanded into 12 groups of 5 digits.
pub fn safety_number(a: &str, b: &str) -> String {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let mut seed = Vec::with_capacity(lo.len() + hi.len() + 18);
    seed.extend_from_slice(b"kokogram-safety-v1");
    seed.extend_from_slice(lo.as_bytes());
    seed.extend_from_slice(hi.as_bytes());

    let mut digits = String::with_capacity(60);
    let mut counter = 0u64;
    while digits.len() < 60 {
        let mut h = Sha256::new();
        h.update(&seed);
        h.update(counter.to_le_bytes());
        let block: [u8; 32] = h.finalize().into();
        for chunk in block.chunks(4) {
            if digits.len() >= 60 {
                break;
            }
            let n = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) % 100_000;
            digits.push_str(&format!("{n:05}"));
        }
        counter += 1;
    }

    let mut out = String::with_capacity(71);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && i % 5 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}
