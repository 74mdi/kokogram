//! The settings calls a chat sheet makes, exercised the way the phone makes them.
//!
//! A phone probe once found three settings calls entering the core and never coming back, after which nothing at
//! all arrived from the server. This asks the same question of the core on its own: pin, mute, archive, block, and
//! then does a message from the other account still arrive. It never hung, which is what narrowed the stall to the
//! process around the core rather than the core - and it stays as the guard that keeps it that way.
//!
//! The body runs on its own thread with a watchdog so a hang is a named failure that says which step stopped,
//! not a test that sits there until the harness kills it.

use kokogram_client_core::Core;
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
fn a_row_of_settings_calls_leaves_delivery_working() {
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let note = |s: &str| {
            let _ = tx.send(s.to_string());
        };
        let srv = start_server("settings");
        note("signed in two accounts");
        let alice = client(&srv, "aliceflags", "phone");
        let bob = client(&srv, "bobflags", "phone");
        let chat = alice.block_on(alice.open_chat("bobflags")).unwrap();
        bob.block_on(bob.open_chat("aliceflags")).unwrap();

        // What the sheet does when a chat is pinned, muted and archived: one call each, in a row, on the thread
        // that called in.
        for (i, call) in [
            (1, (Some(true), None, None)),
            (2, (None, Some(true), None)),
            (3, (None, None, Some(true))),
        ] {
            note(&format!("settings call {i} (pin/mute/archive)"));
            let start = Instant::now();
            let r = alice.block_on(alice.set_chat_flags(chat, call.0, call.1, call.2));
            note(&format!("settings call {i} returned {r:?} after {:?}", start.elapsed()));
            assert!(r.is_ok(), "settings call {i} failed: {r:?}");
        }

        // Block someone other than the account whose message we then wait for: blocking bob would make the
        // server refuse his message and the delivery check would be testing the block instead.
        client(&srv, "carolflags", "phone");
        note("block a person");
        let start = Instant::now();
        let r = alice.block_on(alice.block("carolflags"));
        note(&format!("block returned {r:?} after {:?}", start.elapsed()));
        assert!(r.is_ok(), "block failed: {r:?}");

        // The other half of the finding: after those calls the phone received nothing at all.
        note("bob sends a message and alice receives it");
        let bob_chat = bob.block_on(bob.open_chat("aliceflags")).unwrap();
        bob.send(bob_chat, "after the switches", None).unwrap();
        let start = Instant::now();
        loop {
            let got = alice.cached(chat, None, 50);
            if got.iter().any(|m| m.content.contains("after the switches")) {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "the message never arrived: the core is not delivering anything after the settings calls");
            std::thread::sleep(Duration::from_millis(200));
        }
        note("done");
    });

    let deadline = Instant::now() + Duration::from_secs(90);
    let mut last = "nothing yet".to_string();
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(s) if s == "done" => return,
            Ok(s) => last = s,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => panic!("the work thread died after: {last}"),
        }
        assert!(Instant::now() < deadline, "stuck at: {last} (last step reached above). A settings call that does not return is the defect.");
    }
}

/// The phone's three clicks are not sequential from the core's point of view: each call never returns, so by the
/// third click three of them are in flight at once. This is that shape.
#[test]
fn three_settings_calls_at_once_leave_delivery_working() {
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let srv = start_server("settings2");
        let alice = client(&srv, "aliceflags2", "phone");
        let bob = client(&srv, "bobflags2", "phone");
        let chat = alice.block_on(alice.open_chat("bobflags2")).unwrap();
        bob.block_on(bob.open_chat("aliceflags2")).unwrap();
        let _ = tx.send("signed in, chat open".into());

        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
        let mut handles = Vec::new();
        for (i, call) in [
            (1, (Some(true), None, None)),
            (2, (None, Some(true), None)),
            (3, (None, None, Some(true))),
        ] {
            let a = alice.clone();
            let b = barrier.clone();
            let t = tx.clone();
            handles.push(std::thread::spawn(move || {
                b.wait();
                let start = Instant::now();
                let r = a.block_on(a.set_chat_flags(chat, call.0, call.1, call.2));
                let _ = t.send(format!("call {i} returned {r:?} after {:?}", start.elapsed()));
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let _ = tx.send("all three returned".into());

        let bob_chat = bob.block_on(bob.open_chat("aliceflags2")).unwrap();
        bob.send(bob_chat, "after the switches", None).unwrap();
        let start = Instant::now();
        loop {
            if alice.cached(chat, None, 50).iter().any(|m| m.content.contains("after the switches")) {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "the message never arrived after three concurrent settings calls");
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = tx.send("done".into());
    });

    let deadline = Instant::now() + Duration::from_secs(90);
    let mut last = "nothing yet".to_string();
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(s) if s == "done" => return,
            Ok(s) => last = s,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => panic!("the work thread died after: {last}"),
        }
        assert!(Instant::now() < deadline, "stuck at: {last}");
    }
}
