use futures_util::{SinkExt, StreamExt};
use kokogram_protocol::{decode, encode, ClientMsg, ServerMsg};
use kokogram_server::{router, AppState};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::tungstenite::Message as T;

/// One raw HTTP/1.1 POST, returns (status, body). Keeps the test free of an HTTP client crate.
async fn post(addr: std::net::SocketAddr, path: &str, body: &str) -> (u16, String) {
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    let req = format!("POST {path} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    let status = out.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, out.split("\r\n\r\n").nth(1).unwrap_or("").to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn webhook_posts_as_a_bot_and_rejects_bad_secrets_and_members() {
    let db = kokogram_db::Db::open(":memory:").unwrap();
    db.register("alice", "password1").unwrap();
    db.register("bob", "password1").unwrap();
    let (a, b) = (db.uid_of("alice").unwrap(), db.uid_of("bob").unwrap());
    let sid = db.create_server(a, "home").unwrap();
    let code = db.create_invite(a, sid).unwrap();
    db.join(b, &code).unwrap();
    let cid = db.state(a).unwrap().servers[0].channels[0].id;
    let tb = db.login("bob", "password1").unwrap();
    // A plain member cannot add a webhook; an admin or owner can.
    assert!(db.create_webhook(b, cid, "deploybot").is_err());
    let (id, secret) = db.create_webhook(a, cid, "deploybot").unwrap();
    assert!(db.create_webhook(a, cid, "deploybot").is_err(), "name is taken");
    assert!(db.login("deploybot", "anything-here").is_err(), "bot accounts cannot sign in");

    let st = Arc::new(AppState::new(db, false));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let app = router(st.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });

    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws")).await.unwrap();
    ws.send(T::Binary(encode(&ClientMsg::Hello { token: tb, last_seen: 0 }))).await.unwrap();
    loop {
        let T::Binary(f) = ws.next().await.unwrap().unwrap() else { continue };
        if matches!(decode::<ServerMsg>(&f).unwrap(), ServerMsg::Welcome { .. }) {
            break;
        }
    }

    let (code, _) = post(addr, &format!("/hook/{id}/{secret}"), r#"{"content":"build 42 passed"}"#).await;
    assert_eq!(code, 200);
    let got = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let T::Binary(f) = ws.next().await.unwrap().unwrap() else { continue };
            if let ServerMsg::New { message } = decode(&f).unwrap() {
                return message;
            }
        }
    })
    .await
    .expect("bob never saw the webhook message");
    assert_eq!((got.author.as_str(), got.content.as_str(), got.channel_id), ("deploybot", "build 42 passed", cid));

    assert_eq!(post(addr, &format!("/hook/{id}/{}", "0".repeat(48)), r#"{"content":"x"}"#).await.0, 404);
    assert_eq!(post(addr, &format!("/hook/{}/{secret}", id + 1), r#"{"content":"x"}"#).await.0, 404);
    assert_eq!(post(addr, &format!("/hook/{id}/{secret}"), r#"{"content":"  "}"#).await.0, 400);

    // Deleting the webhook stops it working.
    st.db.delete_webhook(a, id).unwrap();
    assert_eq!(post(addr, &format!("/hook/{id}/{secret}"), r#"{"content":"late"}"#).await.0, 404);
}
