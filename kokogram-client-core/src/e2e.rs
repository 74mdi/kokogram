//! End-to-end encryption glue: what goes inside an envelope, and sealing and opening it per device.
//! Pure and synchronous. The caller does the network (device lists, bundles) and passes keys in.
use crate::cache::Cache;
use kokogram_crypto::{ChatSession, CryptoError, DeviceIdentity, GroupReceiver, GroupSender, PublicBundle, WireMessage};
use kokogram_protocol::OutEnvelope;
use serde::{Deserialize, Serialize};

/// Names a message by its author and the client id they gave it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ref {
    pub author: String,
    pub id: String,
}

/// A picture as it travels: its bytes in base64, and its size in pixels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Image {
    pub mime: String,
    pub data: String,
    pub w: u32,
    pub h: u32,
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
        /// A picture sent with the message. Its `text` is the caption.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image: Option<Image>,
    },
    /// The sender's profile picture, or none to take it back.
    Avatar { image: Option<Image>, ts: i64 },
    /// The sender's display name, or none to clear it.
    Name {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        ts: i64,
    },
    /// Replaces the text of the sender's own message `target`.
    Edit { target: String, text: String, ts: i64 },
    Delete { target: String },
    /// Sent to your own devices: this chat is read up to `upto`.
    Read { upto: Ref },
    /// Sent to the other person's devices: the message at `upto` has been read.
    Receipt { upto: Ref },
    /// Sent over the pairwise session: the key to read this device's group messages from now on.
    GroupKey { session_id: String, session_key: String },
    /// A kind this version does not know. Dropped quietly.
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
    /// A group message arrived before the sender's key for it.
    NoGroupKey,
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
#[allow(clippy::too_many_arguments)] // one call per device, with every input named at the call site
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

/// Group message bodies start with this. Pairwise bodies are plain base64, which has no dot.
pub const GROUP_PREFIX: &str = "g1.";

fn group_sender(cache: &Cache, key: &[u8; 32], chat: i64) -> GroupSender {
    if let Some(s) = cache.group_out_get(chat).and_then(|p| GroupSender::from_encrypted(&p, key).ok()) {
        return s;
    }
    let s = GroupSender::new();
    cache.group_out_put(chat, &s.to_encrypted(key));
    s
}

/// What a group send needs before the message itself: the sending session's key, and the devices that
/// do not hold it yet. `targets` are all the devices that should read this group now. If a device that
/// held the key is no longer among them (a member left, a device was revoked), the session is replaced
/// first so those devices cannot read what comes next.
pub fn group_keys_needed(cache: &Cache, key: &[u8; 32], chat: i64, targets: &[(String, i64)]) -> (String, String, Vec<(String, i64)>) {
    let mut s = group_sender(cache, key, chat);
    let held = cache.group_shared_of(chat, &s.session_id());
    if held.iter().any(|h| !targets.contains(h)) {
        cache.group_out_reset(chat);
        s = group_sender(cache, key, chat);
    }
    let sid = s.session_id();
    let held = cache.group_shared_of(chat, &sid);
    let missing = targets.iter().filter(|t| !held.contains(t)).cloned().collect();
    (sid, s.session_key(), missing)
}

/// The key now counts as handed to this device. Call it once its sealed copy is stored for sending.
pub fn group_key_given(cache: &Cache, chat: i64, user: &str, device: i64, session_id: &str) {
    cache.group_shared_add(chat, user, device, session_id);
}

/// Encrypts once for the whole group.
pub fn group_seal(cache: &Cache, key: &[u8; 32], chat: i64, plaintext: &[u8]) -> String {
    let mut s = group_sender(cache, key, chat);
    let body = s.encrypt(plaintext);
    cache.group_out_put(chat, &s.to_encrypted(key));
    format!("{GROUP_PREFIX}{}.{body}", s.session_id())
}

/// Stores a sender key received over a pairwise session.
pub fn group_accept(cache: &Cache, key: &[u8; 32], chat: i64, user: &str, device: i64, session_id: &str, session_key: &str) -> Result<(), E2eError> {
    let r = GroupReceiver::from_session_key(session_key)?;
    if r.session_id() != session_id {
        return Err(E2eError::Crypto);
    }
    if cache.group_in_get(chat, user, device, session_id).is_none() {
        cache.group_in_put(chat, user, device, session_id, &r.to_encrypted(key));
    }
    Ok(())
}

/// Opens a group message body (`g1.<session>.<ciphertext>`) from `user`'s `device`.
/// Whether the key for this group message body is stored now.
pub fn group_key_held(cache: &Cache, chat: i64, user: &str, device: i64, body: &str) -> bool {
    body.strip_prefix(GROUP_PREFIX).and_then(|r| r.split_once('.')).is_some_and(|(sid, _)| cache.group_in_get(chat, user, device, sid).is_some())
}

pub fn group_open(cache: &Cache, key: &[u8; 32], chat: i64, user: &str, device: i64, body: &str) -> Result<Vec<u8>, E2eError> {
    let rest = body.strip_prefix(GROUP_PREFIX).ok_or(E2eError::Crypto)?;
    let (sid, ct) = rest.split_once('.').ok_or(E2eError::Crypto)?;
    let pickle = cache.group_in_get(chat, user, device, sid).ok_or(E2eError::NoGroupKey)?;
    let mut r = GroupReceiver::from_encrypted(&pickle, key)?;
    let (plain, _) = r.decrypt(ct)?;
    cache.group_in_put(chat, user, device, sid, &r.to_encrypted(key));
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
            Payload::Msg { id, text, reply, ts, image } => {
                assert_eq!((id.as_str(), text.as_str(), reply, ts), ("c1", "[image]", None, 5));
                assert_eq!(image, Some(Image { mime: "image/png".into(), data: "AAAA".into(), w: 1, h: 1 }));
            }
            other => panic!("wrong payload {other:?}"),
        }
    }

    #[test]
    fn a_profile_picture_parses_and_can_be_taken_back() {
        let json = br#"{"kind":"avatar","image":{"mime":"image/webp","data":"AAAA","w":128,"h":128},"ts":5}"#;
        assert!(matches!(serde_json::from_slice::<Payload>(json).unwrap(), Payload::Avatar { image: Some(_), ts: 5 }));
        assert!(matches!(serde_json::from_slice::<Payload>(br#"{"kind":"avatar","image":null,"ts":6}"#).unwrap(), Payload::Avatar { image: None, ts: 6 }));
    }

    #[test]
    fn a_kind_this_version_does_not_know_is_ignored_not_a_decrypt_failure() {
        let json = br#"{"kind":"reaction","emoji":"x","ts":5}"#;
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
        let p = Payload::Msg { id: "c1".into(), text: "hi".into(), reply: Some(Ref { author: "bob".into(), id: "c0".into() }), ts: 5, image: None };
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

    #[test]
    fn a_group_message_is_sealed_once_and_read_by_every_member_device() {
        let (a, b, c) = (side(1), side(2), side(3));
        let targets = vec![("bob".to_string(), 7), ("cy".to_string(), 9)];
        let (sid, skey, missing) = group_keys_needed(&a.cache, &a.key, 5, &targets);
        assert_eq!(missing, targets);
        for (u, d) in &missing {
            group_key_given(&a.cache, 5, u, *d, &sid);
        }
        assert!(group_keys_needed(&a.cache, &a.key, 5, &targets).2.is_empty());

        group_accept(&b.cache, &b.key, 5, "alice", 3, &sid, &skey).unwrap();
        group_accept(&c.cache, &c.key, 5, "alice", 3, &sid, &skey).unwrap();
        let body = group_seal(&a.cache, &a.key, 5, b"hello all");
        assert!(body.starts_with(GROUP_PREFIX));
        assert_eq!(group_open(&b.cache, &b.key, 5, "alice", 3, &body).unwrap(), b"hello all");
        assert_eq!(group_open(&c.cache, &c.key, 5, "alice", 3, &body).unwrap(), b"hello all");
        // Someone who never got the key, or the key under another sender, cannot read it.
        let d = side(4);
        assert!(group_open(&d.cache, &d.key, 5, "alice", 3, &body).is_err());
        assert!(group_open(&b.cache, &b.key, 5, "mallory", 3, &body).is_err());
        // A key announced under the wrong session id is refused.
        assert!(group_accept(&d.cache, &d.key, 5, "alice", 3, "nope", &skey).is_err());
    }

    #[test]
    fn a_new_member_gets_the_current_key_and_a_removed_one_loses_the_next_messages() {
        let (a, b, newcomer) = (side(1), side(2), side(5));
        let both = vec![("bob".to_string(), 7), ("cy".to_string(), 9)];
        let (sid, skey, _) = group_keys_needed(&a.cache, &a.key, 5, &both);
        for (u, d) in &both {
            group_key_given(&a.cache, 5, u, *d, &sid);
        }
        group_accept(&b.cache, &b.key, 5, "alice", 3, &sid, &skey).unwrap();
        let before = group_seal(&a.cache, &a.key, 5, b"before");

        // Dee joins: only Dee is missing the key, the session stays, and Dee cannot read "before".
        let with_dee = vec![both[0].clone(), both[1].clone(), ("dee".to_string(), 11)];
        let (sid2, skey2, missing) = group_keys_needed(&a.cache, &a.key, 5, &with_dee);
        assert_eq!((sid2.as_str(), missing.len()), (sid.as_str(), 1));
        group_accept(&newcomer.cache, &newcomer.key, 5, "alice", 3, &sid2, &skey2).unwrap();
        assert!(group_open(&newcomer.cache, &newcomer.key, 5, "alice", 3, &before).is_err());
        for (u, d) in &missing {
            group_key_given(&a.cache, 5, u, *d, &sid2);
        }
        let after = group_seal(&a.cache, &a.key, 5, b"after");
        assert_eq!(group_open(&newcomer.cache, &newcomer.key, 5, "alice", 3, &after).unwrap(), b"after");

        // Cy leaves: the session is replaced and everyone left is handed the new key.
        let without_cy = vec![both[0].clone(), ("dee".to_string(), 11)];
        let (sid3, skey3, missing) = group_keys_needed(&a.cache, &a.key, 5, &without_cy);
        assert_ne!(sid3, sid);
        assert_eq!(missing, without_cy);
        group_accept(&b.cache, &b.key, 5, "alice", 3, &sid3, &skey3).unwrap();
        for (u, d) in &missing {
            group_key_given(&a.cache, 5, u, *d, &sid3);
        }
        let later = group_seal(&a.cache, &a.key, 5, b"later");
        assert_eq!(group_open(&b.cache, &b.key, 5, "alice", 3, &later).unwrap(), b"later");
        // Cy still holds only the old session, so cannot read it.
        let cy = side(6);
        group_accept(&cy.cache, &cy.key, 5, "alice", 3, &sid, &skey).unwrap();
        assert!(group_open(&cy.cache, &cy.key, 5, "alice", 3, &later).is_err());
    }
}
