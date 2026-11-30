//! Two real cores against the real server over real sockets.
use kokogram_client_core::{Core, Event};
use kokogram_server::{router, AppState};
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::broadcast::Receiver;

fn start_server(st: Arc<AppState>, port: u16) -> (Runtime, u16) {
    let rt = Runtime::new().unwrap();
    let l = rt.block_on(tokio::net::TcpListener::bind(("127.0.0.1", port))).unwrap();
    let port = l.local_addr().unwrap().port();
    let app = router(st).into_make_service_with_connect_info::<std::net::SocketAddr>();
    rt.spawn(async move { axum::serve(l, app).await.unwrap() });
    (rt, port)
}

async fn wait(rx: &mut Receiver<Event>, what: &str, pred: impl Fn(&Event) -> bool) -> Event {
    let fut = async {
        loop {
            match rx.recv().await {
                Ok(e) if pred(&e) => return e,
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => panic!("event stream closed while waiting for {what}"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(15), fut).await.unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// Presence is state, not an event to catch: poll it so a change that landed before the call still counts.
async fn until(what: &str, cond: impl Fn() -> bool) {
    let fut = async { while !cond() { tokio::time::sleep(Duration::from_millis(20)).await } };
    tokio::time::timeout(Duration::from_secs(15), fut).await.unwrap_or_else(|_| panic!("timed out waiting for {what}"));
}

struct World {
    st: Arc<AppState>,
    srv: Runtime,
    port: u16,
    alice: Core,
    bob: Core,
    ra: Receiver<Event>,
    rb: Receiver<Event>,
    ch: i64,
}

fn world(rt: &Runtime) -> World {
    let st = Arc::new(AppState::new(kokogram_db::Db::open(":memory:").unwrap(), false));
    let (srv, port) = start_server(st.clone(), 0);
    let url = format!("http://127.0.0.1:{port}");
    let (alice, bob) = (Core::open(None, true).unwrap(), Core::open(None, true).unwrap());
    let (mut ra, mut rb) = (alice.subscribe(), bob.subscribe());
    let ch = rt.block_on(async {
        alice.sign_in(url.clone(), "Alice".into(), "password123".into(), true).await.unwrap();
        let sid = alice.create_server("home").await.unwrap();
        let code = alice.create_invite(sid).await.unwrap();
        bob.sign_in(url, "bob".into(), "password123".into(), true).await.unwrap();
        bob.join_server(&code).await.unwrap();
        wait(&mut ra, "alice connected", |e| *e == Event::Connected).await;
        wait(&mut rb, "bob connected", |e| *e == Event::Connected).await;
        alice.state().unwrap().servers[0].channels[0].id
    });
    World { st, srv, port, alice, bob, ra, rb, ch }
}

#[test]
fn message_flows_with_unread_mention_notify_and_read_sync() {
    let rt = Runtime::new().unwrap();
    let mut w = world(&rt);
    rt.block_on(async {
        assert_eq!(w.alice.session_info().unwrap().username, "alice", "usernames are lowercased");
        let id = w.alice.send(w.ch, "hello @bob", None).unwrap();
        let Event::Notify { mention, direct, author, .. } = wait(&mut w.rb, "bob notify", |e| matches!(e, Event::Notify { .. })).await else { unreachable!() };
        assert!(mention && !direct);
        assert_eq!(author, "alice");
        wait(&mut w.ra, "alice outbox cleared", |e| matches!(e, Event::OutboxChanged { .. })).await;
        assert!(w.alice.outbox(None).is_empty(), "ack removes the outbox entry");
        let got = w.bob.cached(w.ch, None, 10);
        assert_eq!((got.len(), got[0].content.as_str(), got[0].client_id.as_str()), (1, "hello @bob", id.as_str()));
        // The notify event can land a moment before the unread count does.
        let unread_now = || w.bob.state().unwrap().servers[0].channels[0].unread;
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while unread_now() != 1 && std::time::Instant::now() < end {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(unread_now(), 1);
        w.bob.set_foreground(Some(w.ch));
        assert_eq!(w.bob.state().unwrap().servers[0].channels[0].unread, 0);
        // A message in the foreground channel is read, not notified.
        w.alice.send(w.ch, "second", None).unwrap();
        wait(&mut w.rb, "second arrives", |e| matches!(e, Event::MessagesChanged { .. })).await;
        // The event fires as the message lands in the cache, a moment before the foreground read is recorded.
        let unread = || w.bob.state().unwrap().servers[0].channels[0].unread;
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while unread() != 0 && std::time::Instant::now() < end {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(unread(), 0);
        // Search finds it in the cache, scoped to the server.
        assert_eq!(w.bob.search("hel", None, Some(w.alice.state().unwrap().servers[0].id), 10).len(), 1);
    });
}

#[test]
fn outbox_survives_outage_and_delivers_exactly_once_after_reconnect() {
    let rt = Runtime::new().unwrap();
    let mut w = world(&rt);
    rt.block_on(async {
        w.alice.send(w.ch, "before outage", None).unwrap();
        wait(&mut w.rb, "bob gets first", |e| matches!(e, Event::MessagesChanged { .. })).await;
    });
    // Kill the server completely: sockets drop, clients go offline.
    w.srv.shutdown_background();
    let id = rt.block_on(async {
        wait(&mut w.ra, "alice offline", |e| *e == Event::Disconnected).await;
        wait(&mut w.rb, "bob offline", |e| *e == Event::Disconnected).await;
        let id = w.alice.send(w.ch, "sent while offline", None).unwrap();
        assert_eq!(w.alice.outbox(None).len(), 1);
        assert!(!w.alice.is_online());
        id
    });
    let (_srv2, _) = start_server(w.st.clone(), w.port);
    rt.block_on(async {
        wait(&mut w.ra, "alice reconnects", |e| *e == Event::Connected).await;
        wait(&mut w.rb, "bob reconnects", |e| *e == Event::Connected).await;
        // Bob sees the offline message once, delivered by live push after reconnect or by resume.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        loop {
            let got: Vec<_> = w.bob.cached(w.ch, None, 10).into_iter().filter(|m| m.client_id == id).collect();
            if got.len() == 1 {
                break;
            }
            assert!(tokio::time::Instant::now() < deadline, "message never arrived");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(w.alice.outbox(None).is_empty());
        let all = w.bob.cached(w.ch, None, 10);
        assert_eq!(all.iter().map(|m| m.content.as_str()).collect::<Vec<_>>(), ["before outage", "sent while offline"], "no loss, no duplicate");
    });
}

#[test]
fn rejected_send_leaves_outbox_and_reports() {
    let rt = Runtime::new().unwrap();
    let mut w = world(&rt);
    rt.block_on(async {
        // Channel 999 does not exist for alice: the server refuses, the core must not retry forever.
        w.alice.send(999, "nowhere", None).unwrap();
        let Event::SendFailed { channel_id, .. } = wait(&mut w.ra, "send failed", |e| matches!(e, Event::SendFailed { .. })).await else { unreachable!() };
        assert_eq!(channel_id, 999);
        assert!(w.alice.outbox(None).is_empty());
    });
}

#[test]
fn bad_credentials_and_username_rules_surface_as_errors() {
    let rt = Runtime::new().unwrap();
    let st = Arc::new(AppState::new(kokogram_db::Db::open(":memory:").unwrap(), false));
    let (_srv, port) = start_server(st, 0);
    let url = format!("http://127.0.0.1:{port}");
    let c = Core::open(None, true).unwrap();
    rt.block_on(async {
        assert!(c.sign_in(url.clone(), "ab".into(), "password123".into(), true).await.is_err(), "too short");
        c.sign_in(url.clone(), "carol".into(), "password123".into(), true).await.unwrap();
        let d = Core::open(None, true).unwrap();
        assert!(d.sign_in(url.clone(), "CAROL".into(), "password123".into(), true).await.is_err(), "case-insensitive duplicate");
        assert!(d.sign_in(url, "carol".into(), "wrong-password".into(), false).await.is_err());
        let mut rx = c.subscribe();
        c.sign_out().await.unwrap();
        wait(&mut rx, "signed out", |e| matches!(e, Event::SignedOut { .. })).await;
        assert!(c.state().is_none() && c.session_info().is_none());
    });
}

#[test]
fn presence_follows_sockets_with_a_short_grace() {
    let rt = Runtime::new().unwrap();
    let w = world(&rt);
    rt.block_on(async {
        // Both are connected; each learns of the other, whichever connected first.
        until("alice sees bob online", || w.alice.user_online("bob")).await;
        until("bob sees alice online", || w.bob.user_online("alice")).await;
        assert!(!w.alice.user_online("nobody"));
        // Bob's only socket closes: alice sees him go offline after the grace, not instantly.
        let t = std::time::Instant::now();
        w.bob.sign_out().await.unwrap();
        until("alice sees bob offline", || !w.alice.user_online("bob")).await;
        assert!(t.elapsed() >= Duration::from_secs(3), "offline waits out the grace");
    });
    drop(w.srv);
}
