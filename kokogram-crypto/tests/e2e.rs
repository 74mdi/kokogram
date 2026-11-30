//! End-to-end tests over the real primitives: handshake, ratchet, ordering,
//! tampering, storage and safety numbers.

use kokogram_crypto::{
    safety_number, verify_bundle, ChatSession, CryptoError, DeviceIdentity, PublicBundle,
    WireMessage,
};

/// Take a device's upload bundle and keep only one one-time prekey, the way
/// the server does when a peer claims it.
fn claim(upload: &kokogram_crypto::BundleUpload, use_otk: bool) -> PublicBundle {
    PublicBundle {
        identity_key: upload.identity_key.clone(),
        signing_key: upload.signing_key.clone(),
        signed_prekey: upload.signed_prekey.clone(),
        one_time_prekey: if use_otk {
            upload.one_time_prekeys.first().cloned()
        } else {
            None
        },
    }
}

fn handshake(
    alice: &mut DeviceIdentity,
    bob: &mut DeviceIdentity,
    use_otk: bool,
) -> (ChatSession, ChatSession) {
    let bundle = bob.upload_bundle().unwrap();
    bob.mark_published();
    let public = claim(&bundle, use_otk);
    let mut out = alice.create_outbound(&public).unwrap();
    let first = out.encrypt(b"hi bob").unwrap();
    assert!(first.prekey, "first frame must carry the prekey");
    let (alice_identity, _) = alice.public_keys();
    let (inb, plain) = bob.create_inbound(&alice_identity, &first).unwrap();
    assert_eq!(plain, b"hi bob");
    (out, inb)
}

#[test]
fn handshake_with_one_time_key() {
    let (mut a, mut b) = (DeviceIdentity::new(), DeviceIdentity::new());
    handshake(&mut a, &mut b, true);
}

#[test]
fn handshake_with_signed_prekey_only() {
    let (mut a, mut b) = (DeviceIdentity::new(), DeviceIdentity::new());
    handshake(&mut a, &mut b, false);
}

#[test]
fn conversation_both_ways() {
    let (mut a, mut b) = (DeviceIdentity::new(), DeviceIdentity::new());
    let (mut out, mut inb) = handshake(&mut a, &mut b, true);
    for i in 0..10 {
        let text = format!("message {i}");
        let wire = out.encrypt(text.as_bytes()).unwrap();
        assert_eq!(inb.decrypt(&wire).unwrap(), text.as_bytes());
        let back = inb.encrypt(b"ack").unwrap();
        assert_eq!(out.decrypt(&back).unwrap(), b"ack");
    }
}

#[test]
fn out_of_order_delivery() {
    let (mut a, mut b) = (DeviceIdentity::new(), DeviceIdentity::new());
    let (mut out, mut inb) = handshake(&mut a, &mut b, true);
    let one = out.encrypt(b"one").unwrap();
    let two = out.encrypt(b"two").unwrap();
    let three = out.encrypt(b"three").unwrap();
    assert_eq!(inb.decrypt(&three).unwrap(), b"three");
    assert_eq!(inb.decrypt(&one).unwrap(), b"one");
    assert_eq!(inb.decrypt(&two).unwrap(), b"two");
}

#[test]
fn tampered_signature_is_rejected() {
    let mut bob = DeviceIdentity::new();
    let mut bundle = bob.upload_bundle().unwrap();
    // A signature made by a different key must not verify.
    let mut evil = DeviceIdentity::new();
    let mut evil_bundle = evil.upload_bundle().unwrap();
    bundle.signed_prekey.signature = evil_bundle.signed_prekey.signature.clone();
    let public = claim(&bundle, true);
    assert!(matches!(
        verify_bundle(&public),
        Err(CryptoError::BadSignature)
    ));
    let alice = DeviceIdentity::new();
    assert!(matches!(
        alice.create_outbound(&public),
        Err(CryptoError::BadSignature)
    ));
    evil_bundle.signed_prekey.key = "not-base64!!".into();
    assert!(verify_bundle(&claim(&evil_bundle, true)).is_err());
}

#[test]
fn stranger_cannot_open_a_prekey_message() {
    let (a, mut b) = (DeviceIdentity::new(), DeviceIdentity::new());
    let bundle = b.upload_bundle().unwrap();
    let mut out = a.create_outbound(&claim(&bundle, true)).unwrap();
    let first = out.encrypt(b"secret").unwrap();
    let _ = &mut out;
    let (a_id, _) = a.public_keys();
    let mut carol = DeviceIdentity::new();
    assert!(carol.create_inbound(&a_id, &first).is_err());
}

#[test]
fn foreign_prekey_frame_cannot_decrypt_in_a_live_session() {
    let (mut a, mut b) = (DeviceIdentity::new(), DeviceIdentity::new());
    let (_out, mut inb) = handshake(&mut a, &mut b, true);
    // A prekey frame from a different session must not decrypt here: the
    // caller falls back to create_inbound with it.
    let bundle2 = b.upload_bundle().unwrap();
    let mut out2 = a.create_outbound(&claim(&bundle2, true)).unwrap();
    let prekey_frame = out2.encrypt(b"new session").unwrap();
    assert!(matches!(
        inb.decrypt(&prekey_frame),
        Err(CryptoError::Decrypt)
    ));
    // And a normal frame can never open a session.
    let normal = WireMessage {
        prekey: false,
        body: prekey_frame.body.clone(),
    };
    let (a_id, _) = a.public_keys();
    assert!(matches!(
        b.create_inbound(&a_id, &normal),
        Err(CryptoError::ExpectedPreKey)
    ));
}

#[test]
fn encrypted_storage_roundtrip() {
    let key = [7u8; 32];
    let (a, mut b) = (DeviceIdentity::new(), DeviceIdentity::new());
    let bundle = b.upload_bundle().unwrap();
    let stored_identity = b.to_encrypted(&key);
    let out = a.create_outbound(&claim(&bundle, true)).unwrap();
    let stored_session = out.to_encrypted(&key);
    let (a_id, _) = a.public_keys();

    let mut b2 = DeviceIdentity::from_encrypted(&stored_identity, &key).unwrap();
    let mut out2 = ChatSession::from_encrypted(
        &stored_session,
        &key,
        &b.upload_bundle().unwrap().identity_key,
    )
    .unwrap();
    let first = out2.encrypt(b"still secret").unwrap();
    let (_inb, plain) = b2.create_inbound(&a_id, &first).unwrap();
    assert_eq!(plain, b"still secret");

    assert!(DeviceIdentity::from_encrypted(&stored_identity, &[9u8; 32]).is_err());
    assert!(DeviceIdentity::from_encrypted("garbage", &key).is_err());
}

#[test]
fn safety_number_matches_on_both_sides() {
    let (mut a, mut b) = (DeviceIdentity::new(), DeviceIdentity::new());
    let (out, _inb) = handshake(&mut a, &mut b, true);
    let (a_id, _) = a.public_keys();
    let (b_id, _) = b.public_keys();
    let ab = out.safety_number(&a_id);
    let ba = safety_number(&b_id, &a_id);
    assert_eq!(ab, ba);
    assert_eq!(ab.len(), 71, "12 groups of 5 digits with spaces");
    assert!(ab.chars().all(|c| c.is_ascii_digit() || c == ' '));
    let other = DeviceIdentity::new();
    let (o_id, _) = other.public_keys();
    assert_ne!(ab, safety_number(&a_id, &o_id));
}

#[test]
fn wire_frames_serde_roundtrip() {
    let frame = WireMessage {
        prekey: true,
        body: "YmluZ3M".into(),
    };
    let json = serde_json::to_string(&frame).unwrap();
    let back: WireMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(frame, back);
}

#[test]
fn replenish_counts() {
    let mut d = DeviceIdentity::new();
    let bundle = d.upload_bundle().unwrap();
    assert_eq!(
        bundle.one_time_prekeys.len(),
        kokogram_crypto::ONE_TIME_KEY_BATCH
    );
    assert_eq!(
        d.unpublished_one_time_keys(),
        kokogram_crypto::ONE_TIME_KEY_BATCH
    );
    d.mark_published();
    assert_eq!(d.unpublished_one_time_keys(), 0);
    let again = d.upload_bundle().unwrap();
    assert_eq!(
        again.one_time_prekeys.len(),
        kokogram_crypto::ONE_TIME_KEY_BATCH
    );
}

/// The server stores key ids as JSON numbers, so they must be small distinct integers, never a sentinel.
#[test]
fn key_ids_are_distinct_small_integers() {
    let mut id = DeviceIdentity::new();
    let up = id.upload_bundle().unwrap();
    let mut ids: Vec<u64> = up.one_time_prekeys.iter().map(|k| k.id).collect();
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), total, "every one-time key id is distinct");
    assert!(ids.iter().all(|&i| i < (1 << 53)) && up.signed_prekey.id < (1 << 53), "every id fits a JSON number exactly");
}
