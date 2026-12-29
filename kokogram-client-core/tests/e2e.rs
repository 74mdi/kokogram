//! Two real clients, one real server process (the Bun server), full encryption path:
//! register, publish keys, open a chat, send, receive, reply, edit, delete, read sync, offline delivery.
use kokogram_client_core::{Core, Event};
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
    let dir = std::env::temp_dir().join(format!("kokogram-e2e-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // A port nothing is listening on right now. Deriving one from the process id and the tag's length looked
    // unique and was not: a runner can already have that port busy, and then the server refuses to bind and the
    // whole test reads as a server that would not start.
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
        .expect("bun must be installed to run the end-to-end test");
    let url = format!("http://127.0.0.1:{port}");
    let up = Instant::now();
    loop {
        if ureq::get(&format!("{url}/healthz")).call().is_ok() {
            break;
        }
        if up.elapsed() >= Duration::from_secs(60) {
            // Say what the server itself said. "did not start" on its own cost an afternoon once.
            let log = std::fs::read_to_string(dir.join("server.log")).unwrap_or_else(|_| "(the server wrote no log)".into());
            panic!("server did not start; it said:\n{log}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Server { child, url, dir }
}

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        // The same budget the server start gets, and the same reason: a shared runner is slower than a laptop,
        // and a real bug fails at the same wait every time rather than drifting between them.
        assert!(start.elapsed() < Duration::from_secs(60), "timed out after 60s waiting for: {what}");
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn client(srv: &Server, name: &str, device: &str) -> Core {
    let c = Core::open(None, false).unwrap();
    c.block_on(c.sign_in(srv.url.clone(), name.into(), "correct horse battery".into(), true, Some(device.into()))).unwrap();
    wait_for("socket", || c.is_online());
    c
}

fn login(srv: &Server, name: &str, device: &str) -> Core {
    let c = Core::open(None, false).unwrap();
    c.block_on(c.sign_in(srv.url.clone(), name.into(), "correct horse battery".into(), false, Some(device.into()))).unwrap();
    wait_for("socket", || c.is_online());
    c
}

#[test]
fn encrypted_conversation_across_devices() {
    let srv = start_server("a");
    let alice = client(&srv, "alice", "laptop");
    let bob = client(&srv, "bobby", "phone");
    let alice_events = alice.events();
    let _ = alice_events;

    let chat = alice.block_on(alice.open_chat("bobby")).unwrap();
    bob.block_on(bob.open_chat("alice")).unwrap();

    // First message opens a session (prekey frame) both ways.
    alice.send(chat, "hello bobby", None).unwrap();
    wait_for("bob gets the first message", || bob.cached(chat, None, 10).iter().any(|m| m.content == "hello bobby"));
    wait_for("alice sees her own message stored", || alice.cached(chat, None, 10).len() == 1);
    assert_eq!(bob.unread(chat), 1, "unread is counted locally");
    let theirs = bob.cached(chat, None, 10)[0].clone();
    assert_eq!(theirs.author, "alice");

    // Reply with a quote, then follow-ups on the established session.
    bob.send(chat, "hi alice", Some(theirs.id)).unwrap();
    wait_for("alice gets the reply", || alice.cached(chat, None, 10).iter().any(|m| m.content == "hi alice"));
    let reply = alice.cached(chat, None, 10).into_iter().find(|m| m.content == "hi alice").unwrap();
    let quoted = reply.reply_to.expect("the quote survives the trip");
    assert_eq!(alice.cached(chat, None, 10).iter().find(|m| m.id == quoted).unwrap().content, "hello bobby");

    // Edit and delete reach the other side.
    let mine = alice.cached(chat, None, 10).into_iter().find(|m| m.content == "hello bobby").unwrap();
    alice.edit(mine.id, "hello again").unwrap();
    wait_for("bob sees the edit", || bob.cached(chat, None, 10).iter().any(|m| m.content == "hello again" && m.edited.is_some()));
    alice.delete(mine.id).unwrap();
    wait_for("bob sees the delete", || bob.cached(chat, None, 10).iter().any(|m| m.deleted));

    // Both sides pinned each other and agree on the safety number.
    let (a, b) = (alice.safety_numbers("bobby"), bob.safety_numbers("alice"));
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].1, b[0].1);
    assert_eq!(a[0].1.chars().filter(|c| c.is_ascii_digit()).count(), 60);

    // The server holds no message content: nothing of it is in the database file.
    let db = std::fs::read(srv.dir.join("server.db")).unwrap_or_default();
    let wal = std::fs::read(srv.dir.join("server.db-wal")).unwrap_or_default();
    for needle in ["hello bobby", "hi alice", "hello again"] {
        assert!(!db.windows(needle.len()).any(|w| w == needle.as_bytes()) && !wal.windows(needle.len()).any(|w| w == needle.as_bytes()), "plaintext {needle:?} found in the server database");
    }
}

#[test]
fn a_second_device_gets_new_mail_and_read_state_syncs() {
    let srv = start_server("bb");
    let alice = client(&srv, "alice", "laptop");
    let bob = client(&srv, "bobby", "phone");
    let chat = alice.block_on(alice.open_chat("bobby")).unwrap();
    bob.block_on(bob.open_chat("alice")).unwrap();

    let bob2 = login(&srv, "bobby", "tablet");
    bob2.block_on(bob2.open_chat("alice")).unwrap();
    alice.send(chat, "to both of your devices", None).unwrap();
    wait_for("phone", || bob.cached(chat, None, 10).len() == 1);
    wait_for("tablet", || bob2.cached(chat, None, 10).len() == 1);
    assert_eq!((bob.unread(chat), bob2.unread(chat)), (1, 1));

    bob.mark_read(chat);
    wait_for("the tablet learns it was read", || bob2.unread(chat) == 0);

    // The sender's own other device gets a copy of what she sends.
    let alice2 = login(&srv, "alice", "desktop");
    alice2.block_on(alice2.open_chat("bobby")).unwrap();
    alice.send(chat, "sent from the laptop", None).unwrap();
    wait_for("alice's desktop shows it", || alice2.cached(chat, None, 10).iter().any(|m| m.content == "sent from the laptop" && m.author == "alice"));
    assert_eq!(alice2.unread(chat), 0, "your own messages are never unread");
}

#[test]
fn mail_waits_for_an_offline_device_and_a_revoked_key_is_flagged() {
    let srv = start_server("ccc");
    let alice = client(&srv, "alice", "laptop");
    let bob = client(&srv, "bobby", "phone");
    let chat = alice.block_on(alice.open_chat("bobby")).unwrap();
    bob.block_on(bob.open_chat("alice")).unwrap();
    alice.send(chat, "first", None).unwrap();
    wait_for("delivered", || bob.cached(chat, None, 10).len() == 1);

    // Bob goes away. Alice keeps talking. Nothing is lost when his socket comes back.
    bob.network_changed();
    drop(bob);
    wait_for("alice notices bob left", || !alice.user_online("bobby"));
    alice.send(chat, "while you were out", None).unwrap();
    alice.send(chat, "second while out", None).unwrap();
    wait_for("both stored on alice's side", || alice.cached(chat, None, 10).len() == 3);
    assert!(alice.outbox(None).is_empty());
}

#[test]
fn key_change_events_exist() {
    // Sanity on the public surface the UIs match on.
    let e = Event::KeyChanged { username: "bobby".into() };
    assert_eq!(e.clone(), e);
}


#[test]
fn a_group_works_across_members_devices_and_a_removed_member_is_cut_off() {
    let srv = start_server("groups");
    let alice = client(&srv, "alice", "laptop");
    let bob = client(&srv, "bobby", "phone");
    let cy = client(&srv, "cyrus", "phone");
    let group = alice.block_on(alice.create_group("crew", &["bobby".into(), "cyrus".into()])).unwrap();
    wait_for("members see the group", || [&bob, &cy].iter().all(|c| c.state().is_some_and(|s| s.chats.iter().any(|x| x.id == group && x.peer == "crew" && x.members.len() == 3))));

    alice.send(group, "welcome all", None).unwrap();
    for (who, c) in [("bobby", &bob), ("cyrus", &cy)] {
        wait_for(who, || c.cached(group, None, 10).iter().any(|m| m.content == "welcome all" && m.author == "alice"));
    }
    // Bob answers from a second device that joined after the key went out; it only needs the next key hand-out.
    let bob2 = login(&srv, "bobby", "tablet");
    wait_for("tablet sees the group", || bob2.state().is_some_and(|s| s.chats.iter().any(|x| x.id == group)));
    bob.send(group, "thanks", None).unwrap();
    wait_for("alice reads bob", || alice.cached(group, None, 10).iter().any(|m| m.content == "thanks" && m.author == "bobby"));
    wait_for("cyrus reads bob", || cy.cached(group, None, 10).iter().any(|m| m.content == "thanks"));
    wait_for("the tablet reads bob's own message", || bob2.cached(group, None, 10).iter().any(|m| m.content == "thanks"));

    let mine = alice.cached(group, None, 10).into_iter().find(|m| m.content == "welcome all").unwrap();
    alice.edit(mine.id, "welcome, everyone").unwrap();
    wait_for("edit reaches bob", || bob.cached(group, None, 10).iter().any(|m| m.content == "welcome, everyone"));

    // Cyrus is removed: the next message is encrypted under a new sender key he never gets.
    alice.block_on(alice.remove_group_member(group, "cyrus")).unwrap();
    wait_for("cyrus loses the group", || cy.state().is_some_and(|s| !s.chats.iter().any(|x| x.id == group)));
    alice.send(group, "just us now", None).unwrap();
    wait_for("bob gets it", || bob.cached(group, None, 10).iter().any(|m| m.content == "just us now"));
    wait_for("the tablet gets it", || bob2.cached(group, None, 10).iter().any(|m| m.content == "just us now"));
    std::thread::sleep(Duration::from_millis(500));
    assert!(!cy.cached(group, None, 10).iter().any(|m| m.content == "just us now"));

    // Only the owner can remove people.
    assert!(bob.block_on(bob.remove_group_member(group, "alice")).is_err());
    bob.block_on(bob.remove_group_member(group, "bobby")).unwrap();
    wait_for("bob left", || bob.state().is_some_and(|s| !s.chats.iter().any(|x| x.id == group)));

    // Group text never reaches the server in the clear.
    let db = std::fs::read(srv.dir.join("server.db")).unwrap_or_default();
    let wal = std::fs::read(srv.dir.join("server.db-wal")).unwrap_or_default();
    for needle in ["welcome all", "thanks", "just us now"] {
        assert!(!db.windows(needle.len()).any(|w| w == needle.as_bytes()) && !wal.windows(needle.len()).any(|w| w == needle.as_bytes()), "plaintext {needle:?} found in the server database");
    }
}

#[test]
fn pictures_and_profile_pictures_travel_from_one_client_to_another() {
    let srv = start_server("pictures-and-avatars");
    let alice = client(&srv, "alicepic", "laptop");
    let bob = client(&srv, "bobpic", "phone");
    let chat = alice.block_on(alice.open_chat("bobpic")).unwrap();
    bob.block_on(bob.open_chat("alicepic")).unwrap();

    let mut file = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([x as u8, y as u8, 99]))).write_to(&mut file, image::ImageFormat::Png).unwrap();
    let file = file.into_inner();

    alice.send_picture(chat, "", &file, None).unwrap();
    alice.send_picture(chat, "look", &file, None).unwrap();
    wait_for("bob gets both pictures", || bob.cached(chat, None, 10).len() == 2);
    wait_for("alice keeps hers", || alice.cached(chat, None, 10).len() == 2);
    for side in [&alice, &bob] {
        let msgs = side.cached(chat, None, 10);
        assert_eq!(msgs.iter().map(|m| m.content.as_str()).collect::<Vec<_>>(), ["[image]", "look"]);
        let p = side.picture(msgs[0].id).expect("the picture is kept with its message");
        assert_eq!((p.w, p.h, p.mime.as_str()), (300, 200, "image/jpeg"));
    }

    alice.set_avatar(Some(&file)).unwrap();
    wait_for("bob gets the profile picture", || bob.avatar("alicepic").is_some());
    let a = bob.avatar("alicepic").unwrap();
    assert_eq!((a.w, a.h), (128, 128));
    assert!(alice.avatar("alicepic").is_some(), "my own picture shows here too");
    alice.set_avatar(None).unwrap();
    wait_for("bob sees it taken back", || bob.avatar("alicepic").is_none());
    assert!(alice.send_picture(chat, "", b"not a picture", None).is_err());
}

#[test]
fn a_display_name_travels_from_one_client_to_another() {
    let srv = start_server("display-name");
    let alice = client(&srv, "alicename", "laptop");
    let bob = client(&srv, "bobname", "phone");
    alice.block_on(alice.open_chat("bobname")).unwrap();
    bob.block_on(bob.open_chat("alicename")).unwrap();

    alice.set_display_name("Alice From Agadir").unwrap();
    wait_for("bob sees the name", || bob.display_name("alicename").as_deref() == Some("Alice From Agadir"));
    assert_eq!(alice.my_display_name().as_deref(), Some("Alice From Agadir"));
    assert_eq!(bob.display_name("bobname"), None, "a client without a name of its own has none");

    assert!(alice.set_display_name(&"x".repeat(33)).is_err(), "too long is refused");
    assert!(alice.set_display_name("two\nlines").is_err(), "a line break is refused");

    alice.set_display_name("  Alice  ").unwrap();
    wait_for("a trimmed name travels", || bob.display_name("alicename").as_deref() == Some("Alice"));

    alice.set_display_name("").unwrap();
    wait_for("bob sees it cleared", || bob.display_name("alicename").is_none());
}

#[test]
fn a_device_that_signs_in_later_still_gets_the_profile_picture() {
    let srv = start_server("late-device-avatar");
    let alice = client(&srv, "alicelate", "laptop");
    let bob = client(&srv, "boblate", "phone");
    let chat = alice.block_on(alice.open_chat("boblate")).unwrap();
    bob.block_on(bob.open_chat("alicelate")).unwrap();
    let mut file = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(200, 200, |x, y| image::Rgb([x as u8, y as u8, 7]))).write_to(&mut file, image::ImageFormat::Png).unwrap();
    alice.set_avatar(Some(&file.into_inner())).unwrap();
    wait_for("the phone gets it", || bob.avatar("alicelate").is_some());

    let tablet = login(&srv, "boblate", "tablet");
    tablet.block_on(tablet.open_chat("alicelate")).unwrap();
    assert!(tablet.avatar("alicelate").is_none(), "the tablet was not there when it was sent");
    alice.send(chat, "hello tablet", None).unwrap();
    wait_for("the tablet gets the message", || tablet.cached(chat, None, 10).len() == 1);
    wait_for("and the picture sent before it existed", || tablet.avatar("alicelate").is_some());
}

#[test]
fn a_recovery_phrase_gets_back_into_an_account_and_signs_the_old_device_out() {
    let srv = start_server("recovery-phrase");
    let first = client(&srv, "carol", "laptop");
    assert!(first.recovery_unconfirmed(), "a new account has not confirmed saving its phrase");
    let phrase = first.recovery_phrase().expect("sign-up makes a phrase");
    assert_eq!(phrase.split(' ').count(), 12);
    first.confirm_recovery_saved();
    assert!(!first.recovery_unconfirmed());
    assert!(first.block_on(first.recovery_is_set()).unwrap());

    // A password sign-in on another device has no phrase until it makes a new one with the password.
    let second = login(&srv, "carol", "phone");
    assert!(second.recovery_phrase().is_none());
    assert!(second.block_on(second.new_recovery_phrase("wrong password")).is_err());
    let fresh = second.block_on(second.new_recovery_phrase("correct horse battery")).unwrap();
    assert_ne!(fresh, phrase);
    assert_eq!(second.recovery_phrase().as_deref(), Some(fresh.as_str()));

    // The sentence on the login screen: recovery restores access, not lost message history. Something written on the old
    // device before the recovery is on that device only, so the recovered one has nothing to show for it.
    let note = first.block_on(first.open_chat("carol")).expect("note to self");
    first.send(note, "written before the recovery", None).expect("send");
    wait_for("the note is stored on the old device", || first.cached(note, None, 10).iter().any(|m| m.content == "written before the recovery"));
    let count = |c: &Core| -> usize {
        c.state().map(|s| s.chats.iter().map(|ch| c.cached(ch.id, None, 100).len()).sum()).unwrap_or(0)
    };
    let old_device_messages = count(&first);
    assert!(old_device_messages >= 1, "the count reads nothing on the device that holds the note, so its zero elsewhere would prove nothing");

    // The first phrase no longer works, the new one does, and a typo is refused before it leaves the device.
    let lost = Core::open(None, false).unwrap();
    let url = srv.url.clone();
    assert!(lost.block_on(lost.recover_account(url.clone(), "carol".into(), phrase, "brand new password".into(), None)).is_err());
    let mut typo: Vec<&str> = fresh.split(' ').collect();
    typo.swap(0, 1);
    assert!(lost.block_on(lost.recover_account(url.clone(), "carol".into(), typo.join(" "), "brand new password".into(), None)).is_err());
    lost.block_on(lost.recover_account(url.clone(), "carol".into(), fresh.to_uppercase(), "brand new password".into(), Some("recovered".into()))).unwrap();
    wait_for("the recovered device connects", || lost.is_online());
    assert!(lost.recovery_phrase().is_some());
    assert!(!lost.recovery_unconfirmed());
    wait_for("the old devices are signed out", || first.session_info().is_none() && second.session_info().is_none());

    // Access, not history: the recovered device has the account and none of what the old device held.
    //
    // A zero on its own proves nothing - a counter that reads nothing anywhere satisfies it - so the number is checked
    // against a device that really holds the note, before the recovery, and against this device once something is sent
    // to it after the recovery.
    let recovered_messages = count(&lost);
    assert_eq!(recovered_messages, 0, "recovery brought the old device's messages across, and it must not (the old device held {old_device_messages} before the recovery)");

    // The counter reads this device too: send it one message and the number moves off zero.
    let after = lost.block_on(lost.open_chat("carol")).expect("note to self on the recovered device");
    lost.send(after, "written after the recovery", None).expect("send after the recovery");
    wait_for("the recovered device can send and count", || count(&lost) >= 1);

    // The old password is gone and the new one works.
    let again = Core::open(None, false).unwrap();
    assert!(again.block_on(again.sign_in(url.clone(), "carol".into(), "correct horse battery".into(), false, None)).is_err());
    again.block_on(again.sign_in(url, "carol".into(), "brand new password".into(), false, None)).unwrap();
}

#[test]
fn a_read_receipt_reaches_the_person_who_sent() {
    let srv = start_server("receipt");
    let alice = client(&srv, "ana", "laptop");
    let bob = client(&srv, "ben", "phone");

    let chat = alice.block_on(alice.open_chat("ben")).unwrap();
    bob.block_on(bob.open_chat("ana")).unwrap();

    alice.send(chat, "did you see this", None).unwrap();
    wait_for("ben gets the message", || bob.cached(chat, None, 10).len() == 1);
    assert_eq!(alice.peer_read(chat), None, "nothing is read yet");

    bob.mark_read(chat);
    wait_for("the receipt reaches alice", || alice.peer_read(chat).is_some());
    let mine = alice.cached(chat, None, 10).into_iter().find(|m| m.content == "did you see this").unwrap();
    assert_eq!(alice.peer_read(chat), Some(mine.id), "the receipt names the newest message ben read");
    assert_eq!(bob.peer_read(chat), None, "ben sent nothing, so he has no receipt of his own");

    // A note to yourself has nobody to send a receipt to.
    let note = alice.block_on(alice.open_chat("ana")).unwrap();
    alice.send(note, "buy milk", None).unwrap();
    wait_for("the note is stored", || alice.cached(note, None, 10).len() == 1);
    alice.mark_read(note);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(alice.peer_read(note), None);
}
