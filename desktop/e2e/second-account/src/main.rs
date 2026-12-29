// The second person in a drive of the desktop: an account with no window that sends one message and then reports whether
// the desktop marked it read.
//
// `peer_read` is the receipt the desktop sent back for this message, which is the half of the notification question that a
// picture cannot answer: a missing notification is visible, a receipt that should never have been sent is not.
use std::time::Duration;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: second-account <server> <me> <peer> <text>");
        std::process::exit(2);
    }
    let (server, me, peer, text) = (&args[1], &args[2], &args[3], &args[4]);

    let dir = format!("/tmp/second-account-{me}");
    std::fs::create_dir_all(&dir).unwrap();
    let core = kokogram_client_core::Core::open(Some(&dir), false).expect("open the core");
    core.sign_in(server.clone(), me.clone(), "password123".into(), false, Some("second-account".into()))
        .await
        .expect("sign in: the account has to exist already");
    let chat = core.open_chat(peer).await.expect("open the chat");
    let client_id = core.send(chat, text, None).expect("send");

    // The local id of what was just sent, so the receipt can be compared with it.
    let mut id = 0i64;
    for _ in 0..20 {
        if let Some(m) = core.cached(chat, None, 50).into_iter().find(|m| m.client_id == client_id) {
            id = m.id;
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    println!("sent {client_id} to {peer} in chat {chat}, local id {id}");

    let mut read = None;
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if let Some(r) = core.peer_read(chat) {
            if r >= id {
                read = Some(r);
                break;
            }
        }
    }
    match read {
        Some(r) => println!("read: the other side marked message {r} read"),
        None => println!("unread: the other side has not marked it read"),
    }
}
