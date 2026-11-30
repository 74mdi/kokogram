//! Sender keys for small groups, over vodozemac's Megolm.
//!
//! Each member device keeps one [`GroupSender`] per group. It hands the sender's current session key to every
//! other member device through their normal pairwise sessions, then encrypts each group message once. A
//! [`GroupReceiver`] opens one sender's messages from the index its key was handed over at, so a member who joins
//! later cannot read what came before, and nobody who is removed can read what comes after a rotation (a new
//! sender with a new key).

use crate::CryptoError;
use vodozemac::megolm::{
    GroupSession, GroupSessionPickle, InboundGroupSession, InboundGroupSessionPickle, MegolmMessage, SessionConfig,
    SessionKey,
};

/// The sending half of a group for one device.
pub struct GroupSender {
    session: GroupSession,
}

impl GroupSender {
    /// A fresh sender with a new random key.
    pub fn new() -> Self {
        Self { session: GroupSession::new(SessionConfig::version_1()) }
    }

    /// The key a receiver needs, valid from this sender's current message index onward. Send it only over a
    /// pairwise encrypted session.
    pub fn session_key(&self) -> String {
        self.session.session_key().to_base64()
    }

    /// Names this sender's key. Receivers keep it with the key, so a rotated key is told apart from the old one.
    pub fn session_id(&self) -> String {
        self.session.session_id()
    }

    /// Encrypt one message for the whole group. Returns base64.
    pub fn encrypt(&mut self, plaintext: &[u8]) -> String {
        self.session.encrypt(plaintext).to_base64()
    }

    /// Encrypt the sender with a 32-byte key for storage.
    pub fn to_encrypted(&self, key: &[u8; 32]) -> String {
        self.session.pickle().encrypt(key)
    }

    /// Restore a sender from its encrypted pickle.
    pub fn from_encrypted(pickled: &str, key: &[u8; 32]) -> Result<Self, CryptoError> {
        let pickle = GroupSessionPickle::from_encrypted(pickled, key).map_err(|_| CryptoError::Pickle)?;
        Ok(Self { session: GroupSession::from_pickle(pickle) })
    }
}

impl Default for GroupSender {
    fn default() -> Self {
        Self::new()
    }
}

/// The receiving half: one other member device's messages in one group.
pub struct GroupReceiver {
    session: InboundGroupSession,
}

impl GroupReceiver {
    /// Start from a session key the sender handed over.
    pub fn from_session_key(key: &str) -> Result<Self, CryptoError> {
        let key = SessionKey::from_base64(key).map_err(|_| CryptoError::BadKey("megolm session"))?;
        Ok(Self { session: InboundGroupSession::new(&key, SessionConfig::version_1()) })
    }

    /// The sender key this receiver was started from.
    pub fn session_id(&self) -> String {
        self.session.session_id()
    }

    /// The first message index this receiver can open.
    pub fn first_known_index(&self) -> u32 {
        self.session.first_known_index()
    }

    /// Decrypt a group message. Returns the plaintext and its index. Messages may arrive out of order and may be
    /// opened again; a message before [`first_known_index`](Self::first_known_index) fails.
    pub fn decrypt(&mut self, body: &str) -> Result<(Vec<u8>, u32), CryptoError> {
        let msg = MegolmMessage::from_base64(body).map_err(|_| CryptoError::BadCiphertext)?;
        let out = self.session.decrypt(&msg).map_err(|_| CryptoError::Decrypt)?;
        Ok((out.plaintext, out.message_index))
    }

    /// Encrypt the receiver with a 32-byte key for storage.
    pub fn to_encrypted(&self, key: &[u8; 32]) -> String {
        self.session.pickle().encrypt(key)
    }

    /// Restore a receiver from its encrypted pickle.
    pub fn from_encrypted(pickled: &str, key: &[u8; 32]) -> Result<Self, CryptoError> {
        let pickle = InboundGroupSessionPickle::from_encrypted(pickled, key).map_err(|_| CryptoError::Pickle)?;
        Ok(Self { session: InboundGroupSession::from_pickle(pickle) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [7; 32];

    #[test]
    fn a_receiver_reads_what_the_sender_wrote() {
        let mut tx = GroupSender::new();
        let mut rx = GroupReceiver::from_session_key(&tx.session_key()).unwrap();
        assert_eq!(rx.session_id(), tx.session_id());
        let a = tx.encrypt(b"first");
        let b = tx.encrypt(b"second");
        assert_eq!(rx.decrypt(&a).unwrap(), (b"first".to_vec(), 0));
        assert_eq!(rx.decrypt(&b).unwrap(), (b"second".to_vec(), 1));
    }

    #[test]
    fn messages_can_arrive_out_of_order_and_twice() {
        let mut tx = GroupSender::new();
        let mut rx = GroupReceiver::from_session_key(&tx.session_key()).unwrap();
        let msgs: Vec<String> = (0..5).map(|i| tx.encrypt(format!("m{i}").as_bytes())).collect();
        assert_eq!(rx.decrypt(&msgs[4]).unwrap().0, b"m4");
        assert_eq!(rx.decrypt(&msgs[1]).unwrap().0, b"m1");
        assert_eq!(rx.decrypt(&msgs[1]).unwrap().0, b"m1");
        assert_eq!(rx.decrypt(&msgs[0]).unwrap().0, b"m0");
    }

    #[test]
    fn a_member_who_joins_later_cannot_read_earlier_messages() {
        let mut tx = GroupSender::new();
        let early = tx.encrypt(b"before you came");
        let mut late = GroupReceiver::from_session_key(&tx.session_key()).unwrap();
        assert_eq!(late.first_known_index(), 1);
        assert!(matches!(late.decrypt(&early), Err(CryptoError::Decrypt)));
        let after = tx.encrypt(b"welcome");
        assert_eq!(late.decrypt(&after).unwrap().0, b"welcome");
    }

    #[test]
    fn a_rotated_sender_locks_out_the_old_receiver() {
        let mut old = GroupSender::new();
        let mut removed = GroupReceiver::from_session_key(&old.session_key()).unwrap();
        assert_eq!(removed.decrypt(&old.encrypt(b"hello")).unwrap().0, b"hello");
        let mut rotated = GroupSender::new();
        assert_ne!(rotated.session_id(), old.session_id());
        assert!(matches!(removed.decrypt(&rotated.encrypt(b"secret")), Err(CryptoError::Decrypt)));
    }

    #[test]
    fn a_receiver_of_another_sender_cannot_read_and_tampering_fails() {
        let mut tx = GroupSender::new();
        let other = GroupSender::new();
        let mut rx = GroupReceiver::from_session_key(&other.session_key()).unwrap();
        let body = tx.encrypt(b"not for you");
        assert!(matches!(rx.decrypt(&body), Err(CryptoError::Decrypt)));
        let mut mine = GroupReceiver::from_session_key(&tx.session_key()).unwrap();
        let mut bytes = body.into_bytes();
        let i = bytes.len() / 2;
        bytes[i] = if bytes[i] == b'A' { b'B' } else { b'A' };
        assert!(mine.decrypt(&String::from_utf8(bytes).unwrap()).is_err());
        assert!(matches!(mine.decrypt("not base64 !"), Err(CryptoError::BadCiphertext)));
        assert!(matches!(GroupReceiver::from_session_key("nope"), Err(CryptoError::BadKey(_))));
    }

    #[test]
    fn both_halves_survive_being_stored() {
        let mut tx = GroupSender::new();
        let mut rx = GroupReceiver::from_session_key(&tx.session_key()).unwrap();
        tx.encrypt(b"one");
        let mut tx = GroupSender::from_encrypted(&tx.to_encrypted(&KEY), &KEY).unwrap();
        let mut rx2 = GroupReceiver::from_encrypted(&rx.to_encrypted(&KEY), &KEY).unwrap();
        let m = tx.encrypt(b"two");
        assert_eq!(rx2.decrypt(&m).unwrap(), (b"two".to_vec(), 1));
        assert_eq!(rx.decrypt(&m).unwrap().0, b"two");
        assert!(GroupSender::from_encrypted(&tx.to_encrypted(&KEY), &[8; 32]).is_err());
    }
}
