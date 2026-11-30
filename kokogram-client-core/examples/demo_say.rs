//! Sends messages as an existing user, for live demos: demo_say URL USER CHAT_ID TEXT [REPLY_TO_ID] [COUNT]
//! COUNT sends "TEXT 1" .. "TEXT COUNT"; REPLY_TO_ID makes the last one a reply.
use kokogram_client_core::Core;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    let c = Core::open(None, true).unwrap();
    c.sign_in(a[1].clone(), a[2].clone(), "password123".into(), false, Some("demo".into())).await.unwrap();
    let ch = a[3].parse().unwrap();
    let reply = a.get(5).and_then(|r| r.parse().ok());
    let count: usize = a.get(6).and_then(|n| n.parse().ok()).unwrap_or(1);
    for i in 1..=count {
        let last = i == count;
        let text = if count > 1 { format!("{} {i}", a[4]) } else { a[4].clone() };
        c.send(ch, &text, if last { reply } else { None }).unwrap();
        // The server rate limits bursts, so pace a flood.
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
}
