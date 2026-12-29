//! A message the server refuses: what the client keeps, what it drops, and what a screen is left holding.
//!
//! A phone probe once found three settings calls entering the core and never coming back, after which nothing at
//! all arrived from the server. This asks the same question of the core on its own: pin, mute, archive, block, and
//! then does a message from the other account still arrive. It never hung, which is what narrowed the stall to the
//! process around the core rather than the core - and it stays as the guard that keeps it that way.
//!
//! The body runs on its own thread with a watchdog so a hang is a named failure that says which step stopped,
//! not a test that sits there until the harness kills it.

use kokogram_client_core::{Core, Event};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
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
    let dir = std::env::temp_dir().join(format!("kokogram-repro-{tag}-{}", std::process::id()));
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

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(start.elapsed() < Duration::from_secs(30), "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn client(srv: &Server, name: &str, device: &str) -> Core {
    let c = Core::open(None, false).unwrap();
    c.block_on(c.sign_in(srv.url.clone(), name.into(), "correct horse battery".into(), true, Some(device.into()))).unwrap();
    wait_for("socket", || c.is_online());
    c
}

#[test]
fn a_refused_message_is_kept_and_says_it_failed() {
    let srv = start_server("refused");
    let alice = client(&srv, "alicex", "phone");
    let bob = client(&srv, "bobx", "phone");
    let a_chat = alice.block_on(alice.open_chat("bobx")).unwrap();
    bob.block_on(bob.open_chat("alicex")).unwrap();

    // Alice blocks bob. His next message is refused, which is the ordinary way a send fails for a reason that will not
    // change by itself.
    alice.block_on(alice.block("bobx")).unwrap();

    let mut events = bob.subscribe();
    let client_id = bob.send(a_chat, "this will be refused", None).unwrap();

    let start = Instant::now();
    let mut refused = None;
    while start.elapsed() < Duration::from_secs(20) {
        match events.try_recv() {
            Ok(Event::SendFailed { client_id: id, message, .. }) => { refused = Some((id, message)); break; }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let (failed_id, why) = refused.expect("a refused send must be reported to the app, not swallowed");
    assert_eq!(failed_id, client_id, "the failure must name the message it is about");

    // The message a person wrote is still there to be shown, marked, and not queued for a retry of its own. Before this,
    // the row was deleted: the composer had already cleared, so the words were gone and only a banner said so.
    let out = bob.outbox(Some(a_chat));
    let kept = out.iter().find(|o| o.client_id == client_id).expect("a refused message must stay in the outbox so the screen can show it");
    assert!(kept.failed, "it has to be marked, or the screen cannot tell it apart from one still on its way ({why})");
    assert!(bob.cached(a_chat, None, 50).iter().all(|m| m.client_id != client_id), "nothing that was refused is in the chat as if it had arrived");

    // A person who tries again gets a real attempt: unblock, retry, and the message lands.
    alice.block_on(alice.unblock("bobx")).unwrap();
    assert!(bob.retry_send(&client_id), "retrying a refused message must be possible");
    let start = Instant::now();
    loop {
        if bob.cached(a_chat, None, 50).iter().any(|m| m.client_id == client_id) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "the retried message never landed");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(bob.outbox(Some(a_chat)).iter().all(|o| o.client_id != client_id), "a delivered message leaves the outbox");
}

/// The tap is the same path that lost the message the first time, so a retry that fails again has to leave it exactly
/// where it was: still on the screen, still marked. A failed retry that cleared the row would move the defect rather than
/// remove it, and a person would lose a paragraph by tapping the thing offered to save it.
#[test]
fn a_retry_that_is_refused_again_keeps_the_message_and_the_flag() {
    let srv = start_server("refusedtwice");
    let alice = client(&srv, "alicey", "phone");
    let bob = client(&srv, "boby", "phone");
    let a_chat = alice.block_on(alice.open_chat("boby")).unwrap();
    bob.block_on(bob.open_chat("alicey")).unwrap();
    alice.block_on(alice.block("boby")).unwrap();

    let mut events = bob.subscribe();
    let client_id = bob.send(a_chat, "refused twice", None).unwrap();
    let wait_failed = |events: &mut tokio::sync::broadcast::Receiver<Event>| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            match events.try_recv() {
                Ok(Event::SendFailed { client_id: id, .. }) if id == client_id => return true,
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        false
    };
    assert!(wait_failed(&mut events), "the first refusal must be reported");

    // Tap while alice still has bob blocked.
    assert!(bob.retry_send(&client_id), "a refused message must be retryable");
    assert!(wait_failed(&mut events), "the second refusal must be reported too");

    let out = bob.outbox(Some(a_chat));
    let kept = out.iter().find(|o| o.client_id == client_id).expect("a retry that fails again must not take the message with it");
    assert!(kept.failed, "it has to be marked again, or the screen would show it as still on its way");
    assert_eq!(kept.content, "refused twice", "the words survive the second refusal");
}

/// The same refusal, but after the two have talked before, which is the shape the published app was in: the sender
/// already holds a session with the other person, so nothing has to be fetched to seal the message. On v0.12.22 that
/// send was prepared with no envelope at all, completed as if delivered, and the chat drew the words as sent.
#[test]
fn a_refusal_after_they_have_talked_before_still_says_it_failed() {
    let srv = start_server("refusedafter");
    let alice = client(&srv, "alicez", "phone");
    let bob = client(&srv, "bobz", "phone");
    let a_chat = alice.block_on(alice.open_chat("bobz")).unwrap();
    bob.block_on(bob.open_chat("alicez")).unwrap();

    // They talk first: bob has a session with alice and a device list for her.
    bob.send(a_chat, "before the block", None).unwrap();
    wait_for("the first message lands", || alice.cached(a_chat, None, 50).iter().any(|m| m.content == "before the block"));

    alice.block_on(alice.block("bobz")).unwrap();

    let mut events = bob.subscribe();
    let client_id = bob.send(a_chat, "this message will be refused", None).unwrap();
    let start = Instant::now();
    let mut refused = None;
    while start.elapsed() < Duration::from_secs(20) {
        match events.try_recv() {
            Ok(Event::SendFailed { client_id: id, message, .. }) => { refused = Some((id, message)); break; }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let (failed_id, why) = refused.expect("a refusal after an earlier conversation must still be reported to the app");
    assert_eq!(failed_id, client_id);
    let kept = bob.outbox(Some(a_chat)).into_iter().find(|o| o.client_id == client_id).expect("the refused message stays in the outbox");
    assert!(kept.failed, "it must be marked, not drawn as delivered ({why})");
}
