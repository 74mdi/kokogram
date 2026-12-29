// The other device in a drive of the recovery sentence: an account with no window that makes the recovery phrase and,
// after the desktop has signed in as a second device, uses it to recover the account.
//
// The sentence under test is the desktop's: "Recovery signs other devices out." What the desktop shows when that happens
// is the thing a picture can answer and a test assertion cannot.
//
// Usage: recover-account <server> <user> <wait-seconds>
//   signs up <user>, prints the phrase, waits for the desktop to sign in, then recovers the account with a new password.
use std::time::Duration;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: recover-account <server> <user> <wait-seconds>");
        std::process::exit(2);
    }
    let (server, user, wait) = (args[1].clone(), args[2].clone(), args[3].parse::<u64>().unwrap_or(20));

    let dir = format!("/tmp/recover-account-{user}");
    std::fs::create_dir_all(&dir).unwrap();
    let core = kokogram_client_core::Core::open(Some(&dir), false).expect("open the core");
    core.sign_in(server.clone(), user.clone(), "password123".into(), true, Some("laptop".into()))
        .await
        .expect("sign up");
    let phrase = core.recovery_phrase().expect("sign-up makes a phrase");
    core.confirm_recovery_saved();
    println!("phrase: {phrase}");
    println!("waiting {wait}s for the desktop to sign in as the second device");
    tokio::time::sleep(Duration::from_secs(wait)).await;

    core.recover_account(server, user.clone(), phrase, "brand new password".into(), Some("recovered".into()))
        .await
        .expect("recover the account");
    println!("recovered: the account now has a new password and the other device is signed out");
}
