//! End-to-end push tests against a fake local push service. Run with: cargo test -p kokogram-server --features push
#![cfg(feature = "push")]

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::Router;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use kokogram_protocol::{decode, encode, ClientMsg, ServerMsg};
use kokogram_server::{router, AppState};
use futures_util::{SinkExt, StreamExt};
use hmac::{Hmac, Mac};
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use sha2::Sha256;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as T;

type HmacSha256 = Hmac<Sha256>;
type Sock = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

#[derive(Debug, Clone)]
struct Rec {
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

struct Fake {
    recs: Mutex<Vec<Rec>>,
    status: AtomicU16,
}

async fn record(State(f): State<Arc<Fake>>, h: HeaderMap, body: axum::body::Bytes) -> StatusCode {
    let headers = h.iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string())).collect();
    f.recs.lock().unwrap().push(Rec { headers, body: body.to_vec() });
    StatusCode::from_u16(f.status.load(Ordering::Relaxed)).unwrap()
}

async fn fake_push() -> (Arc<Fake>, String) {
    let f = Arc::new(Fake { recs: Mutex::new(vec![]), status: AtomicU16::new(201) });
    let app = Router::new().route("/up", post(record)).route("/wp", post(record)).with_state(f.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (f, base)
}

struct Fixture {
    st: Arc<AppState>,
    ws_url: String,
    http: String,
    ta: String,
    cid: i64,
    bob: i64,
}

async fn fixture() -> Fixture {
    let db = kokogram_db::Db::open(":memory:").unwrap();
    db.register("alice", "password1").unwrap();
    db.register("bob", "password1").unwrap();
    let ta = db.login("alice", "password1").unwrap();
    let a = db.uid_of("alice").unwrap();
    let bob = db.uid_of("bob").unwrap();
    let sid = db.create_server(a, "home").unwrap();
    let code = db.create_invite(a, sid).unwrap();
    db.join(bob, &code).unwrap();
    let cid = db.state(a).unwrap().servers[0].channels[0].id;
    let st = Arc::new(AppState::new(db, false));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let app = router(st.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Fixture { st, ws_url: format!("ws://{addr}/ws"), http: format!("http://{addr}"), ta, cid, bob }
}

async fn send_msg(f: &Fixture, s: &mut Sock, client_id: &str) -> i64 {
    s.send(T::Binary(encode(&ClientMsg::Send { channel_id: f.cid, client_id: client_id.into(), content: "hi".into(), reply_to: None }))).await.unwrap();
    let f = tokio::time::timeout(Duration::from_secs(5), s.next()).await.expect("timeout").expect("closed").expect("err");
    let T::Binary(b) = f else { panic!("no ack") };
    let ServerMsg::Ack { message } = decode(&b).unwrap() else { panic!("no ack") };
    message.id
}

async fn connect(f: &Fixture, token: &str) -> Sock {
    let (mut s, _) = tokio_tungstenite::connect_async(&f.ws_url).await.unwrap();
    s.send(T::Binary(encode(&ClientMsg::Hello { token: token.into(), last_seen: 0 }))).await.unwrap();
    let fr = tokio::time::timeout(Duration::from_secs(5), s.next()).await.expect("timeout").expect("closed").expect("err");
    let T::Binary(b) = fr else { panic!("no welcome") };
    assert!(matches!(decode::<ServerMsg>(&b).unwrap(), ServerMsg::Welcome { .. }));
    s
}

async fn wait_for(f: &Fake, n: usize) -> Vec<Rec> {
    for _ in 0..40 {
        let got = f.recs.lock().unwrap().clone();
        if got.len() >= n {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("fake push service received fewer than {n} posts");
}

fn header<'a>(r: &'a Rec, name: &str) -> Option<&'a str> {
    r.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

#[tokio::test(flavor = "multi_thread")]
async fn unifiedpush_offline_gets_one_post_online_none_gone_is_forgotten() {
    let f = fixture().await;
    let (fake, base) = fake_push().await;
    let up = format!("{base}/up");
    f.st.db.add_push(f.bob, "unifiedpush", &up, None, None).unwrap();

    // Offline: one POST with only channel and message ids, no text.
    let mut a = connect(&f, &f.ta).await;
    let mid = send_msg(&f, &mut a, "p1").await;
    let recs = wait_for(&fake, 1).await;
    assert_eq!(header(&recs[0], "ttl"), Some("86400"));
    let body: serde_json::Value = serde_json::from_slice(&recs[0].body).unwrap();
    assert_eq!(body, serde_json::json!({ "channel": f.cid, "message": mid }));

    // Online: nothing more is sent.
    let tb = f.st.db.login("bob", "password1").unwrap();
    let _b = connect(&f, &tb).await;
    send_msg(&f, &mut a, "p2").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(fake.recs.lock().unwrap().len(), 1);

    // Gone endpoint: 410 drops it from the db.
    drop(_b);
    tokio::time::sleep(Duration::from_millis(200)).await; // let the server unregister bob's socket
    fake.status.store(410, Ordering::Relaxed);
    send_msg(&f, &mut a, "p3").await;
    wait_for(&fake, 2).await;
    for _ in 0..20 {
        if f.st.db.push_targets(&[f.bob]).unwrap().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("410 endpoint was not forgotten");
}

#[tokio::test(flavor = "multi_thread")]
async fn webpush_is_vapid_signed_and_decrypts_with_the_subscriber_keys() {
    let f = fixture().await;
    let (fake, base) = fake_push().await;
    let wp = format!("{base}/wp");

    // Subscriber (user agent) keys.
    let ua_secret = p256::SecretKey::random(&mut rand::rngs::OsRng);
    let ua_pub = ua_secret.public_key().to_encoded_point(false);
    let mut auth = [0u8; 16];
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut auth);
    f.st.db.add_push(f.bob, "webpush", &wp, Some(&B64.encode(ua_pub.as_bytes())), Some(&B64.encode(auth))).unwrap();

    let mut a = connect(&f, &f.ta).await;
    let mid = send_msg(&f, &mut a, "w1").await;
    let recs = wait_for(&fake, 1).await;
    let r = &recs[0];
    assert_eq!(header(r, "content-encoding"), Some("aes128gcm"));
    assert_eq!(header(r, "content-type"), Some("application/octet-stream"));

    // VAPID JWT verifies against the public key the server publishes at GET /api/push/key.
    let authz = header(r, "authorization").expect("no authorization header");
    let t = authz.strip_prefix("vapid t=").and_then(|s| s.split(',').next()).expect("bad vapid header");
    let k = authz.split(" k=").nth(1).expect("no k parameter");
    let parts: Vec<&str> = t.split('.').collect();
    assert_eq!(parts.len(), 3);
    let claims: serde_json::Value = serde_json::from_slice(&B64.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(claims["aud"], serde_json::Value::String(base.clone()));
    assert!(claims["exp"].as_u64().unwrap() > 0);
    assert_eq!(claims["sub"], serde_json::Value::String("mailto:kokogram-admin@localhost".into()));
    let published: serde_json::Value = serde_json::from_str(&ureq::get(&format!("{}/api/push/key", f.http)).call().unwrap().into_string().unwrap()).unwrap();
    assert_eq!(published["key"], serde_json::Value::String(k.to_string()));
    let vkey = VerifyingKey::from_sec1_bytes(&B64.decode(k).unwrap()).unwrap();
    let sig = Signature::from_slice(&B64.decode(parts[2]).unwrap()).unwrap();
    vkey.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig).expect("VAPID signature does not verify");

    // Decrypt the RFC 8291 aes128gcm body with the subscriber keys.
    let b = &r.body;
    let (salt, rest) = b.split_at(16);
    let (rs, rest) = rest.split_at(4);
    assert!(u32::from_be_bytes(rs.try_into().unwrap()) >= 4096);
    let idlen = rest[0] as usize;
    let as_pub = &rest[1..1 + idlen];
    let ct = &rest[1 + idlen..];

    let as_pub_key = p256::PublicKey::from_sec1_bytes(as_pub).unwrap();
    let shared = p256::ecdh::diffie_hellman(ua_secret.to_nonzero_scalar(), as_pub_key.as_affine());
    let prk_key = hmac(&auth, shared.raw_secret_bytes());
    let mut key_info = b"WebPush: info\0".to_vec();
    key_info.extend_from_slice(ua_pub.as_bytes());
    key_info.extend_from_slice(as_pub);
    let ikm = expand1(&prk_key, &key_info, 32);
    let prk = hmac(salt, &ikm);
    let cek = expand1(&prk, b"Content-Encoding: aes128gcm\0", 16);
    let nonce = expand1(&prk, b"Content-Encoding: nonce\0", 12);

    use aes_gcm::aead::Aead;
    use aes_gcm::{Aes128Gcm, KeyInit, Nonce};
    let cipher = Aes128Gcm::new_from_slice(&cek).unwrap();
    let plain = cipher.decrypt(Nonce::from_slice(&nonce), ct).expect("payload does not decrypt");
    assert_eq!(*plain.last().unwrap(), 0x02);
    let body: serde_json::Value = serde_json::from_slice(&plain[..plain.len() - 1]).unwrap();
    assert_eq!(body, serde_json::json!({ "channel": f.cid, "message": mid }));
}

fn hmac(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut m = <HmacSha256 as Mac>::new_from_slice(key).unwrap();
    m.update(msg);
    m.finalize().into_bytes().to_vec()
}

fn expand1(prk: &[u8], info: &[u8], len: usize) -> Vec<u8> {
    let mut m = <HmacSha256 as Mac>::new_from_slice(prk).unwrap();
    m.update(info);
    m.update(&[0x01]);
    m.finalize().into_bytes()[..len].to_vec()
}
