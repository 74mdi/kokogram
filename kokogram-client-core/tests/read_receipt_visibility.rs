//! A read receipt is a claim to another person: "I have seen this". The app used to make it for messages that arrived
//! while it was off screen with the chat open, which is a claim the reader never made. This pins the rule down at the
//! core, where every client gets it.

use kokogram_client_core::Core;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Server {
    child: Child,
    url: String,
    dir: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn start_server(tag: &str) -> Server {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../server");
    let dir = std::env::temp_dir().join(format!("kokogram-vis-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a port to try");
        let p = l.local_addr().map(|a| a.port()).unwrap_or(0);
        drop(l);
        p
    };
    let child = Command::new("bun")
        .arg(root.join("src/main.ts"))
        .env("KOKOGRAM_BIND", format!("127.0.0.1:{port}"))
        .env("KOKOGRAM_DB", dir.join("server.db"))
        .stdout(Stdio::null())
        .stderr(Stdio::from(std::fs::File::create(dir.join("server.log")).unwrap()))
        .spawn()
        .expect("bun must be installed to run this test");
    let url = format!("http://127.0.0.1:{port}");
    let up = Instant::now();
    loop {
        if ureq::get(&format!("{url}/healthz")).call().is_ok() {
            break;
        }
        assert!(up.elapsed() < Duration::from_secs(60), "server did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    Server { child, url, dir }
}

fn client(srv: &Server, name: &str) -> Core {
    let c = Core::open(None, false).unwrap();
    c.block_on(c.sign_in(srv.url.clone(), name.into(), "correct horse battery".into(), true, Some("phone".into()))).unwrap();
    let start = Instant::now();
    while !c.is_online() {
        assert!(start.elapsed() < Duration::from_secs(30), "socket");
        std::thread::sleep(Duration::from_millis(40));
    }
    c
}

#[test]
fn a_message_that_arrives_while_the_app_is_off_screen_is_not_marked_read() {
    let srv = start_server("visible");
    let alice = client(&srv, "alicevis");
    let bob = client(&srv, "bobvis");
    let a_chat = alice.block_on(alice.open_chat("bobvis")).unwrap();
    let b_chat = bob.block_on(bob.open_chat("alicevis")).unwrap();

    // The chat is open and the app is on screen: the first message is read, and the receipt says so.
    alice.set_visible(true);
    alice.set_foreground(Some(a_chat));
    bob.send(b_chat, "first, seen", None).unwrap();
    let start = Instant::now();
    while bob.peer_read(b_chat).is_none() {
        assert!(start.elapsed() < Duration::from_secs(30), "the first message was never marked read");
        std::thread::sleep(Duration::from_millis(100));
    }
    let after_first = bob.peer_read(b_chat);

    // Now the app goes off screen with the chat still open, the way a phone does when it is pocketed.
    alice.set_visible(false);
    alice.set_foreground(None);
    bob.send(b_chat, "second, unseen", None).unwrap();
    let start = Instant::now();
    while alice.cached(a_chat, None, 50).len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(30), "the second message never arrived");
        std::thread::sleep(Duration::from_millis(50));
    }
    // The app's model marks the open chat read whenever it reloads, and it reloads when a message arrives - which is
    // exactly the path that told the other person a pocketed phone had read their message.
    alice.mark_read(a_chat);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        bob.peer_read(b_chat),
        after_first,
        "the app told the other person a message was read while it was off screen",
    );

    // Back on screen, and the same message is read for real.
    alice.set_visible(true);
    alice.set_foreground(Some(a_chat));
    let start = Instant::now();
    while bob.peer_read(b_chat) == after_first {
        assert!(start.elapsed() < Duration::from_secs(20), "the receipt never arrived once the app was back");
        std::thread::sleep(Duration::from_millis(100));
    }
}
