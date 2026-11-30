//! Fills a fresh server with a small conversation so screenshots and demos have real content.
//! usage: demo_seed http://127.0.0.1:8080 /path/to/alice/data-dir
use kokogram_client_core::Core;
use std::time::Duration;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (url, dir) = (a[1].clone(), a[2].clone());
    let alice = Core::open(Some(&dir), true).unwrap();
    let bob = Core::open(None, true).unwrap();
    let carol = Core::open(None, true).unwrap();
    for (c, n) in [(&alice, "alice"), (&bob, "bob"), (&carol, "carol")] {
        c.sign_in(url.clone(), n.into(), "password123".into(), true, Some("demo".into())).await.unwrap();
    }
    let ab = alice.open_chat("bob").await.unwrap();
    let ac = alice.open_chat("carol").await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let script: [(&Core, i64, &str); 8] = [
        (&alice, ab, "Welcome to Kokogram. One to one chats and a note to self, nothing else."),
        (&bob, ab, "No servers, no channels. Nice and quiet."),
        (&alice, ab, "Messages carry client ids, the server dedupes, and the client resumes from the last id it saw."),
        (&bob, ab, "Typing from my phone on a train, offline messages go out when the signal returns."),
        (&alice, ac, "Core is Rust, desktop is iced, Android is Compose over the same core."),
        (&carol, ac, "Tests pass against a real server, including killing it mid-session."),
        (&alice, ac, "Ship it?"),
        (&carol, ac, "Ship it."),
    ];
    for (c, ch, t) in script {
        c.send(ch, t, None).unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    alice.set_foreground(Some(ab));
    tokio::time::sleep(Duration::from_millis(500)).await;
    println!("seeded chats {ab} {ac}");
}
