//! The browser face of this crate: the same identity and session types, exported with wasm-bindgen.
//! Structured values cross the boundary as JSON strings and binary values as `Uint8Array`, so the
//! JavaScript side stays a thin shell around the Rust that is tested natively.
use crate::{ChatSession, DeviceIdentity, GroupReceiver as Receiver, GroupSender as Sender, PublicBundle, WireMessage};
use wasm_bindgen::prelude::*;

fn key32(key: &[u8]) -> Result<[u8; 32], JsError> {
    key.try_into().map_err(|_| JsError::new("the sealing key must be 32 bytes"))
}

fn json<T: serde::Serialize>(v: &T) -> Result<String, JsError> {
    serde_json::to_string(v).map_err(|e| JsError::new(&e.to_string()))
}

/// One device's identity. Keep its encrypted pickle in IndexedDB.
#[wasm_bindgen]
pub struct Identity(DeviceIdentity);

#[wasm_bindgen]
impl Identity {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Identity {
        Identity(DeviceIdentity::new())
    }

    #[wasm_bindgen(js_name = fromEncrypted)]
    pub fn from_encrypted(pickle: &str, key: &[u8]) -> Result<Identity, JsError> {
        DeviceIdentity::from_encrypted(pickle, &key32(key)?).map(Identity).map_err(|e| JsError::new(&e.to_string()))
    }

    #[wasm_bindgen(js_name = toEncrypted)]
    pub fn to_encrypted(&self, key: &[u8]) -> Result<String, JsError> {
        Ok(self.0.to_encrypted(&key32(key)?))
    }

    /// The Curve25519 identity key, base64.
    #[wasm_bindgen(js_name = identityKey)]
    pub fn identity_key(&self) -> String {
        self.0.public_keys().0
    }

    /// The bundle to PUT to /api/keys/bundle, as JSON. Call `markPublished` once the server took it.
    #[wasm_bindgen(js_name = uploadBundle)]
    pub fn upload_bundle(&mut self) -> Result<String, JsError> {
        let b = self.0.upload_bundle().map_err(|e| JsError::new(&e.to_string()))?;
        json(&b)
    }

    #[wasm_bindgen(js_name = markPublished)]
    pub fn mark_published(&mut self) {
        self.0.mark_published();
    }

    /// Opens a session to a device from the bundle JSON the server returned for it.
    #[wasm_bindgen(js_name = createOutbound)]
    pub fn create_outbound(&self, bundle: &str) -> Result<Session, JsError> {
        let b: PublicBundle = serde_json::from_str(bundle).map_err(|e| JsError::new(&e.to_string()))?;
        self.0.create_outbound(&b).map(Session).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Opens a session from a prekey frame. Returns the session and the plaintext.
    #[wasm_bindgen(js_name = createInbound)]
    pub fn create_inbound(&mut self, their_identity: &str, prekey: bool, body: &str) -> Result<Opened, JsError> {
        let (s, plain) = self.0.create_inbound(their_identity, &WireMessage { prekey, body: body.to_string() }).map_err(|e| JsError::new(&e.to_string()))?;
        Ok(Opened { session: Some(Session(s)), plaintext: plain })
    }
}

impl Default for Identity {
    fn default() -> Self {
        Self::new()
    }
}

/// A new session and the first message it carried.
#[wasm_bindgen]
pub struct Opened {
    session: Option<Session>,
    plaintext: Vec<u8>,
}

#[wasm_bindgen]
impl Opened {
    /// Takes the session out. Call it once.
    #[wasm_bindgen(js_name = takeSession)]
    pub fn take_session(&mut self) -> Result<Session, JsError> {
        self.session.take().ok_or_else(|| JsError::new("session already taken"))
    }

    #[wasm_bindgen(getter)]
    pub fn plaintext(&self) -> Vec<u8> {
        self.plaintext.clone()
    }
}

/// A Double Ratchet session with one peer device.
#[wasm_bindgen]
pub struct Session(ChatSession);

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(js_name = fromEncrypted)]
    pub fn from_encrypted(pickle: &str, key: &[u8], their_identity: &str) -> Result<Session, JsError> {
        ChatSession::from_encrypted(pickle, &key32(key)?, their_identity).map(Session).map_err(|e| JsError::new(&e.to_string()))
    }

    #[wasm_bindgen(js_name = toEncrypted)]
    pub fn to_encrypted(&self, key: &[u8]) -> Result<String, JsError> {
        Ok(self.0.to_encrypted(&key32(key)?))
    }

    #[wasm_bindgen(js_name = theirIdentity)]
    pub fn their_identity(&self) -> String {
        self.0.their_identity().to_string()
    }

    /// The sealed frame as JSON: `{"prekey": bool, "body": "base64"}`.
    pub fn encrypt(&mut self, plaintext: &[u8]) -> Result<String, JsError> {
        let w = self.0.encrypt(plaintext).map_err(|e| JsError::new(&e.to_string()))?;
        json(&w)
    }

    pub fn decrypt(&mut self, prekey: bool, body: &str) -> Result<Vec<u8>, JsError> {
        self.0.decrypt(&WireMessage { prekey, body: body.to_string() }).map_err(|e| JsError::new(&e.to_string()))
    }
}

/// The 60-digit safety number for two identity keys.
#[wasm_bindgen(js_name = safetyNumber)]
pub fn safety_number(a: &str, b: &str) -> String {
    crate::safety_number(a, b)
}

/// The sending half of a group for this device. Keep its encrypted pickle in IndexedDB.
#[wasm_bindgen]
pub struct GroupSender(Sender);

#[wasm_bindgen]
impl GroupSender {
    #[wasm_bindgen(constructor)]
    pub fn new() -> GroupSender {
        GroupSender(Sender::new())
    }

    #[wasm_bindgen(js_name = fromEncrypted)]
    pub fn from_encrypted(pickle: &str, key: &[u8]) -> Result<GroupSender, JsError> {
        Sender::from_encrypted(pickle, &key32(key)?).map(GroupSender).map_err(|e| JsError::new(&e.to_string()))
    }

    #[wasm_bindgen(js_name = toEncrypted)]
    pub fn to_encrypted(&self, key: &[u8]) -> Result<String, JsError> {
        Ok(self.0.to_encrypted(&key32(key)?))
    }

    /// The key a receiver starts from, valid from the current message index. Send it only over a pairwise session.
    #[wasm_bindgen(js_name = sessionKey)]
    pub fn session_key(&self) -> String {
        self.0.session_key()
    }

    #[wasm_bindgen(js_name = sessionId)]
    pub fn session_id(&self) -> String {
        self.0.session_id()
    }

    pub fn encrypt(&mut self, plaintext: &[u8]) -> String {
        self.0.encrypt(plaintext)
    }
}

impl Default for GroupSender {
    fn default() -> Self {
        Self::new()
    }
}

/// One other member device's messages in one group.
#[wasm_bindgen]
pub struct GroupReceiver(Receiver);

#[wasm_bindgen]
impl GroupReceiver {
    #[wasm_bindgen(js_name = fromSessionKey)]
    pub fn from_session_key(key: &str) -> Result<GroupReceiver, JsError> {
        Receiver::from_session_key(key).map(GroupReceiver).map_err(|e| JsError::new(&e.to_string()))
    }

    #[wasm_bindgen(js_name = fromEncrypted)]
    pub fn from_encrypted(pickle: &str, key: &[u8]) -> Result<GroupReceiver, JsError> {
        Receiver::from_encrypted(pickle, &key32(key)?).map(GroupReceiver).map_err(|e| JsError::new(&e.to_string()))
    }

    #[wasm_bindgen(js_name = toEncrypted)]
    pub fn to_encrypted(&self, key: &[u8]) -> Result<String, JsError> {
        Ok(self.0.to_encrypted(&key32(key)?))
    }

    #[wasm_bindgen(js_name = sessionId)]
    pub fn session_id(&self) -> String {
        self.0.session_id()
    }

    /// Decrypts one group message and returns its plaintext. A message from before this receiver's key fails.
    pub fn decrypt(&mut self, body: &str) -> Result<Vec<u8>, JsError> {
        self.0.decrypt(body).map(|(plain, _)| plain).map_err(|e| JsError::new(&e.to_string()))
    }
}

/// The 12 word recovery phrase for 16 random bytes drawn with `crypto.getRandomValues`.
#[wasm_bindgen(js_name = recoveryPhraseFromEntropy)]
pub fn recovery_phrase_from_entropy(entropy: &[u8]) -> Result<String, JsError> {
    let bytes: [u8; 16] = entropy.try_into().map_err(|_| JsError::new("the entropy must be 16 bytes"))?;
    Ok(crate::recovery::phrase_from_entropy(bytes))
}

/// The phrase in its canonical form, or an error when it is not 12 known words with a good checksum.
#[wasm_bindgen(js_name = normalizeRecoveryPhrase)]
pub fn normalize_recovery_phrase(phrase: &str) -> Result<String, JsError> {
    crate::recovery::normalize(phrase).map_err(|e| JsError::new(&e.to_string()))
}

/// What the server gets in place of the phrase.
#[wasm_bindgen(js_name = recoveryVerifier)]
pub fn recovery_verifier(phrase: &str) -> Result<String, JsError> {
    crate::recovery::verifier(phrase).map_err(|e| JsError::new(&e.to_string()))
}
