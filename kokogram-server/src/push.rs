//! Push delivery to users with no live socket, behind the `push` feature.
//!
//! Two kinds of endpoint (see push_subs):
//! - UnifiedPush: a plain HTTP POST of a minimal JSON body `{"channel":..,"message":..}` to the
//!   endpoint. The distributor sees only ids, never message text.
//! - Web Push: RFC 8291 aes128gcm payload encryption plus an RFC 8292 VAPID (ES256) JWT, so the
//!   push service cannot read the body either.
//!
//! Endpoints that answer 404 or 410 are forgotten. Sends are rate-limited per user.

#[cfg(feature = "push")]
use kokogram_db::{Db, PushSub};

#[cfg(feature = "push")]
mod imp {
    use super::*;
    use crate::AppState;
    use aes_gcm::aead::Aead;
    use aes_gcm::{Aes128Gcm, KeyInit, Nonce};
    use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
    use base64::Engine;
    use hmac::{Hmac, Mac};
    use p256::ecdsa::signature::Signer;
    use p256::ecdsa::{Signature, SigningKey};
    use p256::elliptic_curve::sec1::ToEncodedPoint;
    use sha2::Sha256;
    use std::collections::HashMap;
    use std::sync::{Arc, OnceLock};
    use std::time::Duration;

    type HmacSha256 = Hmac<Sha256>;

    const TTL: &str = "86400";
    const RECORD_SIZE: u32 = 4096;

    /// Called on the ws send path after a message is stored and broadcast. `users` are the channel
    /// members; the author and anyone online are skipped. Returns immediately; sends run blocking
    /// off the async thread.
    pub fn after_message(st: &Arc<AppState>, author: i64, users: &[i64], channel: i64, message: i64) {
        let offline: Vec<i64> = users.iter().copied().filter(|&u| u != author && !st.hub.is_online(u)).collect();
        if offline.is_empty() {
            return;
        }
        let subs = match st.db.push_targets(&offline) {
            Ok(s) if !s.is_empty() => s,
            _ => return,
        };
        let st = st.clone();
        tokio::task::spawn_blocking(move || {
            let payload = serde_json::json!({ "channel": channel, "message": message }).to_string();
            // At most one send burst per user per minute, across all of their endpoints.
            let mut allowed: HashMap<i64, bool> = HashMap::new();
            for sub in subs {
                let ok = *allowed.entry(sub.user_id).or_insert_with(|| st.limiter.allow(&format!("push:{}", sub.user_id), 3.0, 3.0 / 60.0));
                if ok {
                    send_one(&st.db, &sub, payload.as_bytes());
                }
            }
        });
    }

    /// The base64url VAPID public key, generating and storing the keypair on first use.
    pub fn vapid_public(db: &Db) -> Option<String> {
        Some(vapid(db)?.1)
    }

    fn vapid(db: &Db) -> Option<(SigningKey, String)> {
        // Returns the stored key, generating and storing one on first use. A corrupt stored key is replaced.
        for _ in 0..2 {
            match db.vapid() {
                Ok(Some((priv_bytes, pub_b64))) => match SigningKey::from_slice(&priv_bytes) {
                    Ok(k) => return Some((k, pub_b64)),
                    Err(_) => {
                        eprintln!("push: stored VAPID key is corrupt, replacing it");
                        let key = SigningKey::random(&mut rand::rngs::OsRng);
                        let pub_b64 = B64.encode(key.verifying_key().to_encoded_point(false).as_bytes());
                        return match db.replace_vapid(&key.to_bytes(), &pub_b64) {
                            Ok(()) => Some((key, pub_b64)),
                            Err(e) => {
                                eprintln!("push: cannot store VAPID key: {e:?}");
                                None
                            }
                        };
                    }
                },
                Ok(None) => {
                    let key = SigningKey::random(&mut rand::rngs::OsRng);
                    let pub_b64 = B64.encode(key.verifying_key().to_encoded_point(false).as_bytes());
                    if let Err(e) = db.set_vapid(&key.to_bytes(), &pub_b64) {
                        eprintln!("push: cannot store VAPID key: {e:?}");
                        return None;
                    }
                    // A concurrent first write may have won; loop to read what is stored.
                }
                Err(e) => {
                    eprintln!("push: cannot read VAPID key: {e:?}");
                    return None;
                }
            }
        }
        match db.vapid() {
            Ok(Some((priv_bytes, pub_b64))) => SigningKey::from_slice(&priv_bytes).ok().map(|k| (k, pub_b64)),
            _ => None,
        }
    }

    /// VAPID `sub` claim: a contact URI for the push service. KOKOGRAM_VAPID_SUBJECT overrides the default.
    fn subject() -> &'static str {
        static SUB: OnceLock<String> = OnceLock::new();
        SUB.get_or_init(|| kokogram_core::env_var("KOKOGRAM_VAPID_SUBJECT").unwrap_or_else(|_| "mailto:kokogram-admin@localhost".into()))
    }

    fn agent() -> &'static ureq::Agent {
        static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
        AGENT.get_or_init(|| ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build())
    }

    fn send_one(db: &Db, sub: &PushSub, payload: &[u8]) {
        let req = agent().post(&sub.endpoint).set("TTL", TTL);
        let out = if sub.kind == "webpush" {
            let (Some(p256dh), Some(auth)) = (sub.p256dh.as_deref(), sub.auth.as_deref()) else { return };
            let body = match encrypt(p256dh, auth, payload) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("push: cannot encrypt for {}: {e}", sub.endpoint);
                    return;
                }
            };
            let Some((key, pub_b64)) = vapid(db) else { return };
            let jwt = vapid_jwt(&key, &sub.endpoint);
            req.set("Authorization", &format!("vapid t={jwt}, k={pub_b64}"))
                .set("Content-Encoding", "aes128gcm")
                .set("Content-Type", "application/octet-stream")
                .send_bytes(&body)
        } else {
            req.set("Content-Type", "application/json").send_bytes(payload)
        };
        match out {
            Ok(_) => {}
            Err(ureq::Error::Status(404 | 410, _)) => {
                let _ = db.forget_push(&sub.endpoint);
            }
            Err(e) => eprintln!("push: POST {} failed: {e}", sub.endpoint),
        }
    }

    /// RFC 8292: ES256 JWT with aud = the push service origin, exp <= 24h, sub = contact.
    fn vapid_jwt(key: &SigningKey, endpoint: &str) -> String {
        let aud = endpoint.split('/').take(3).collect::<Vec<_>>().join("/");
        let exp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) + 12 * 3600;
        let h = B64.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let c = B64.encode(serde_json::json!({ "aud": aud, "exp": exp, "sub": subject() }).to_string());
        let msg = format!("{h}.{c}");
        let sig: Signature = key.sign(msg.as_bytes());
        format!("{msg}.{}", B64.encode(sig.to_bytes()))
    }

    /// RFC 8291 aes128gcm: one record, salt and ephemeral key in the body header.
    fn encrypt(p256dh_b64: &str, auth_b64: &str, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let ua_pub_bytes = B64.decode(p256dh_b64).map_err(|_| "bad p256dh".to_string())?;
        let ua_pub = p256::PublicKey::from_sec1_bytes(&ua_pub_bytes).map_err(|_| "bad p256dh point".to_string())?;
        let auth_secret = B64.decode(auth_b64).map_err(|_| "bad auth".to_string())?;
        if auth_secret.is_empty() {
            return Err("empty auth secret".into());
        }
        let as_secret = p256::SecretKey::random(&mut rand::rngs::OsRng);
        let shared = p256::ecdh::diffie_hellman(as_secret.to_nonzero_scalar(), ua_pub.as_affine());
        let as_pub = as_secret.public_key().to_encoded_point(false);

        // IKM = HKDF-Expand(HMAC(auth, ecdh_secret), "WebPush: info" || 0x00 || ua_pub || as_pub, 32)
        let prk_key = hmac(&auth_secret, shared.raw_secret_bytes());
        let mut key_info = b"WebPush: info\0".to_vec();
        key_info.extend_from_slice(&ua_pub_bytes);
        key_info.extend_from_slice(as_pub.as_bytes());
        let ikm = hkdf_expand1(&prk_key, &key_info, 32);

        let mut salt = [0u8; 16];
        rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut salt);
        let prk = hmac(&salt, &ikm);
        let cek = hkdf_expand1(&prk, b"Content-Encoding: aes128gcm\0", 16);
        let nonce = hkdf_expand1(&prk, b"Content-Encoding: nonce\0", 12);

        let mut record = plaintext.to_vec();
        record.push(0x02); // last-record delimiter
        let cipher = Aes128Gcm::new_from_slice(&cek).map_err(|_| "bad cek".to_string())?;
        let ct = cipher.encrypt(Nonce::from_slice(&nonce), record.as_ref()).map_err(|_| "encrypt failed".to_string())?;

        let mut body = Vec::with_capacity(16 + 4 + 1 + 65 + ct.len());
        body.extend_from_slice(&salt);
        body.extend_from_slice(&RECORD_SIZE.to_be_bytes());
        body.push(as_pub.as_bytes().len() as u8);
        body.extend_from_slice(as_pub.as_bytes());
        body.extend_from_slice(&ct);
        Ok(body)
    }

    fn hmac(key: &[u8], msg: &[u8]) -> Vec<u8> {
        let mut m = <HmacSha256 as Mac>::new_from_slice(key).expect("hmac accepts any key length");
        m.update(msg);
        m.finalize().into_bytes().to_vec()
    }

    /// Single-iteration HKDF-Expand (L <= 32): T(1) = HMAC(PRK, info || 0x01).
    fn hkdf_expand1(prk: &[u8], info: &[u8], len: usize) -> Vec<u8> {
        let mut m = <HmacSha256 as Mac>::new_from_slice(prk).expect("hmac accepts any key length");
        m.update(info);
        m.update(&[0x01]);
        m.finalize().into_bytes()[..len].to_vec()
    }
}

#[cfg(feature = "push")]
pub use imp::{after_message, vapid_public};

/// Stub for builds without the `push` feature: messages are delivered only to live sockets.
#[cfg(not(feature = "push"))]
pub fn after_message(_st: &std::sync::Arc<crate::AppState>, _author: i64, _users: &[i64], _channel: i64, _message: i64) {}
