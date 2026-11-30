use kokogram_protocol::{decode, encode, ClientMsg, ServerMsg};
use kokogram_server::{router, AppState};
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as T;

type Sock = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Fixture {
    st: Arc<AppState>,
    url: String,
    ta: String,
    tb: String,
    cid: i64,
}

async fn fixture() -> Fixture {
    let db = kokogram_db::Db::open(":memory:").unwrap();
    db.register("alice", "password1").unwrap();
    db.register("bob", "password1").unwrap();
    let (ta, tb) = (db.login("alice", "password1").unwrap(), db.login("bob", "password1").unwrap());
    let (a, b) = (db.uid_of("alice").unwrap(), db.uid_of("bob").unwrap());
    let sid = db.create_server(a, "home").unwrap();
    let code = db.create_invite(a, sid).unwrap();
    db.join(b, &code).unwrap();
    let cid = db.state(a).unwrap().servers[0].channels[0].id;
    let st = Arc::new(AppState::new(db, false));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", l.local_addr().unwrap());
    let app = router(st.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Fixture { st, url, ta, tb, cid }
}

async fn send(s: &mut Sock, m: &ClientMsg) {
    s.send(T::Binary(encode(m))).await.unwrap();
}

async fn recv(s: &mut Sock) -> ServerMsg {
    loop {
        let f = tokio::time::timeout(Duration::from_secs(5), s.next()).await.expect("timeout").expect("closed").expect("err");
        if let T::Binary(b) = f {
            // Presence frames arrive whenever a peer connects; these tests are about messages, the e2e test covers presence.
            match decode(&b).unwrap() {
                ServerMsg::Presence { .. } => continue,
                m => return m,
            }
        }
    }
}

async fn connect(f: &Fixture, token: &str, last_seen: i64) -> Sock {
    let (mut s, _) = tokio_tungstenite::connect_async(&f.url).await.unwrap();
    send(&mut s, &ClientMsg::Hello { token: token.into(), last_seen }).await;
    assert!(matches!(recv(&mut s).await, ServerMsg::Welcome { gap: false, .. }));
    s
}

fn send_msg(cid: i64, client_id: &str, text: &str) -> ClientMsg {
    ClientMsg::Send { channel_id: cid, client_id: client_id.into(), content: text.into(), reply_to: None }
}

#[tokio::test(flavor = "multi_thread")]
async fn message_is_acked_and_delivered() {
    let f = fixture().await;
    let mut a = connect(&f, &f.ta, 0).await;
    let mut b = connect(&f, &f.tb, 0).await;
    send(&mut a, &send_msg(f.cid, "c1", "hello bob")).await;
    let ServerMsg::Ack { message: ack } = recv(&mut a).await else { panic!("no ack") };
    assert_eq!(ack.client_id, "c1");
    let ServerMsg::New { message } = recv(&mut b).await else { panic!("no delivery") };
    assert_eq!((message.id, message.content.as_str(), message.author.as_str()), (ack.id, "hello bob", "alice"));
}

#[tokio::test(flavor = "multi_thread")]
async fn retry_with_same_client_id_does_not_duplicate() {
    let f = fixture().await;
    let mut a = connect(&f, &f.ta, 0).await;
    let mut b = connect(&f, &f.tb, 0).await;
    send(&mut a, &send_msg(f.cid, "dup", "once")).await;
    let ServerMsg::Ack { message: m1 } = recv(&mut a).await else { panic!() };
    send(&mut a, &send_msg(f.cid, "dup", "once")).await;
    let ServerMsg::Ack { message: m2 } = recv(&mut a).await else { panic!() };
    assert_eq!(m1.id, m2.id);
    assert!(matches!(recv(&mut b).await, ServerMsg::New { .. }));
    // Nothing else is queued for bob: the retry was not broadcast.
    assert!(tokio::time::timeout(Duration::from_millis(300), b.next()).await.is_err());
    assert_eq!(f.st.db.history(f.st.db.uid_of("alice").unwrap(), f.cid, None, 50).unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn reconnect_resumes_missed_messages_in_order() {
    let f = fixture().await;
    let mut a = connect(&f, &f.ta, 0).await;
    let mut b = connect(&f, &f.tb, 0).await;
    send(&mut a, &send_msg(f.cid, "1", "first")).await;
    recv(&mut a).await;
    let ServerMsg::New { message: first } = recv(&mut b).await else { panic!() };
    drop(b); // bob goes offline
    for (i, t) in ["second", "third"].iter().enumerate() {
        send(&mut a, &send_msg(f.cid, &format!("m{i}"), t)).await;
        recv(&mut a).await;
    }
    let mut b = connect(&f, &f.tb, first.id).await;
    let got: Vec<String> = {
        let mut v = vec![];
        for _ in 0..2 {
            let ServerMsg::New { message } = recv(&mut b).await else { panic!() };
            v.push(message.content);
        }
        v
    };
    assert_eq!(got, ["second", "third"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn bad_or_revoked_token_is_rejected_and_hello_is_required() {
    let f = fixture().await;
    let (mut s, _) = tokio_tungstenite::connect_async(&f.url).await.unwrap();
    send(&mut s, &ClientMsg::Hello { token: "nope".into(), last_seen: 0 }).await;
    assert!(matches!(recv(&mut s).await, ServerMsg::Error { code, .. } if code == "auth"));

    let (mut s, _) = tokio_tungstenite::connect_async(&f.url).await.unwrap();
    send(&mut s, &ClientMsg::Ping).await;
    assert!(matches!(recv(&mut s).await, ServerMsg::Error { code, .. } if code == "hello"));

    f.st.db.revoke(&f.ta).unwrap();
    let (mut s, _) = tokio_tungstenite::connect_async(&f.url).await.unwrap();
    send(&mut s, &ClientMsg::Hello { token: f.ta.clone(), last_seen: 0 }).await;
    assert!(matches!(recv(&mut s).await, ServerMsg::Error { code, .. } if code == "auth"));
}

#[tokio::test(flavor = "multi_thread")]
async fn edit_delete_typing_and_rate_limit() {
    let f = fixture().await;
    let mut a = connect(&f, &f.ta, 0).await;
    let mut b = connect(&f, &f.tb, 0).await;
    send(&mut a, &send_msg(f.cid, "e", "typo")).await;
    let ServerMsg::Ack { message } = recv(&mut a).await else { panic!() };
    recv(&mut b).await;
    send(&mut a, &ClientMsg::Edit { id: message.id, content: "fixed".into() }).await;
    assert!(matches!(recv(&mut b).await, ServerMsg::Edited { message } if message.content == "fixed"));
    send(&mut a, &ClientMsg::Typing { channel_id: f.cid }).await;
    assert!(matches!(recv(&mut b).await, ServerMsg::Typing { username, .. } if username == "alice"));
    // bob may not edit alice's message
    send(&mut b, &ClientMsg::Edit { id: message.id, content: "x".into() }).await;
    assert!(matches!(recv(&mut b).await, ServerMsg::Error { code, .. } if code == "forbidden"));
    send(&mut a, &ClientMsg::Delete { id: message.id }).await;
    assert!(matches!(recv(&mut b).await, ServerMsg::Deleted { .. }));
    // flood: the limiter must trip well before 100 frames
    let mut limited = false;
    for i in 0..100 {
        send(&mut a, &send_msg(f.cid, &format!("f{i}"), "spam")).await;
    }
    for _ in 0..100 {
        if let ServerMsg::Error { code, .. } = recv(&mut a).await {
            if code == "rate" {
                limited = true;
                break;
            }
        }
    }
    assert!(limited);
}
