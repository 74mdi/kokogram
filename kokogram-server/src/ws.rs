use crate::AppState;
use axum::extract::ws::{Message as Ws, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use kokogram_db::DbError;
use kokogram_protocol::{decode, encode, ClientMsg, ServerMsg};
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::Duration;

const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const PING_EVERY: Duration = Duration::from_secs(25);
const OFFLINE_GRACE: Duration = Duration::from_secs(4);
const DEAD_AFTER: Duration = Duration::from_secs(70);

pub async fn upgrade(State(st): State<Arc<AppState>>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(16 * 1024).max_frame_size(16 * 1024).on_upgrade(move |s| session(st, s))
}

/// One Presence frame for each peer that has a live socket right now.
async fn send_snapshot<S>(st: &Arc<AppState>, uid: i64, tx: &mut S) -> bool
where
    S: futures_util::Sink<Ws> + Unpin,
{
    let peers = st.db.peers(uid);
    let ids: Vec<i64> = peers.iter().map(|p| p.0).collect();
    let on = st.hub.online_of(&ids);
    for (id, name) in peers {
        if on.contains(&id) && tx.send(Ws::Binary(encode(&ServerMsg::Presence { username: name, online: true }))).await.is_err() {
            return false;
        }
    }
    true
}

fn err(code: &str, message: &str) -> Ws {
    Ws::Binary(encode(&ServerMsg::Error { code: code.into(), message: message.into() }))
}

fn db_err(e: DbError) -> Ws {
    match e {
        DbError::Invalid(m) => err("invalid", &m),
        DbError::Forbidden => err("forbidden", "forbidden"),
        DbError::NotFound => err("not_found", "not found"),
        DbError::Conflict(m) => err("conflict", &m),
        other => {
            eprintln!("ws db error: {other:?}");
            err("internal", "internal error")
        }
    }
}

async fn session(st: Arc<AppState>, socket: WebSocket) {
    let (mut tx, mut rx) = socket.split();
    // First frame must be Hello with a valid token.
    let hello = tokio::time::timeout(HELLO_TIMEOUT, async {
        while let Some(Ok(m)) = rx.next().await {
            if let Ws::Binary(b) = m {
                return decode::<ClientMsg>(&b).ok();
            }
        }
        None
    })
    .await
    .ok()
    .flatten();
    let (token, last_seen) = match hello {
        Some(ClientMsg::Hello { token, last_seen }) => (token, last_seen),
        _ => {
            let _ = tx.send(err("hello", "expected Hello")).await;
            return;
        }
    };
    let Some((uid, username)) = st.db.user_for_token(&token) else {
        let _ = tx.send(err("auth", "invalid or revoked token")).await;
        return;
    };
    // Register before reading missed messages so nothing falls between the two. Clients dedupe by id.
    let was_online = st.hub.is_online(uid);
    let Some((conn, mut out)) = st.hub.register(uid) else {
        let _ = tx.send(err("busy", "server full")).await;
        return;
    };
    let (missed, gap) = match st.db.since(uid, last_seen) {
        Ok(x) => x,
        Err(_) => (vec![], true),
    };
    let mut ok = tx.send(Ws::Binary(encode(&ServerMsg::Welcome { username: username.clone(), gap }))).await.is_ok();
    if ok {
        ok = send_snapshot(&st, uid, &mut tx).await;
        if !was_online {
            let ids: Vec<i64> = st.db.peers(uid).into_iter().map(|p| p.0).collect();
            st.hub.send(&ids, encode(&ServerMsg::Presence { username: username.clone(), online: true }), None);
        }
    }
    let state_changed = encode(&ServerMsg::StateChanged);
    if ok && !gap {
        for m in missed {
            if tx.send(Ws::Binary(encode(&ServerMsg::New { message: m }))).await.is_err() {
                ok = false;
                break;
            }
        }
    }
    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + PING_EVERY, PING_EVERY);
    let mut last_rx = tokio::time::Instant::now();
    while ok {
        tokio::select! {
            frame = rx.next() => {
                let Some(Ok(frame)) = frame else { break };
                last_rx = tokio::time::Instant::now();
                let bytes = match frame {
                    Ws::Binary(b) => b,
                    Ws::Close(_) => break,
                    _ => continue,
                };
                let reply = handle(&st, uid, &username, conn, &bytes);
                if let Some(r) = reply {
                    if tx.send(r).await.is_err() { break }
                }
            }
            frame = out.recv() => {
                match frame {
                    Some(f) => {
                        if tx.send(Ws::Binary((*f).clone())).await.is_err() { break }
                        // Membership changed: who this user can see changed too, so tell them who is online now.
                        if *f == state_changed && !send_snapshot(&st, uid, &mut tx).await { break }
                    }
                    None => break,
                }
            }
            _ = ping.tick() => {
                if last_rx.elapsed() > DEAD_AFTER { break }
                if tx.send(Ws::Ping(vec![])).await.is_err() { break }
            }
        }
    }
    if st.hub.unregister(uid, conn) {
        // A short grace so a reconnect after a network blip does not flash offline then online.
        let st = st.clone();
        tokio::spawn(async move {
            tokio::time::sleep(OFFLINE_GRACE).await;
            if !st.hub.is_online(uid) {
                let ids: Vec<i64> = st.db.peers(uid).into_iter().map(|p| p.0).collect();
                st.hub.send(&ids, encode(&ServerMsg::Presence { username, online: false }), None);
            }
        });
    }
}

/// Returns a frame for this connection only; broadcasts go through the hub.
fn handle(st: &Arc<AppState>, uid: i64, username: &str, conn: u64, bytes: &[u8]) -> Option<Ws> {
    let msg: ClientMsg = match decode(bytes) {
        Ok(m) => m,
        Err(_) => return Some(err("decode", "bad frame")),
    };
    if !st.limiter.allow(&format!("ws:{uid}"), 20.0, 5.0) {
        return Some(err("rate", "slow down"));
    }
    match msg {
        ClientMsg::Hello { .. } => Some(err("hello", "already signed in")),
        ClientMsg::Ping => Some(Ws::Binary(encode(&ServerMsg::Pong))),
        ClientMsg::Send { channel_id, client_id, content, reply_to } => match st.db.insert_message(uid, channel_id, &client_id, &content, reply_to) {
            Ok((m, is_new)) => {
                if is_new {
                    let users = st.db.channel_users(channel_id);
                    st.hub.send(&users, encode(&ServerMsg::New { message: m.clone() }), Some(conn));
                    crate::push::after_message(st, uid, &users, channel_id, m.id);
                }
                Some(Ws::Binary(encode(&ServerMsg::Ack { message: m })))
            }
            Err(e) => {
                let Ws::Binary(b) = db_err(e) else { return None };
                let Ok(ServerMsg::Error { code, message }) = decode::<ServerMsg>(&b) else { return None };
                Some(Ws::Binary(encode(&ServerMsg::Rejected { client_id, code, message })))
            }
        },
        ClientMsg::Edit { id, content } => match st.db.edit_message(uid, id, &content) {
            Ok(m) => {
                let users = st.db.channel_users(m.channel_id);
                st.hub.send(&users, encode(&ServerMsg::Edited { message: m }), None);
                None
            }
            Err(e) => Some(db_err(e)),
        },
        ClientMsg::Delete { id } => match st.db.delete_message(uid, id) {
            Ok(cid) => {
                let users = st.db.channel_users(cid);
                st.hub.send(&users, encode(&ServerMsg::Deleted { id, channel_id: cid }), None);
                None
            }
            Err(e) => Some(db_err(e)),
        },
        ClientMsg::Typing { channel_id } => {
            if st.db.can_access(uid, channel_id) && st.limiter.allow(&format!("typ:{uid}"), 3.0, 0.5) {
                let users = st.db.channel_users(channel_id);
                st.hub.send(&users, encode(&ServerMsg::Typing { channel_id, username: username.to_string() }), Some(conn));
            }
            None
        }
        ClientMsg::Read { channel_id, message_id } => match st.db.mark_read(uid, channel_id, message_id) {
            Ok(()) => {
                st.hub.send(&[uid], encode(&ServerMsg::ReadUpTo { channel_id, message_id }), Some(conn));
                None
            }
            Err(e) => Some(db_err(e)),
        },
    }
}
