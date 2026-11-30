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
        c.sign_in(url.clone(), n.into(), "password123".into(), true).await.unwrap();
    }
    let sid = alice.create_server("Kokogram HQ").await.unwrap();
    alice.create_channel(sid, "dev").await.unwrap();
    alice.create_channel(sid, "random").await.unwrap();
    let code = alice.create_invite(sid).await.unwrap();
    bob.join_server(&code).await.unwrap();
    carol.join_server(&code).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let st = alice.state().unwrap();
    let general = st.servers[0].channels[0].id;
    let dev = st.servers[0].channels[1].id;
    let script: [(&Core, i64, &str); 9] = [
        (&alice, general, "Welcome to Kokogram. Usernames only, no profiles."),
        (&bob, general, "Joined with the invite code. Server idle RAM is 4 MB, nice."),
        (&carol, general, "Does it resume after a reconnect?"),
        (&alice, general, "Yes. Messages carry client ids, the server dedupes, and the client resumes from the last id it saw."),
        (&bob, general, "@alice can you add me to the dev channel notes?"),
        (&carol, general, "Typing from my phone on a train, offline messages go out when the signal returns."),
        (&alice, dev, "Core is Rust, desktop is iced, Android will be Compose over the same core."),
        (&bob, dev, "Tests pass against a real server, including killing it mid-session."),
        (&carol, dev, "Ship it."),
    ];
    for (c, ch, t) in script {
        c.send(ch, t, None).unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    alice.set_foreground(Some(general));
    tokio::time::sleep(Duration::from_millis(500)).await;
    println!("seeded server {sid}, channels {general} {dev}");
}
