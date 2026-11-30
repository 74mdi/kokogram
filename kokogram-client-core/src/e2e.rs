//! End-to-end encryption glue: what goes inside an envelope, and sealing and opening it per device.
//! Pure and synchronous. The caller does the network (device lists, bundles) and passes keys in.
use crate::cache::Cache;
use kokogram_crypto::{ChatSession, CryptoError, DeviceIdentity, PublicBundle, WireMessage};
use kokogram_protocol::OutEnvelope;
use serde::{Deserialize, Serialize};

/// Names a message by its author and the client id they gave it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ref {
    pub author: String,
    pub id: String,
}

/// What a sealed envelope carries. The server never sees any of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Payload {
    Msg {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply: Option<Ref>,
        /// Seconds since the epoch on the sender's clock.
        ts: i64,
    },
    /// Replaces the text of the sender's own message `target`.
    Edit { target: String, text: String, ts: i64 },
    Delete { target: String },
    /// Sent to your own devices: this chat is read up to `upto`.
    Read { upto: Ref },
    /// A kind this version does not know, such as the web client's profile picture. Dropped quietly.
    #[serde(other)]
    Ignored,
}

#[derive(Debug)]
pub enum E2eError {
    /// The peer device now holds a different identity than the one we pinned.
    KeyChanged(String),
    /// No session yet: fetch this device's bundle and try again.
    NeedBundle,
    /// No session and a prekey is not enough to know who this is: look up their identity key.
    NeedIdentity,
    /// The ciphertext was malformed, replayed or for another session.
    Crypto,
}

impl From<CryptoError> for E2eError {
    fn from(_: CryptoError) -> Self {
        E2eError::Crypto
    }
}

fn pin(cache: &Cache, user: &str, device: i64, identity: &str) -> Result<(), E2eError> {
    match cache.pin_get(user, device) {
        Some(p) if p != identity => Err(E2eError::KeyChanged(user.to_string())),
        Some(_) => Ok(()),
        None => {
            cache.pin_put(user, device, identity);
            Ok(())
        }
    }
}

fn load(cache: &Cache, key: &[u8; 32], user: &str, device: i64) -> Option<ChatSession> {
    let (identity, pickle) = cache.session_get(user, device)?;
    ChatSession::from_encrypted(&pickle, key, &identity).ok()
}

pub fn has_session(cache: &Cache, user: &str, device: i64) -> bool {
    cache.session_get(user, device).is_some()
}

fn save(cache: &Cache, key: &[u8; 32], user: &str, device: i64, s: &ChatSession) {
    cache.session_put(user, device, s.their_identity(), &s.to_encrypted(key));
}

/// Seals `plaintext` for one device. `identity` is the identity key the server lists for it. With no
/// session yet, `bundle` must hold that device's bundle.
pub fn seal(cache: &Cache, key: &[u8; 32], me: &DeviceIdentity, user: &str, device: i64, identity: &str, bundle: Option<&PublicBundle>, plaintext: &[u8]) -> Result<OutEnvelope, E2eError> {
    pin(cache, user, device, identity)?;
    let mut session = match load(cache, key, user, device) {
        Some(s) if s.their_identity() == identity => s,
        _ => {
            let b = bundle.ok_or(E2eError::NeedBundle)?;
            if b.identity_key != identity {
                return Err(E2eError::KeyChanged(user.to_string()));
            }
            me.create_outbound(b)?
        }
    };
    let wire = session.encrypt(plaintext)?;
    save(cache, key, user, device, &session);
    Ok(OutEnvelope { device_id: device, prekey: wire.prekey, body: wire.body })
}

/// Opens an envelope from `user`'s `device`. Returns `NeedIdentity` when a prekey frame starts a session
/// and the caller must say which identity key that device holds.
pub fn open(cache: &Cache, key: &[u8; 32], me: &mut DeviceIdentity, user: &str, device: i64, identity: Option<&str>, wire: &WireMessage) -> Result<Vec<u8>, E2eError> {
    if let Some(mut s) = load(cache, key, user, device) {
        pin(cache, user, device, s.their_identity())?;
        match s.decrypt(wire) {
            Ok(p) => {
                save(cache, key, user, device, &s);
                return Ok(p);
            }
            Err(e) if !wire.prekey => return Err(e.into()),
            // A prekey frame our session cannot read starts a new session: the peer reset.
            Err(_) => {}
        }
    }
    if !wire.prekey {
        return Err(CryptoError::Decrypt.into());
    }
    let identity = identity.ok_or(E2eError::NeedIdentity)?;
    pin(cache, user, device, identity)?;
    let (session, plain) = me.create_inbound(identity, wire)?;
    save(cache, key, user, device, &session);
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kokogram_crypto::PublicBundle;

    /// The web client sends pictures as an extra `image` field. Other clients do not draw them yet, but must still show the text.
    #[test]
    fn a_message_with_a_picture_still_reads_as_text() {
        let json = br#"{"kind":"msg","id":"c1","text":"[image]","image":{"mime":"image/png","data":"AAAA","w":1,"h":1},"ts":5}"#;
        match serde_json::from_slice::<Payload>(json).unwrap() {
            Payload::Msg { id, text, reply, ts } => assert_eq!((id.as_str(), text.as_str(), reply, ts), ("c1", "[image]", None, 5)),
            other => panic!("wrong payload {other:?}"),
        }
    }

    #[test]
    fn a_kind_this_version_does_not_know_is_ignored_not_a_decrypt_failure() {
        let json = br#"{"kind":"avatar","image":{"mime":"image/webp","data":"AAAA","w":128,"h":128},"ts":5}"#;
        assert_eq!(serde_json::from_slice::<Payload>(json).unwrap(), Payload::Ignored);
    }

    struct Side {
        cache: Cache,
        id: DeviceIdentity,
        key: [u8; 32],
    }

    fn side(k: u8) -> Side {
        Side { cache: Cache::open(":memory:").unwrap(), id: DeviceIdentity::new(), key: [k; 32] }
    }

    fn bundle_of(s: &mut Side) -> PublicBundle {
        let b = s.id.upload_bundle().unwrap();
        s.id.mark_published();
        PublicBundle { identity_key: b.identity_key, signing_key: b.signing_key, signed_prekey: b.signed_prekey, one_time_prekey: b.one_time_prekeys.into_iter().next() }
    }

    fn wire(e: &OutEnvelope) -> WireMessage {
        WireMessage { prekey: e.prekey, body: e.body.clone() }
    }

    #[test]
    fn payloads_roundtrip_and_have_stable_names() {
        let p = Payload::Msg { id: "c1".into(), text: "hi".into(), reply: Some(Ref { author: "bob".into(), id: "c0".into() }), ts: 5 };
        let j = serde_json::to_string(&p).unwrap();
        assert_eq!(j, r#"{"kind":"msg","id":"c1","text":"hi","reply":{"author":"bob","id":"c0"},"ts":5}"#);
        assert_eq!(serde_json::from_str::<Payload>(&j).unwrap(), p);
        let no_reply = serde_json::to_string(&Payload::Delete { target: "c1".into() }).unwrap();
        assert_eq!(no_reply, r#"{"kind":"delete","target":"c1"}"#);
        assert_eq!(serde_json::from_str::<Payload>(r#"{"kind":"nope"}"#).unwrap(), Payload::Ignored);
        assert!(serde_json::from_str::<Payload>(r#"{"text":"no kind"}"#).is_err());
    }

    #[test]
    fn two_devices_talk_in_both_directions() {
        let (mut a, mut b) = (side(1), side(2));
        let bb = bundle_of(&mut b);
        let (a_idk, b_idk) = (a.id.public_keys().0, bb.identity_key.clone());

        assert!(matches!(seal(&a.cache, &a.key, &a.id, "bob", 7, &b_idk, None, b"x"), Err(E2eError::NeedBundle)));
        let first = seal(&a.cache, &a.key, &a.id, "bob", 7, &b_idk, Some(&bb), b"hello bob").unwrap();
        assert!(first.prekey && first.device_id == 7);

        assert!(matches!(open(&b.cache, &b.key, &mut b.id, "alice", 3, None, &wire(&first)), Err(E2eError::NeedIdentity)));
        let plain = open(&b.cache, &b.key, &mut b.id, "alice", 3, Some(&a_idk), &wire(&first)).unwrap();
        assert_eq!(plain, b"hello bob");

        let reply = seal(&b.cache, &b.key, &b.id, "alice", 3, &a_idk, None, b"hi alice").unwrap();
        assert_eq!(open(&a.cache, &a.key, &mut a.id, "bob", 7, None, &wire(&reply)).unwrap(), b"hi alice");

        // Once both sides have spoken, frames are plain ratchet messages and need no lookups.
        let next = seal(&a.cache, &a.key, &a.id, "bob", 7, &b_idk, None, b"again").unwrap();
        assert!(!next.prekey);
        assert_eq!(open(&b.cache, &b.key, &mut b.id, "alice", 3, None, &wire(&next)).unwrap(), b"again");
    }

    #[test]
    fn a_replayed_frame_does_not_decrypt_twice() {
        let (mut a, mut b) = (side(1), side(2));
        let bb = bundle_of(&mut b);
        let a_idk = a.id.public_keys().0;
        let first = seal(&a.cache, &a.key, &a.id, "bob", 7, &bb.identity_key, Some(&bb), b"one").unwrap();
        open(&b.cache, &b.key, &mut b.id, "alice", 3, Some(&a_idk), &wire(&first)).unwrap();
        let reply = seal(&b.cache, &b.key, &b.id, "alice", 3, &a_idk, None, b"r").unwrap();
        open(&a.cache, &a.key, &mut a.id, "bob", 7, None, &wire(&reply)).unwrap();
        let second = seal(&a.cache, &a.key, &a.id, "bob", 7, &bb.identity_key, None, b"two").unwrap();
        open(&b.cache, &b.key, &mut b.id, "alice", 3, None, &wire(&second)).unwrap();
        assert!(matches!(open(&b.cache, &b.key, &mut b.id, "alice", 3, None, &wire(&second)), Err(E2eError::Crypto)));
    }

    #[test]
    fn a_changed_identity_is_refused_both_ways() {
        let (mut a, mut b) = (side(1), side(2));
        let bb = bundle_of(&mut b);
        seal(&a.cache, &a.key, &a.id, "bob", 7, &bb.identity_key, Some(&bb), b"x").unwrap();

        let mut impostor = side(3);
        let ib = bundle_of(&mut impostor);
        match seal(&a.cache, &a.key, &a.id, "bob", 7, &ib.identity_key, Some(&ib), b"y") {
            Err(E2eError::KeyChanged(u)) => assert_eq!(u, "bob"),
            _ => panic!("sealing to a new identity must fail"),
        }
        // A bundle whose identity differs from the listed one is the same attack from another angle.
        a.cache.forget_peer("bob");
        assert!(matches!(seal(&a.cache, &a.key, &a.id, "bob", 7, &bb.identity_key, Some(&ib), b"z"), Err(E2eError::KeyChanged(_))));

        // Receiving: a prekey frame from a device whose identity changed is refused too.
        let first = seal(&b.cache, &b.key, &b.id, "alice", 3, &a.id.public_keys().0, Some(&bundle_of(&mut a)), b"hi").unwrap();
        let other_idk = impostor.id.public_keys().0;
        open(&a.cache, &a.key, &mut a.id, "bob", 7, Some(&bb.identity_key), &wire(&first)).unwrap();
        assert!(matches!(open(&a.cache, &a.key, &mut a.id, "bob", 7, Some(&other_idk), &wire(&first)), Err(E2eError::KeyChanged(_))));
    }

    #[test]
    fn after_forgetting_a_peer_the_new_identity_is_accepted() {
        let (a, mut b) = (side(1), side(2));
        let bb = bundle_of(&mut b);
        seal(&a.cache, &a.key, &a.id, "bob", 7, &bb.identity_key, Some(&bb), b"x").unwrap();
        let mut fresh = side(4);
        let fb = bundle_of(&mut fresh);
        a.cache.forget_peer("bob");
        let e = seal(&a.cache, &a.key, &a.id, "bob", 7, &fb.identity_key, Some(&fb), b"x").unwrap();
        assert!(e.prekey);
        let a_idk = a.id.public_keys().0;
        assert_eq!(open(&fresh.cache, &fresh.key, &mut fresh.id, "alice", 3, Some(&a_idk), &wire(&e)).unwrap(), b"x");
    }
}
