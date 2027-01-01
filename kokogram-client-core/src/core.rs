use crate::cache::{Cache, Message, OutRow, OutboxItem, Picture};
use crate::e2e::{self, E2eError, Image, Payload, Ref};
use crate::prepare;
use crate::rest;
use futures_util::{FutureExt, SinkExt, StreamExt};
use kokogram_crypto::{DeviceIdentity, WireMessage, ONE_TIME_KEY_BATCH};
use kokogram_protocol::{decode, encode, ChatKind, ClientMsg, DeviceInfo, InEnvelope, OutEnvelope, ServerMsg, State, PROTOCOL_VERSION};
use std::fmt;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::{broadcast, mpsc, Notify};
use tokio_tungstenite::tungstenite::Message as T;

const PING_EVERY: Duration = Duration::from_secs(25);
const DEAD_AFTER: Duration = Duration::from_secs(60);

/// Calls holding a blocking thread right now, and the most that have ever held one at once.
///
/// The pool's size is a number somebody chose. This is the number that says whether the choice was enough, and it is
/// kept where a device can be asked rather than only where a debugger can see it: the phone once stalled with three
/// settings calls in flight and a pool of four, which should not have been possible, and nothing in the app could say
/// how many threads ordinary use actually held. Written to `<data dir>/blocking-high-water` whenever it rises.
static IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
static HIGH_WATER: AtomicUsize = AtomicUsize::new(0);
// The path belongs to the core, not to the process: a test (or a phone that opens a second core) must not take the
// first core's file away and leave it reading a zero while the calls are counted elsewhere.

/// Writes the mark where a device can read it. Its own function so a test can prove the write without depending on a
/// process-wide counter that other tests in the same binary also move.
fn write_high_water(path: &std::path::Path, n: usize) {
    let _ = std::fs::write(path, n.to_string());
}

/// Counts one call on a blocking thread for as long as it holds it, a panic included.
struct InFlight;

impl Drop for InFlight {
    fn drop(&mut self) {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    }
}

/// How many calls may be in flight on the blocking pool at once, and how long a call waits for a slot before it is
/// told the client is busy. The number is sized from what the client does: the seventeen blocking call sites, the state
/// polls, and the key and appearance syncs, with room for a burst. It is a limit, not a target.
const BLOCKING_CAP: usize = 24;
const BLOCKING_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub enum CoreError {
    Invalid(String),
    Network(String),
    Auth(String),
    Server(String),
    NotSignedIn,
    Internal(String),
    /// No thread was free to run the call. Transient, and the caller may try again; it exists so that a busy client
    /// says so instead of waiting on a thread that may never come.
    Busy,
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Invalid(m) | CoreError::Server(m) | CoreError::Auth(m) => write!(f, "{m}"),
            CoreError::Network(m) => write!(f, "cannot reach server: {m}"),
            CoreError::NotSignedIn => write!(f, "not signed in"),
            CoreError::Busy => write!(f, "the client is busy; try again"),
            CoreError::Internal(m) => write!(f, "internal error: {m}"),
        }
    }
}

impl std::error::Error for CoreError {}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A Welcome frame arrived on a live socket: once per connect, never on a poll.
    /// Do not hang per-view or per-tick state off it.
    Connected,
    Disconnected,
    SignedOut { reason: String },
    /// Chats, settings, blocks or unread counts changed. Read `Core::state` and `Core::unread`.
    StateChanged,
    /// Stored messages of a chat changed.
    MessagesChanged { chat_id: i64 },
    OutboxChanged { chat_id: i64 },
    /// The chat was read here or on another device; clear its notifications.
    ChatRead { chat_id: i64 },
    /// The other person read messages of yours in this chat. Read `Core::peer_read`.
    Receipt { chat_id: i64 },
    Typing { chat_id: i64, username: String },
    /// Someone came online or went offline. Read `Core::user_online`.
    PresenceChanged,
    SendFailed { client_id: String, chat_id: i64, message: String },
    /// A message arrived over the socket for a chat the user is not looking at.
    Notify { chat_id: i64, message_id: i64, author: String, content: String, mention: bool, direct: bool },
    /// A device of `username` presented a different identity key than the one pinned. Nothing is sent to
    /// it and nothing from it is accepted until the user compares safety numbers and calls `accept_key_change`.
    KeyChanged { username: String },
    /// An envelope from `username` could not be decrypted and was dropped. Their next message starts a new session.
    DecryptFailed { username: String },
}

/// Blocking event reader for hosts without an async runtime (the FFI layer).
pub struct EventStream(broadcast::Receiver<Event>);

pub enum Recv {
    Event(Event),
    /// Events were dropped because the reader was slow. Re-read state and the foreground chat.
    Lagged,
    Closed,
}

impl EventStream {
    /// Blocks the calling thread. Never call it from inside an async task.
    pub fn recv(&mut self) -> Recv {
        match self.0.blocking_recv() {
            Ok(e) => Recv::Event(e),
            Err(broadcast::error::RecvError::Lagged(_)) => Recv::Lagged,
            Err(broadcast::error::RecvError::Closed) => Recv::Closed,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionInfo {
    pub server: String,
    pub username: String,
}

#[derive(Clone)]
struct Session {
    server: String,
    token: String,
    username: String,
}

/// True when `content` contains `@username` as a whole word.
pub fn mentions(content: &str, me: &str) -> bool {
    let lc = content.to_lowercase();
    let needle = format!("@{}", me.to_lowercase());
    lc.match_indices(&needle).any(|(i, _)| lc[i + needle.len()..].chars().next().map(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))).unwrap_or(true))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Inner {
    handle: Handle,
    cache: Cache,
    persist_token: bool,
    /// Seals the identity and session pickles in the database.
    key: [u8; 32],
    session: Mutex<Option<Session>>,
    state: Mutex<Option<State>>,
    identity: Mutex<Option<DeviceIdentity>>,
    events: broadcast::Sender<Event>,
    ws_tx: Mutex<Option<mpsc::UnboundedSender<ClientMsg>>>,
    inbox: mpsc::UnboundedSender<InEnvelope>,
    /// Group messages that came before their key. They stay unacknowledged, so a restart gets them again from the server.
    keyless: Mutex<Vec<InEnvelope>>,
    online: AtomicBool,
    present: Mutex<std::collections::HashSet<String>>,
    foreground: Mutex<Option<i64>>,
    /// Whether the app is on screen. A read marker is only honest while it is: with the app in the background a message
    /// can arrive in the chat that is open, and telling the other person it was read is a claim nobody can back.
    visible: AtomicBool,
    wake: Notify,
    conn: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// Serializes outbox flushes and key setup so two tasks never seal the same message twice.
    flush: tokio::sync::Mutex<()>,
    /// Where this core writes its blocking high-water mark, when it was given a directory.
    high_water_path: Mutex<Option<std::path::PathBuf>>,
    keys: tokio::sync::Mutex<()>,
    /// Bounds the calls that may be waiting for a blocking thread, so that a call which cannot get one fails instead
    /// of waiting forever. See `blocking`.
    busy: std::sync::Arc<tokio::sync::Semaphore>,
    counter: AtomicU64,
    nonce: u64,
    /// (presence, read receipts, typing) as the user set them on the server. All on until the server says otherwise.
    privacy: Mutex<(bool, bool, bool)>,
    /// When the last typing frame went out and for which chat. The server allows 20 frames per 5 seconds on a
    /// connection, so one frame per keystroke spent the budget and the message that followed was refused.
    last_typing: Mutex<Option<(i64, std::time::Instant)>>,
}

struct RuntimeHolder(Option<Runtime>);

impl Drop for RuntimeHolder {
    fn drop(&mut self) {
        if let Some(rt) = self.0.take() {
            // Dropping a runtime from async code panics; this does not.
            rt.shutdown_background();
        }
    }
}

/// Handle to the single client core of this process. Cheap to clone.
#[derive(Clone)]
pub struct Core {
    inner: Arc<Inner>,
    _rt: Arc<RuntimeHolder>,
}

impl Core {
    /// Identity of this core, stable across clones and independent of where a handle happens to sit.
    pub fn id(&self) -> usize {
        Arc::as_ptr(&self.inner) as usize
    }
}

fn nanos() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Why sealing a queued item did not finish.
enum Prep {
    /// Try again later: the network or the server was not ready.
    Retry,
    /// This item can never be sent. The text tells the user why.
    Fail(String),
    /// Nothing is wrong with the message: it is waiting for something that is not the network, and it will go when that
    /// arrives. The text says what it is waiting for, in a person's terms, because the row shows it as a wait and not as
    /// a failure, and a wait nobody can explain is the same as a failure with worse manners.
    Wait(String),
}

/// The sealing key lives next to the database with owner-only permissions, so a copied database file alone
/// does not open. Hosts with a hardware keystore should keep this key there; see docs/crypto.md.
fn new_phrase() -> Result<String, CoreError> {
    let mut entropy = [0u8; 16];
    getrandom::fill(&mut entropy).map_err(|e| CoreError::Internal(e.to_string()))?;
    Ok(kokogram_crypto::recovery::phrase_from_entropy(entropy))
}

fn recovery_verifier(phrase: &str) -> Result<String, CoreError> {
    kokogram_crypto::recovery::verifier(phrase).map_err(|_| CoreError::Invalid("that is not a valid recovery phrase".into()))
}

fn storage_key(dir: Option<&str>) -> Result<[u8; 32], CoreError> {
    let mut key = [0u8; 32];
    let Some(dir) = dir else {
        getrandom::fill(&mut key).map_err(|e| CoreError::Internal(e.to_string()))?;
        return Ok(key);
    };
    let path = std::path::Path::new(dir).join("storage.key");
    if let Ok(b) = std::fs::read(&path) {
        if b.len() == 32 {
            key.copy_from_slice(&b);
            return Ok(key);
        }
    }
    getrandom::fill(&mut key).map_err(|e| CoreError::Internal(e.to_string()))?;
    let mut f = std::fs::OpenOptions::new();
    f.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        f.mode(0o600);
    }
    std::io::Write::write_all(&mut f.open(&path).map_err(|e| CoreError::Internal(e.to_string()))?, &key).map_err(|e| CoreError::Internal(e.to_string()))?;
    Ok(key)
}

impl Inner {
    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
    }

    fn session(&self) -> Option<Session> {
        lock(&self.session).clone()
    }

    fn need_session(&self) -> Result<Session, CoreError> {
        self.session().ok_or(CoreError::NotSignedIn)
    }

    fn me(&self) -> String {
        self.session().map(|s| s.username).unwrap_or_default()
    }

    fn frame(&self, m: ClientMsg) -> bool {
        lock(&self.ws_tx).as_ref().map(|tx| tx.send(m).is_ok()).unwrap_or(false)
    }

    fn save_state(&self, st: &State) {
        if let Ok(j) = serde_json::to_string(st) {
            self.cache.kv_set("state", &j);
        }
    }

    fn chat_info(&self, id: i64) -> Option<(ChatKind, String)> {
        lock(&self.state).as_ref()?.chats.iter().find(|c| c.id == id).map(|c| (c.kind, c.peer.clone()))
    }

    /// The usernames in a group chat, you included, or None for any other chat.
    fn group_members(&self, id: i64) -> Option<Vec<String>> {
        let st = lock(&self.state);
        let c = st.as_ref()?.chats.iter().find(|c| c.id == id)?;
        (c.kind == ChatKind::Group).then(|| c.members.clone())
    }

    fn save_identity(&self, id: &DeviceIdentity) {
        self.cache.kv_set("identity", &id.to_encrypted(&self.key));
    }

    fn load_identity(&self) {
        if let Some(p) = self.cache.kv_get("identity") {
            if let Ok(i) = DeviceIdentity::from_encrypted(&p, &self.key) {
                *lock(&self.identity) = Some(i);
            }
        }
    }

    /// Forgets this device's keys and every session. Called when a new login makes this a new server device.
    fn reset_device_keys(&self) {
        *lock(&self.identity) = None;
        self.cache.reset_device();
    }

    fn mark_read(self: &Arc<Self>, chat_id: i64) {
        // Nothing is read while the app is off screen: the message may have arrived in the chat that was open, and a
        // receipt for it would be a claim about the reader that the reader never made.
        if !self.visible.load(Ordering::SeqCst) {
            return;
        }
        let newest = self.cache.newest_id(chat_id);
        let had = self.cache.unread(chat_id, &self.me()) > 0;
        if newest > 0 && self.cache.set_read_upto(chat_id, newest) {
            if let Some(m) = self.cache.get(newest) {
                let mine = Ref { author: m.author.clone(), id: m.client_id.clone() };
                let _ = self.queue(chat_id, "read", "", None, |_| Payload::Read { upto: mine });
                // Tell the other person, unless they are you (a note to yourself) or receipts are off.
                // Only a one-to-one chat has one person to tell: a group has no single reader.
                if lock(&self.privacy).1 && self.group_members(chat_id).is_none() && self.chat_info(chat_id).map(|(_, peer)| peer != self.me()).unwrap_or(false) {
                    let upto = Ref { author: m.author, id: m.client_id };
                    let _ = self.queue(chat_id, "receipt", "", None, |_| Payload::Receipt { upto });
                }
            }
        }
        if had {
            self.emit(Event::StateChanged);
        }
        self.emit(Event::ChatRead { chat_id });
    }

    /// Puts one sealed-later item in the outbox and nudges the sender. Returns its client id.
    fn queue(self: &Arc<Self>, chat_id: i64, kind: &str, content: &str, reply_to: Option<i64>, payload: impl FnOnce(&str) -> Payload) -> Result<String, CoreError> {
        if kind != "read" && self.group_members(chat_id).is_some() {
            // Hand the group key to any device that lacks it first. It sends nothing when everyone already has it.
            let key_id = format!("{:x}-{}", self.nonce, self.counter.fetch_add(1, Ordering::Relaxed));
            self.cache.outbox_add(&OutRow { client_id: key_id, chat_id, kind: "gkey".into(), content: String::new(), reply_to: None, payload: String::new(), prepared: None });
        }
        let client_id = format!("{:x}-{}", self.nonce, self.counter.fetch_add(1, Ordering::Relaxed));
        let p = serde_json::to_string(&payload(&client_id)).unwrap_or_default();
        let queued = self.cache.outbox_add(&OutRow { client_id: client_id.clone(), chat_id, kind: kind.into(), content: content.into(), reply_to, payload: p, prepared: None });
        eprintln!("kokogram: queue step=insert chat={chat_id} kind={kind} id={client_id} stored={queued}");
        if !queued {
            // Nothing left this machine. Say so here rather than clearing the composer over an empty outbox.
            return Err(CoreError::Invalid("the message could not be stored to send".into()));
        }
        if matches!(kind, "msg" | "edit" | "delete") {
            // Every kind a row can draw as pending, so a queued change and the drain that clears it both refresh it.
            self.emit(Event::OutboxChanged { chat_id });
        }
        self.kick_flush();
        Ok(client_id)
    }

    /// Sends my current profile picture, or its removal, to each chat that has not had this version yet. A send that
    /// failed is tried again on the next refresh. A chat sent an older version first gets the newer one after it.
    fn sync_avatar(self: &Arc<Self>) {
        let Some(mine) = self.cache.kv_get("avatar-mine").and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok()) else { return };
        let ts = mine["ts"].as_i64().unwrap_or(0);
        let image: Option<Image> = serde_json::from_value(mine["image"].clone()).ok().flatten();
        let Some(chats) = lock(&self.state).as_ref().map(|s| s.chats.iter().map(|c| c.id).collect::<Vec<_>>()) else { return };
        let queued: Vec<OutRow> = chats.iter().flat_map(|c| self.cache.outbox_avatars(*c)).collect();
        let stamp = ts.to_string();
        for chat in chats {
            let sent = self.cache.kv_get(&format!("avatar-sent:{chat}")).as_deref() == Some(stamp.as_str());
            if sent || queued.iter().any(|o| o.chat_id == chat && o.content == stamp) {
                continue;
            }
            let image = image.clone();
            let _ = self.queue(chat, "avatar", &stamp, None, move |_| Payload::Avatar { image, ts });
        }
    }

    /// Sends my current display name, or its clearing, to each chat that has not had this version yet. Same rules as
    /// the profile picture: a failed send is tried again on the next refresh, and an older version never overwrites.
    fn sync_name(self: &Arc<Self>) {
        let Some(mine) = self.cache.kv_get("name-mine").and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok()) else { return };
        let ts = mine["ts"].as_i64().unwrap_or(0);
        let name: Option<String> = mine["name"].as_str().map(|n| n.to_string());
        let Some(chats) = lock(&self.state).as_ref().map(|s| s.chats.iter().map(|c| c.id).collect::<Vec<_>>()) else { return };
        let queued: Vec<OutRow> = chats.iter().flat_map(|c| self.cache.outbox_names(*c)).collect();
        let stamp = ts.to_string();
        for chat in chats {
            let sent = self.cache.kv_get(&format!("name-sent:{chat}")).as_deref() == Some(stamp.as_str());
            if sent || queued.iter().any(|o| o.chat_id == chat && o.content == stamp) {
                continue;
            }
            let name = name.clone();
            let _ = self.queue(chat, "name", &stamp, None, move |_| Payload::Name { name, ts });
        }
    }

    fn kick_flush(self: &Arc<Self>) {
        if self.online.load(Ordering::SeqCst) {
            let me = self.clone();
            self.handle.spawn(async move { me.flush_outbox().await });
        }
    }

    /// Everything after the server accepted a sign-in, sign-up or recovery: a new device, its keys, the socket.
    /// `phrase` is the recovery phrase this device now holds. A new account has not yet confirmed saving it.
    async fn start_session(self: &Arc<Self>, server: String, t: kokogram_protocol::TokenReply, phrase: Option<&str>, unconfirmed: bool) {
        if self.session().map(|s| s.username != t.username || s.server != server).unwrap_or(false) {
            self.cache.clear_all();
        }
        // A login is a new device on the server, so it gets its own identity and starts with no sessions.
        self.reset_device_keys();
        self.cache.kv_set("server", &server);
        self.cache.kv_set("username", &t.username);
        if let Some(p) = phrase {
            self.cache.kv_set("recovery_phrase", p);
            if unconfirmed {
                self.cache.kv_set("recovery_unconfirmed", "1");
            }
        }
        if self.persist_token {
            self.cache.kv_set("token", &t.token);
        }
        *lock(&self.session) = Some(Session { server, token: t.token, username: t.username });
        self.ensure_keys().await;
        self.start_conn();
        self.refresh_state().await;
        // The privacy toggles decide what this device sends, so read them before anything goes out.
        let prime = self.clone();
        self.handle.spawn(async move {
            prime.load_privacy().await;
        });
    }

    fn sign_out_local(&self, reason: &str) {
        if let Some(h) = lock(&self.conn).take() {
            h.abort();
        }
        *lock(&self.session) = None;
        *lock(&self.state) = None;
        *lock(&self.ws_tx) = None;
        *lock(&self.identity) = None;
        self.online.store(false, Ordering::SeqCst);
        self.cache.clear_all();
        self.emit(Event::SignedOut { reason: reason.to_string() });
    }

    async fn blocking<T: Send + 'static>(&self, f: impl FnOnce() -> Result<T, CoreError> + Send + 'static) -> Result<T, CoreError> {
        // A call that cannot get a thread has to come back as an error. `spawn_blocking` does not fail when the pool is
        // full - it queues the task, and the caller waits for something that will not start until a thread frees. If a
        // thread never frees, the call never returns and nothing anywhere says why, which is how a client stops working
        // with no message at all. Five seconds is longer than a healthy call ever waits.
        let permit = match tokio::time::timeout(BLOCKING_WAIT, self.busy.clone().acquire_owned()).await {
            Ok(Ok(p)) => p,
            Ok(Err(_)) => return Err(CoreError::Internal("the client's call pool is closed".into())),
            Err(_) => return Err(CoreError::Busy),
        };
        // Cloned before the spawn: the closure must be 'static, and the path belongs to this core rather than to the
        // process, so a second core cannot take the first one's file away.
        let hw_path = lock(&self.high_water_path).clone();
        self.handle
            .spawn_blocking(move || {
                let _counted = InFlight;
                let now = IN_FLIGHT.fetch_add(1, Ordering::SeqCst) + 1;
                if HIGH_WATER.fetch_max(now, Ordering::SeqCst) < now {
                    // Only when it rises, so the file is written a handful of times in a session rather than per call.
                    if let Some(path) = hw_path.as_ref() {
                        write_high_water(path, now);
                    }
                }
                let out = f();
                drop(permit);
                out
            })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
    }

    /// Reads the privacy toggles from the server into memory, so typing and receipts respect them.
    async fn load_privacy(self: &Arc<Self>) {
        let Some(s) = self.session() else { return };
        let r = self.blocking(move || rest::get_json(&s.server, &s.token, "/api/settings")).await;
        if let Ok(v) = r {
            *lock(&self.privacy) = (
                v["presence"].as_bool().unwrap_or(true),
                v["read_receipts"].as_bool().unwrap_or(true),
                v["typing"].as_bool().unwrap_or(true),
            );
        }
    }

    async fn refresh_state(self: &Arc<Self>) {
        let Some(s) = self.session() else { return };
        match self.blocking(move || rest::state(&s.server, &s.token)).await {
            Ok(st) => {
                self.save_state(&st);
                let mut st = st;
                {
                    // The newer timestamp wins: a message this client already saw is newer than a state fetched before it.
                    let known = lock(&self.state).clone();
                    if let Some(old) = known {
                        for c in st.chats.iter_mut() {
                            if let Some(prev) = old.chats.iter().find(|p| p.id == c.id) {
                                if prev.last_activity > c.last_activity {
                                    c.last_activity = prev.last_activity;
                                }
                            }
                        }
                    }
                }
                *lock(&self.state) = Some(st);
                self.sync_avatar();
                self.sync_name();
                self.emit(Event::StateChanged);
            }
            Err(CoreError::Auth(_)) => self.sign_out_local("Your session ended. Sign in again."),
            Err(_) => {}
        }
    }

    /// Whether this chat is muted. A chat the client does not know about is not muted: silence is the thing that needs a
    /// reason, so the default is to make the sound.
    fn chat_muted(&self, chat_id: i64) -> bool {
        lock(&self.state).as_ref().and_then(|s| s.chats.iter().find(|c| c.id == chat_id)).map(|c| c.muted).unwrap_or(false)
    }

    /// The chat's last activity moved: keep the newest the client knows and tell the screens, so the list reorders from
    /// the message that moved it rather than a round trip later. The server's copy is the recovery path - a cold start
    /// and a second device read it - and the two are merged by taking the newer timestamp, because the message is the
    /// artifact and the field is a summary of it.
    fn touch_activity(self: &Arc<Self>, chat_id: i64, at: i64) {
        let moved = {
            let mut st = lock(&self.state);
            match st.as_mut().and_then(|s| s.chats.iter_mut().find(|c| c.id == chat_id)) {
                Some(c) if at > c.last_activity => {
                    c.last_activity = at;
                    true
                }
                _ => false,
            }
        };
        if moved {
            self.emit(Event::StateChanged);
        }
    }

    /// Makes sure this device has an identity and that the server holds its bundle with enough one-time keys.
    /// Safe to call on every connect.
    async fn ensure_keys(self: &Arc<Self>) {
        let _g = self.keys.lock().await;
        let Some(s) = self.session() else { return };
        if lock(&self.identity).is_none() {
            let id = DeviceIdentity::new();
            self.save_identity(&id);
            *lock(&self.identity) = Some(id);
            self.cache.kv_set("published", "0");
        }
        let upload = |full: bool| -> Option<(serde_json::Value, bool)> {
            let mut g = lock(&self.identity);
            let up = g.as_mut()?.upload_bundle().ok()?;
            self.save_identity(g.as_ref()?);
            let body = if full { serde_json::to_value(&up).ok()? } else { serde_json::json!({ "one_time_prekeys": up.one_time_prekeys }) };
            Some((body, full))
        };
        let published = self.cache.kv_get("published").as_deref() == Some("1");
        let pending = if !published {
            upload(true)
        } else {
            let sc = s.clone();
            match self.blocking(move || rest::get_json(&sc.server, &sc.token, "/api/keys/count")).await {
                Ok(v) if v["count"].as_i64().unwrap_or(i64::MAX) < (ONE_TIME_KEY_BATCH / 2) as i64 => upload(false),
                _ => None,
            }
        };
        if let Some((body, full)) = pending {
            let sc = s.clone();
            let sent = self
                .blocking(move || if full { rest::put(&sc.server, &sc.token, "/api/keys/bundle", &body) } else { rest::post(&sc.server, Some(&sc.token), "/api/keys/otks", &body) })
                .await;
            if sent.is_ok() {
                if let Some(id) = lock(&self.identity).as_mut() {
                    id.mark_published();
                    self.save_identity(id);
                }
                self.cache.kv_set("published", "1");
            }
        }
    }

    async fn own_device(self: &Arc<Self>) -> Result<i64, CoreError> {
        if let Some(d) = self.cache.kv_get("device_id").and_then(|v| v.parse().ok()) {
            return Ok(d);
        }
        let s = self.need_session()?;
        let d = self.blocking(move || rest::current_device(&s.server, &s.token)).await?;
        self.cache.kv_set("device_id", &d.to_string());
        Ok(d)
    }

    /// Every device of `users` the server lists, except this one, with the identity key it holds.
    async fn device_targets(self: &Arc<Self>, users: &[String], own: i64, must_have_device: Option<&str>) -> Result<Vec<(String, i64, String)>, Prep> {
        let me = self.me();
        let mut targets = vec![];
        for u in users {
            let (s, name) = (self.need_session().map_err(|_| Prep::Retry)?, u.clone());
            let list = match self.blocking(move || rest::device_keys(&s.server, &s.token, &name)).await {
                Ok(l) => l,
                Err(CoreError::Server(m)) => return Err(Prep::Fail(Self::prep_sentence(&m))),
                Err(_) => return Err(Prep::Retry),
            };
            if list.is_empty() && must_have_device == Some(u.as_str()) {
                // Not a failure and not the person's fault: she has never signed in, so there is nothing to encrypt to
                // yet. The row says so and stays queued; the flush tries again whenever the queue is kicked, so the
                // message goes by itself the moment she opens Kokogram on a device.
                return Err(Prep::Wait(format!("this will go when {u} opens Kokogram on a device")));
            }
            targets.extend(list.into_iter().filter(|d| !(*u == me && d.device_id == own)).map(|d| (u.clone(), d.device_id, d.identity_key)));
        }
        Ok(targets)
    }

    /// Seals `plaintext` pairwise for each target, fetching a bundle first where there is no session yet.
    async fn seal_each(self: &Arc<Self>, targets: &[(String, i64, String)], plaintext: &[u8]) -> Result<Vec<OutEnvelope>, Prep> {
        let mut bundles = std::collections::HashMap::new();
        for (u, d, _) in targets {
            if !e2e::has_session(&self.cache, u, *d) {
                let (s, name, dev) = (self.need_session().map_err(|_| Prep::Retry)?, u.clone(), *d);
                match self.blocking(move || rest::bundle(&s.server, &s.token, &name, dev)).await {
                    Ok(b) => {
                        bundles.insert((u.clone(), *d), b);
                    }
                    Err(CoreError::Server(m)) => return Err(Prep::Fail(Self::prep_sentence(&m))),
                    Err(_) => return Err(Prep::Retry),
                }
            }
        }
        if !bundles.is_empty() {
            // A device this one has never sent to: it missed every profile picture sent before, so send them again.
            self.cache.kv_set("avatar-resend", "1");
        }
        let guard = lock(&self.identity);
        let Some(identity) = guard.as_ref() else { return Err(Prep::Retry) };
        let mut out = Vec::with_capacity(targets.len());
        for (u, d, idk) in targets {
            match e2e::seal(&self.cache, &self.key, identity, u, *d, idk, bundles.get(&(u.clone(), *d)), plaintext) {
                Ok(e) => out.push(e),
                Err(E2eError::KeyChanged(user)) => {
                    drop(guard);
                    self.emit(Event::KeyChanged { username: user.clone() });
                    return Err(Prep::Fail(format!("{user}'s safety number changed. Compare it with them, then accept the new key.")));
                }
                Err(_) => return Err(Prep::Fail("could not encrypt the message".into())),
            }
        }
        Ok(out)
    }

    /// Seals one outbox item for every device that should get it. The list is empty when nobody else needs a copy.
    async fn prepare(self: &Arc<Self>, o: &OutRow) -> Result<Vec<OutEnvelope>, Prep> {
        let me = self.me();
        let Some((_, peer)) = self.chat_info(o.chat_id) else { return Err(Prep::Retry) };
        let own = self.own_device().await.map_err(|_| Prep::Retry)?;
        if o.kind != "read" {
            if let Some(members) = self.group_members(o.chat_id) {
                return self.prepare_group(o, &members, own).await;
            }
        }
        let users: Vec<String> = if o.kind == "read" || peer == me {
            vec![me.clone()]
        } else if o.kind == "receipt" {
            // A receipt goes to the other person only. A note to yourself has nobody to tell.
            vec![peer.clone()]
        } else {
            vec![peer.clone(), me.clone()]
        };
        let must = (peer != me).then_some(peer.as_str());
        let targets = self.device_targets(&users, own, must).await?;
        self.seal_each(&targets, o.payload.as_bytes()).await
    }

    /// A group item is either the key hand-out (`gkey`, pairwise, only to devices that lack the key) or a
    /// payload encrypted once with the group's sender key and copied to every member device.
    async fn prepare_group(self: &Arc<Self>, o: &OutRow, members: &[String], own: i64) -> Result<Vec<OutEnvelope>, Prep> {
        let all = self.device_targets(members, own, None).await?;
        let devices: Vec<(String, i64)> = all.iter().map(|(u, d, _)| (u.clone(), *d)).collect();
        let (sid, skey, missing) = e2e::group_keys_needed(&self.cache, &self.key, o.chat_id, &devices);
        if o.kind == "gkey" {
            let need: Vec<(String, i64, String)> = all.into_iter().filter(|(u, d, _)| missing.contains(&(u.clone(), *d))).collect();
            let plain = serde_json::to_vec(&Payload::GroupKey { session_id: sid.clone(), session_key: skey }).map_err(|_| Prep::Fail("could not encrypt the message".into()))?;
            let out = self.seal_each(&need, &plain).await?;
            for (u, d, _) in &need {
                e2e::group_key_given(&self.cache, o.chat_id, u, *d, &sid);
            }
            return Ok(out);
        }
        if !missing.is_empty() {
            return Err(Prep::Fail("could not share the group key with every member".into()));
        }
        let body = e2e::group_seal(&self.cache, &self.key, o.chat_id, o.payload.as_bytes());
        Ok(devices.iter().map(|(_, d)| OutEnvelope { device_id: *d, prekey: false, body: body.clone() }).collect())
    }

    /// Seals and sends everything waiting in the outbox. Items already sealed are resent as they are.
    async fn flush_outbox(self: &Arc<Self>) {
        let _g = self.flush.lock().await;
        let rows = self.cache.outbox_all();
        eprintln!("kokogram: flush step=start rows={} online={}", rows.len(), self.online.load(Ordering::SeqCst));
        for o in rows {
            if !self.online.load(Ordering::SeqCst) {
                eprintln!("kokogram: flush step=offline id={} left in the outbox", o.client_id);
                return;
            }
            let envs: Vec<OutEnvelope> = match o.prepared.as_deref().map(serde_json::from_str) {
                Some(Ok(e)) => e,
                _ => {
                    // Before the attempt, not after it: if the envelopes cannot be written afterwards, this row keeps
                    // saying it could not be prepared, which is the only true thing this file can say about it.
                    self.cache.outbox_trying(&o.client_id);
                    match self.prepare(&o).await {
                    Ok(e) => {
                        eprintln!("kokogram: flush step=prepared id={} kind={} envelopes={}", o.client_id, o.kind, e.len());
                        self.cache.outbox_prepared(&o.client_id, &serde_json::to_string(&e).unwrap_or_default());
                        e
                    }
                    Err(Prep::Retry) => {
                        eprintln!("kokogram: flush step=prepare_retry id={} kind={}", o.client_id, o.kind);
                        // The server may just have asked us to slow down: look again shortly.
                        let me = self.clone();
                        self.handle.spawn(async move {
                            tokio::time::sleep(Duration::from_secs(3)).await;
                            me.kick_flush();
                        });
                        return;
                    }
                    Err(Prep::Wait(reason)) => {
                        eprintln!("kokogram: flush step=prepare_waiting id={} kind={} reason={reason}", o.client_id, o.kind);
                        self.cache.outbox_wait(&o.client_id, &reason);
                        self.emit(Event::OutboxChanged { chat_id: o.chat_id });
                        continue;
                    }
                    Err(Prep::Fail(message)) => {
                        eprintln!("kokogram: flush step=prepare_failed id={} kind={} reason={message}", o.client_id, o.kind);
                        self.fail_outbox(&o, &message);
                        continue;
                    }
                    }
                }
            };
            if envs.is_empty() {
                eprintln!("kokogram: flush step=nobody_to_send id={} kind={}", o.client_id, o.kind);
                self.complete_outbox(&o.client_id);
            } else {
                let cap = self.envelope_cap();
                let parts = Self::split_envelopes(envs, cap);
                let total = parts.len();
                if total > 1 {
                    // Every part is acked on its own, so the row only counts as sent once the last one is.
                    self.cache.kv_set(&format!("parts:{}", o.client_id), &total.to_string());
                    self.cache.kv_set(&format!("acked:{}", o.client_id), "0");
                }
                for (i, part) in parts.into_iter().enumerate() {
                    let part_id = if total > 1 { format!("{}#{i}", o.client_id) } else { o.client_id.clone() };
                    eprintln!("kokogram: flush step=transmit id={} part={}/{} envelopes={} chat={}", o.client_id, i + 1, total, part.len(), o.chat_id);
                    self.frame(ClientMsg::Send { chat_id: o.chat_id, client_id: part_id, envelopes: part });
                }
            }
        }
    }

    fn fail_outbox(&self, o: &OutRow, message: &str) {
        // A refused message is kept, marked, and never retried on its own. Dropping the row was how a message a person
        // wrote and sent could disappear from the chat with nothing but a banner to say so: the composer had already
        // cleared, so the words were gone. The other kinds have nothing to show, so they are dropped as before.
        if o.kind == "msg" {
            self.cache.outbox_fail(&o.client_id);
        } else {
            self.cache.outbox_remove(&o.client_id);
        }
        self.emit(Event::OutboxChanged { chat_id: o.chat_id });
        if o.kind != "read" && o.kind != "gkey" {
            self.emit(Event::SendFailed { client_id: o.client_id.clone(), chat_id: o.chat_id, message: message.to_string() });
        }
    }

    /// What a person is told when the server refuses a request the queue made while preparing a message.
    ///
    /// The rule is the same one `refusal_sentence` states, and this path used to break it: the message went to a screen
    /// verbatim, so a database string or a bare "internal error" could be the whole of what somebody read. Two server
    /// sentences are written for a person - the block, which is the only refusal these two endpoints return, and the
    /// group one - and those pass through. Everything else is the server's diagnostics, which belong in the log the
    /// flush already writes and nowhere else.
    fn prep_sentence(server_message: &str) -> String {
        if server_message.starts_with("you cannot message this person") || server_message.contains("cannot be added to this group") {
            server_message.to_string()
        } else {
            "the server would not take this message".to_string()
        }
    }

    /// What a person is told when the server refuses a message. The server's own words are in the log and stop there: a
    /// refusal that reaches a screen has to say what happened in the app's voice, and a database error's text is not a
    /// sentence anybody can act on. Every client shows this string, so the mapping lives here rather than in each of them.
    fn refusal_sentence(code: &str, server_message: &str) -> String {
        let why = match code {
            "invalid" if server_message.contains("too large") => "this message is too large for the other devices to take",
            "invalid" if server_message.contains("envelopes") => "this message had to go in more parts than the server allows",
            "invalid" => "the server would not take this message",
            "forbidden" => "you cannot send to this chat",
            "not_found" => "this chat is gone",
            "conflict" | "db" | "internal" => "the server could not store the message",
            _ => "the server would not take this message",
        };
        why.to_string()
    }

    /// The most envelopes one Send may carry, as the server last said. Before the server says anything the
    /// queue is still sent one envelope at a time rather than in one frame that could be refused.
    fn envelope_cap(&self) -> usize {
        self.cache.kv_get("max-envelopes").and_then(|v| v.parse::<usize>().ok()).filter(|n| *n > 0).unwrap_or(1)
    }

    /// Splits the envelopes of one message into frames the server will accept. The parts cover every device
    /// exactly once, and they all carry the same message id inside the payload, so a device that somehow
    /// receives two of them still sees one message.
    fn split_envelopes(envs: Vec<OutEnvelope>, cap: usize) -> Vec<Vec<OutEnvelope>> {
        let cap = cap.max(1);
        envs.chunks(cap).map(|c| c.to_vec()).collect()
    }

    /// Whether every part of a message has been acked. A duplicate ack for a part already counted still leaves
    /// the message unfinished until the count reaches the number of parts that went out.
    fn all_parts_acked(done: usize, total: usize) -> bool {
        total > 0 && done >= total
    }

    /// One part of a message was taken. The row is finished only when every part has been.
    fn acked(self: &Arc<Self>, id: &str) {
        let Some((base, _)) = id.split_once('#') else {
            return self.complete_outbox(id);
        };
        let total = self.cache.kv_get(&format!("parts:{base}")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
        let done = self.cache.kv_get(&format!("acked:{base}")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) + 1;
        self.cache.kv_set(&format!("acked:{base}"), &done.to_string());
        eprintln!("kokogram: ack step=part id={base} done={done}/{total}");
        if Self::all_parts_acked(done, total) {
            self.cache.kv_set(&format!("parts:{base}"), "");
            self.cache.kv_set(&format!("acked:{base}"), "");
            self.complete_outbox(base);
        }
    }

    /// The server took the item, or nobody else needed it: a sent message joins the history now.
    fn complete_outbox(self: &Arc<Self>, client_id: &str) {
        let Some(o) = self.cache.outbox_get(client_id) else {
            eprintln!("kokogram: complete step=missing id={client_id}");
            return;
        };
        eprintln!("kokogram: complete step=stored id={client_id} kind={}", o.kind);
        self.cache.outbox_remove(client_id);
        if o.kind == "msg" {
            let reply = o.reply_to;
            let m = Message { id: 0, chat_id: o.chat_id, author: self.me(), client_id: o.client_id.clone(), content: o.content.clone(), reply_to: reply, created: now_secs(), edited: None, deleted: false };
            let local = self.cache.put_message(&m);
            if let (Some(local), Ok(Payload::Msg { image: Some(i), .. })) = (local, serde_json::from_str::<Payload>(&o.payload)) {
                if let Some(p) = Picture::from_wire(i) {
                    self.cache.picture_put(local, &p);
                }
            }
            self.emit(Event::MessagesChanged { chat_id: o.chat_id });
            self.touch_activity(o.chat_id, m.created);
            if self.cache.kv_get("avatar-resend").as_deref() == Some("1") {
                self.cache.kv_set("avatar-resend", "0");
                let chats = lock(&self.state).as_ref().map(|s| s.chats.iter().map(|c| c.id).collect::<Vec<_>>()).unwrap_or_default();
                for chat in chats {
                    // A new device missed every picture and name sent before it existed, so both go out again.
                    self.cache.kv_set(&format!("avatar-sent:{chat}"), "");
                    self.cache.kv_set(&format!("name-sent:{chat}"), "");
                }
                self.sync_avatar();
                self.sync_name();
            }
        }
        if o.kind == "avatar" {
            self.cache.kv_set(&format!("avatar-sent:{}", o.chat_id), &o.content);
        }
        self.emit(Event::OutboxChanged { chat_id: o.chat_id });
    }

    /// The frame's type as it goes on the wire, for logs. A frame type nobody handles has to be visible.
    fn server_frame_name(f: &ServerMsg) -> &'static str {
        match f {
            ServerMsg::Welcome { .. } => "welcome",
            ServerMsg::Limits { .. } => "limits",
            ServerMsg::Envelope { .. } => "envelope",
            ServerMsg::Ack { .. } => "ack",
            ServerMsg::Rejected { .. } => "rejected",
            ServerMsg::Typing { .. } => "typing",
            ServerMsg::Presence { .. } => "presence",
            ServerMsg::StateChanged => "state-changed",
            ServerMsg::Pong => "pong",
            ServerMsg::Error { .. } => "error",
        }
    }

    fn client_frame_name(m: &ClientMsg) -> &'static str {
        match m {
            ClientMsg::Hello { .. } => "hello",
            ClientMsg::Send { .. } => "send",
            ClientMsg::Ack { .. } => "ack",
            ClientMsg::Typing { .. } => "typing",
            ClientMsg::Ping => "ping",
        }
    }

    fn on_frame(self: &Arc<Self>, f: ServerMsg) {
        match f {
            ServerMsg::Envelope { envelope } => {
                let _ = self.inbox.send(envelope);
            }
            ServerMsg::Ack { client_id, .. } => self.acked(&client_id),
            ServerMsg::Presence { username, online } => {
                let changed = {
                    let mut p = lock(&self.present);
                    if online { p.insert(username) } else { p.remove(&username) }
                };
                if changed {
                    self.emit(Event::PresenceChanged);
                }
            }
            ServerMsg::Typing { chat_id, username } => self.emit(Event::Typing { chat_id, username }),
            ServerMsg::Rejected { client_id, code, message } => {
                eprintln!("kokogram: send rejected id={client_id} code={code} message={message}");
                // A part that was refused is named, and the whole message stays in the composer.
                let (base, part) = match client_id.split_once('#') {
                    Some((b, n)) => (b.to_string(), n.parse::<usize>().ok()),
                    None => (client_id.clone(), None),
                };
                let client_id = base;
                // The server's sentence is in the log line above and stops there: what reaches a screen is the app's own
                // words, mapped from the code, with a fallback that says what happened without exposing what is inside.
                let why = Self::refusal_sentence(&code, &message);
                let message = match part {
                    Some(n) => format!("part {} of {}: {why}", n + 1, self.cache.kv_get(&format!("parts:{client_id}")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0)),
                    None => why,
                };
                if code == "rate" {
                    // A rate limit is not a refusal: the item stays queued and goes out again shortly.
                    let me = self.clone();
                    self.handle.spawn(async move {
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        me.kick_flush();
                    });
                } else if let Some(o) = self.cache.outbox_get(&client_id) {
                    self.fail_outbox(&o, &message);
                }
            }
            ServerMsg::StateChanged => {
                let me = self.clone();
                self.handle.spawn(async move {
                    me.refresh_state().await;
                    // A state change is how a device appearing reaches this one. Anything waiting for a device has to
                    // look again now: "this will go when alice opens Kokogram on a device" is a promise the queue has to
                    // keep by itself, and nothing else kicks a flush when a stranger installs the app.
                    me.kick_flush();
                });
            }
            ServerMsg::Limits { max_envelopes } => {
                // One Send may carry only so many envelopes. The server's number, kept in one place.
                eprintln!("kokogram: server allows {max_envelopes} envelopes per send");
                self.cache.kv_set("max-envelopes", &max_envelopes.to_string());
            }
            ServerMsg::Welcome { .. } | ServerMsg::Pong => {}
            ServerMsg::Error { code, message } => {
                if code == "auth" {
                    self.sign_out_local(&message);
                }
                if code == "update" {
                    self.sign_out_local("This app is too old for the server. Update Kokogram.");
                }
                // The server answers a frame over the connection's budget with a plain Error, not a Rejected.
                // It is not a refusal: the queue stays and goes out again once the budget refills.
                if code == "rate" {
                    eprintln!("kokogram: server said slow down, trying the queue again shortly");
                    let me = self.clone();
                    self.handle.spawn(async move {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        me.kick_flush();
                    });
                } else if code != "auth" && code != "update" {
                    // Any other error can leave a queued send unanswered, which used to look like success.
                    eprintln!("kokogram: server error code={code} message={message}");
                }
            }
        }
    }

    /// Decrypts and applies mailbox envelopes one at a time, in the order the server sent them.
    async fn inbox_worker(self: Arc<Self>, mut rx: mpsc::UnboundedReceiver<InEnvelope>) {
        while let Some(e) = rx.recv().await {
            self.handle_envelope(e).await;
            // A key may just have arrived for messages that were waiting on it.
            let ready: Vec<InEnvelope> = {
                let mut held = lock(&self.keyless);
                let (ready, waiting) = std::mem::take(&mut *held).into_iter().partition(|k| e2e::group_key_held(&self.cache, k.chat_id, &k.sender, k.sender_device, &k.body));
                *held = waiting;
                ready
            };
            for k in ready {
                self.handle_envelope(k).await;
            }
        }
    }

    async fn handle_envelope(self: &Arc<Self>, e: InEnvelope) {
        if self.cache.is_processed(e.id) {
            self.frame(ClientMsg::Ack { ids: vec![e.id] });
            return;
        }
        if lock(&self.identity).is_none() {
            self.ensure_keys().await;
        }
        if e.body.starts_with(e2e::GROUP_PREFIX) {
            match e2e::group_open(&self.cache, &self.key, e.chat_id, &e.sender, e.sender_device, &e.body) {
                Ok(plain) => match serde_json::from_slice::<Payload>(&plain) {
                    Ok(p) => self.apply(&e, p),
                    Err(_) => self.emit(Event::DecryptFailed { username: e.sender.clone() }),
                },
                Err(E2eError::NoGroupKey) => {
                    let mut held = lock(&self.keyless);
                    if !held.iter().any(|k| k.id == e.id) {
                        held.push(e);
                    }
                    return;
                }
                Err(_) => self.emit(Event::DecryptFailed { username: e.sender.clone() }),
            }
            self.cache.mark_processed(e.id);
            self.frame(ClientMsg::Ack { ids: vec![e.id] });
            return;
        }
        let wire = WireMessage { prekey: e.prekey, body: e.body.clone() };
        let mut identity_key: Option<String> = None;
        let opened = loop {
            let r = {
                let mut g = lock(&self.identity);
                let Some(me) = g.as_mut() else { return };
                let r = e2e::open(&self.cache, &self.key, me, &e.sender, e.sender_device, identity_key.as_deref(), &wire);
                if r.is_ok() {
                    self.save_identity(me);
                }
                r
            };
            match r {
                Err(E2eError::NeedIdentity) if identity_key.is_none() => {
                    let Ok(s) = self.need_session() else { return };
                    let name = e.sender.clone();
                    match self.blocking(move || rest::device_keys(&s.server, &s.token, &name)).await {
                        Ok(list) => match list.into_iter().find(|d| d.device_id == e.sender_device) {
                            Some(d) => identity_key = Some(d.identity_key),
                            None => break Err(E2eError::NeedIdentity),
                        },
                        // Leave it unacked, so a restart gets it again, and look again shortly (the server may just have said 429).
                        Err(_) => {
                            let tx = self.inbox.clone();
                            self.handle.spawn(async move {
                                tokio::time::sleep(Duration::from_secs(3)).await;
                                let _ = tx.send(e);
                            });
                            return;
                        }
                    }
                }
                other => break other,
            }
        };
        match opened {
            Ok(plain) => match serde_json::from_slice::<Payload>(&plain) {
                Ok(p) => self.apply(&e, p),
                Err(_) => self.emit(Event::DecryptFailed { username: e.sender.clone() }),
            },
            Err(E2eError::KeyChanged(username)) => self.emit(Event::KeyChanged { username }),
            Err(_) => {
                // The session is broken. Drop it so the next send from either side starts a new one.
                self.cache.session_drop(&e.sender, e.sender_device);
                self.emit(Event::DecryptFailed { username: e.sender.clone() });
            }
        }
        self.cache.mark_processed(e.id);
        self.frame(ClientMsg::Ack { ids: vec![e.id] });
    }

    fn apply(self: &Arc<Self>, e: &InEnvelope, p: Payload) {
        let me = self.me();
        let chat = e.chat_id;
        match p {
            Payload::Msg { id, text, reply, ts, image } => {
                let reply_to = reply.and_then(|r| self.cache.find(chat, &r.author, &r.id)).map(|m| m.id);
                let created = ts.clamp(0, now_secs());
                let m = Message { id: 0, chat_id: chat, author: e.sender.clone(), client_id: id, content: text.clone(), reply_to, created, edited: None, deleted: false };
                let Some(local) = self.cache.put_message(&m) else { return };
                if let Some(p) = image.and_then(Picture::from_wire) {
                    self.cache.picture_put(local, &p);
                }
                self.emit(Event::MessagesChanged { chat_id: chat });
                self.touch_activity(chat, created);
                if e.sender == me {
                    return;
                }
                if *lock(&self.foreground) == Some(chat) {
                    self.mark_read(chat);
                } else {
                    self.emit(Event::StateChanged);
                    // A muted chat keeps its count and makes no sound: the notification is the sound. Deciding it here
                    // rather than in each client is what keeps a muted chat quiet on every phone and desktop at once.
                    if !self.chat_muted(chat) {
                        let direct = self.chat_info(chat).map(|(k, _)| k != ChatKind::SelfChat).unwrap_or(true);
                        self.emit(Event::Notify { chat_id: chat, message_id: local, mention: mentions(&text, &me), direct, author: e.sender.clone(), content: text });
                    }
                }
            }
            Payload::Avatar { image, ts } => {
                let mine = e.sender == me;
                let wire = image.clone();
                let p = image.and_then(Picture::from_wire);
                if self.cache.avatar_put(&e.sender, p.as_ref(), ts) {
                    if mine {
                        // Another device of mine changed it: that is now the picture to send to new chats.
                        self.cache.kv_set("avatar-mine", &serde_json::json!({ "image": wire, "ts": ts }).to_string());
                    }
                    self.emit(Event::StateChanged);
                }
            }
            Payload::Name { name, ts } => {
                let mine = e.sender == me;
                let clean = name.as_deref().map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
                if self.cache.name_put(&e.sender, clean.as_deref(), ts) {
                    if mine {
                        // Another device of mine changed it: that is now the name to send to new chats.
                        self.cache.kv_set("name-mine", &serde_json::json!({ "name": clean, "ts": ts }).to_string());
                    }
                    self.emit(Event::StateChanged);
                }
            }
            Payload::Edit { target, text, ts } => {
                if let Some(m) = self.cache.find(chat, &e.sender, &target) {
                    self.cache.set_content(m.id, &text, ts.clamp(0, now_secs()));
                    self.emit(Event::MessagesChanged { chat_id: chat });
                }
            }
            Payload::Delete { target } => {
                if let Some(m) = self.cache.find(chat, &e.sender, &target) {
                    self.cache.mark_deleted(m.id);
                    self.emit(Event::MessagesChanged { chat_id: chat });
                }
            }
            Payload::GroupKey { session_id, session_key } => {
                if e2e::group_accept(&self.cache, &self.key, chat, &e.sender, e.sender_device, &session_id, &session_key).is_err() {
                    self.emit(Event::DecryptFailed { username: e.sender.clone() });
                }
            }
            Payload::Ignored => {}
            Payload::Receipt { upto } => {
                // Only the other person can say they read your message.
                if e.sender == me || upto.author != me {
                    return;
                }
                if let Some(m) = self.cache.find(chat, &upto.author, &upto.id) {
                    if self.cache.set_peer_read(chat, &e.sender, m.id) {
                        self.emit(Event::Receipt { chat_id: chat });
                    }
                }
            }
            Payload::Read { upto } => {
                // Only your own devices may move your read marker.
                if e.sender != me {
                    return;
                }
                if let Some(m) = self.cache.find(chat, &upto.author, &upto.id) {
                    if self.cache.set_read_upto(chat, m.id) {
                        self.emit(Event::StateChanged);
                    }
                    self.emit(Event::ChatRead { chat_id: chat });
                }
            }
        }
    }

    /// Owns the socket for as long as a session exists: connect, Hello, serve frames,
    /// reconnect with exponential backoff and jitter. `wake` skips the wait (network changed).
    async fn conn_loop(self: Arc<Self>) {
        let mut attempt = 0u32;
        loop {
            let Some(sess) = self.session() else { return };
            let _ = self.wake.notified().now_or_never(); // drop a stale wake-up
            eprintln!("kokogram: ws step=connecting attempt={} server={}", attempt, sess.server);
            if let Ok((ws, _)) = tokio_tungstenite::connect_async(rest::ws_url(&sess.server)).await {
                eprintln!("kokogram: ws step=open");
                let (mut sink, mut stream) = ws.split();
                let hello = ClientMsg::Hello { token: sess.token.clone(), version: PROTOCOL_VERSION };
                if sink.send(T::Binary(encode(&hello))).await.is_ok() {
                    let (tx, mut rx) = mpsc::unbounded_channel::<ClientMsg>();
                    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + PING_EVERY, PING_EVERY);
                    let mut heard = tokio::time::Instant::now();
                    loop {
                        tokio::select! {
                            f = stream.next() => {
                                let Some(Ok(f)) = f else {
                                    eprintln!("kokogram: ws step=stream_ended");
                                    break;
                                };
                                heard = tokio::time::Instant::now();
                                let T::Binary(b) = f else {
                                    eprintln!("kokogram: ws step=not_binary frame={f:?}");
                                    continue;
                                };
                                let Ok(m) = decode::<ServerMsg>(&b) else {
                                    // A frame this build cannot read used to vanish here. Name it.
                                    let head: String = b.iter().take(24).map(|x| format!("{x:02x}")).collect();
                                    eprintln!("kokogram: ws step=undecodable bytes={} head={head}", b.len());
                                    continue;
                                };
                                eprintln!("kokogram: ws step=frame type={}", Self::server_frame_name(&m));
                                if let ServerMsg::Welcome { .. } = &m {
                                    attempt = 0;
                                    *lock(&self.ws_tx) = Some(tx.clone());
                                    self.online.store(true, Ordering::SeqCst);
                                    let me = self.clone();
                                    self.handle.spawn(async move {
                                        me.ensure_keys().await;
                                        me.refresh_state().await;
                                        me.flush_outbox().await;
                                    });
                                    self.emit(Event::Connected);
                                    continue;
                                }
                                self.on_frame(m);
                            }
                            c = rx.recv() => {
                                let Some(c) = c else { break };
                                eprintln!("kokogram: ws step=send type={}", Self::client_frame_name(&c));
                                if sink.send(T::Binary(encode(&c))).await.is_err() {
                                    eprintln!("kokogram: ws step=send_failed type={}", Self::client_frame_name(&c));
                                    break;
                                }
                            }
                            _ = ping.tick() => {
                                if heard.elapsed() > DEAD_AFTER {
                                    eprintln!("kokogram: ws step=dead heard={:?}", heard.elapsed());
                                    break;
                                }
                                if sink.send(T::Binary(encode(&ClientMsg::Ping))).await.is_err() {
                                    eprintln!("kokogram: ws step=ping_failed");
                                    break;
                                }
                            }
                            _ = self.wake.notified() => break,
                        }
                    }
                }
                eprintln!("kokogram: ws step=closed");
                *lock(&self.ws_tx) = None;
                if self.online.swap(false, Ordering::SeqCst) {
                    // Without a socket nobody's presence is known.
                    lock(&self.present).clear();
                    self.emit(Event::PresenceChanged);
                    self.emit(Event::Disconnected);
                }
            }
            if self.session().is_none() {
                return;
            }
            let base = (1u64 << attempt.min(5)).min(30) as f64;
            let jitter = 0.5 + (nanos() % 1000) as f64 / 2000.0; // 0.5 to 1.0
            attempt += 1;
            let wait = base * jitter;
            eprintln!("kokogram: ws step=reconnect_in {wait:.1}s");
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs_f64(wait)) => {}
                _ = self.wake.notified() => {}
            }
        }
    }

    fn start_conn(self: &Arc<Self>) {
        let me = self.clone();
        let h = self.handle.spawn(async move { me.conn_loop().await });
        if let Some(old) = lock(&self.conn).replace(h) {
            old.abort();
        }
    }
}

impl Core {
    /// `data_dir` holds the database and its sealing key; `None` keeps everything in memory (tests).
    /// With `persist_token` false the token is never written to disk: the host app keeps it
    /// in a secure store and calls `restore_session` on start.
    pub fn open(data_dir: Option<&str>, persist_token: bool) -> Result<Core, CoreError> {
        // The blocking pool is where every network call runs. Four was not a considered number for a client with
        // seventeen call sites plus state polls, and a full pool made a call wait on a thread that might never come -
        // silently, because tokio queues a spawn_blocking rather than failing it. `BLOCKING_CAP` is both the pool size
        // and the number of calls allowed to be waiting for one; see `blocking`.
        let rt = Builder::new_multi_thread().worker_threads(2).max_blocking_threads(BLOCKING_CAP).thread_name("kokogram-core").enable_all().build().map_err(|e| CoreError::Internal(e.to_string()))?;
        let path = match data_dir {
            Some(d) => {
                std::fs::create_dir_all(d).map_err(|e| CoreError::Internal(e.to_string()))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700));
                }
                format!("{d}/kokogram-cache.db")
            }
            None => ":memory:".to_string(),
        };
        // Where the blocking high-water mark is kept, so a device can be asked how many threads its own use holds.

        let key = storage_key(data_dir)?;
        // The same key that protects the crypto state seals the outbox, so a copied database file opens neither.
        let cache = Cache::open_with_key(&path, key).map_err(|e| CoreError::Internal(e.to_string()))?;
        let (events, _) = broadcast::channel(256);
        let (inbox, inbox_rx) = mpsc::unbounded_channel();
        let saved = match (cache.kv_get("server"), cache.kv_get("token"), cache.kv_get("username")) {
            (Some(server), Some(token), Some(username)) => Some(Session { server, token, username }),
            _ => None,
        };
        let state = cache.kv_get("state").and_then(|j| serde_json::from_str::<State>(&j).ok());
        let inner = Arc::new(Inner {
            handle: rt.handle().clone(),
            cache,
            persist_token,
            key,
            session: Mutex::new(saved.clone()),
            state: Mutex::new(state),
            identity: Mutex::new(None),
            events,
            ws_tx: Mutex::new(None),
            inbox,
            keyless: Mutex::new(Vec::new()),
            online: AtomicBool::new(false),
            present: Mutex::new(Default::default()),
            foreground: Mutex::new(None),
            visible: AtomicBool::new(true),
            wake: Notify::new(),
            conn: Mutex::new(None),
            flush: tokio::sync::Mutex::new(()),
            high_water_path: Mutex::new(None),
            keys: tokio::sync::Mutex::new(()),
            busy: std::sync::Arc::new(tokio::sync::Semaphore::new(BLOCKING_CAP)),
            counter: AtomicU64::new(0),
            nonce: nanos(),
            // Nothing is sent until the account's settings are known: a failed read must not leave this device sending
            // typing indicators or read receipts the person turned off.
            privacy: Mutex::new((false, false, false)),
            last_typing: Mutex::new(None),
        });
        // The high-water file lives in the core's own directory, written when the mark rises.
        *lock(&inner.high_water_path) = data_dir.map(|d| std::path::PathBuf::from(format!("{d}/blocking-high-water")));
        if let Some(p) = lock(&inner.high_water_path).as_ref() {
            write_high_water(p, HIGH_WATER.load(Ordering::SeqCst));
        }
        inner.load_identity();
        let worker = inner.clone();
        rt.handle().spawn(async move { worker.inbox_worker(inbox_rx).await });
        if saved.is_some() {
            inner.start_conn();
        }
        Ok(Core { inner, _rt: Arc::new(RuntimeHolder(Some(rt))) })
    }

    async fn run<T: Send + 'static>(&self, f: impl Future<Output = Result<T, CoreError>> + Send + 'static) -> Result<T, CoreError> {
        self.inner.handle.spawn(f).await.map_err(|e| CoreError::Internal(e.to_string()))?
    }

    /// Runs one of this core's async calls to completion on the calling thread, for hosts that cannot use async (iOS 12).
    /// Never call it from inside the core's own runtime.
    pub fn block_on<T>(&self, f: impl Future<Output = T>) -> T {
        self.inner.handle.block_on(f)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.inner.events.subscribe()
    }

    pub fn events(&self) -> EventStream {
        EventStream(self.subscribe())
    }

    /// The most calls that have ever held a blocking thread at once, in this process.
    pub fn blocking_high_water(&self) -> usize {
        HIGH_WATER.load(Ordering::SeqCst)
    }

    pub fn is_online(&self) -> bool {
        self.inner.online.load(Ordering::SeqCst)
    }

    /// Whether this device's queue is sealed at rest, as the file itself says. A client that gets false is holding a
    /// queue it cannot vouch for, and the person is the one who needs to hear it: the notice every client shows for this
    /// is written once in `docs/decisions.md` and the words are the same on every screen.
    pub fn queue_sealed(&self) -> bool {
        self.inner.cache.queue_sealed()
    }

    /// The picture sent with a message, if any.
    pub fn picture(&self, message_id: i64) -> Option<Picture> {
        self.inner.cache.picture_get(message_id)
    }

    /// The profile picture `username` last sent us, if any.
    pub fn avatar(&self, username: &str) -> Option<Picture> {
        self.inner.cache.avatar_get(username)
    }

    /// The display name `username` last sent us, if any. Clients show the username when there is none.
    pub fn display_name(&self, username: &str) -> Option<String> {
        self.inner.cache.name_get(username)
    }

    /// Sets my display name, or clears it with an empty one. Every chat gets the new version.
    pub fn set_display_name(&self, name: &str) -> Result<(), CoreError> {
        let inner = &self.inner;
        inner.need_session()?;
        let name = name.trim();
        if name.chars().count() > 32 {
            return Err(CoreError::Invalid("A display name can be at most 32 characters.".into()));
        }
        if name.chars().any(|c| c.is_control()) {
            return Err(CoreError::Invalid("A display name cannot hold line breaks or control characters.".into()));
        }
        let clean = Some(name.to_string()).filter(|n| !n.is_empty());
        // Milliseconds, so a change right after another one still wins.
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        inner.cache.kv_set("name-mine", &serde_json::json!({ "name": clean, "ts": ts }).to_string());
        inner.cache.name_put(&inner.me(), clean.as_deref(), ts);
        inner.sync_name();
        inner.emit(Event::StateChanged);
        Ok(())
    }

    /// My own display name, as last set on this account.
    pub fn my_display_name(&self) -> Option<String> {
        self.inner.cache.name_get(&self.inner.me())
    }

    /// True when the server last said `username` has a live socket.
    pub fn user_online(&self, username: &str) -> bool {
        lock(&self.inner.present).contains(username)
    }

    pub fn session_info(&self) -> Option<SessionInfo> {
        self.inner.session().map(|s| SessionInfo { server: s.server, username: s.username })
    }

    /// The token, for hosts that keep it in a secure store.
    pub fn session_token(&self) -> Option<String> {
        self.inner.session().map(|s| s.token)
    }

    pub fn state(&self) -> Option<State> {
        lock(&self.inner.state).clone()
    }

    pub async fn sign_in(&self, server: String, username: String, password: String, register: bool, device: Option<String>) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        self.run(async move {
            // A new account gets its recovery phrase here, so the first screen after sign-up can show it.
            let phrase = if register {
                kokogram_core::normalize_username(&username).map_err(|e| CoreError::Invalid(format!("username: {e:?}")))?;
                Some(new_phrase()?)
            } else {
                None
            };
            let verifier = phrase.as_deref().map(recovery_verifier).transpose()?;
            let (srv, u) = (server.clone(), username.clone());
            let t = inner.blocking(move || rest::auth(&srv, register, &u, &password, device.as_deref(), verifier.as_deref())).await?;
            inner.start_session(server, t, phrase.as_deref(), true).await;
            Ok(())
        })
        .await
    }

    /// Signs in with the recovery phrase and sets a new password. Every other device is signed out.
    pub async fn recover_account(&self, server: String, username: String, phrase: String, password: String, device: Option<String>) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        self.run(async move {
            let phrase = kokogram_crypto::recovery::normalize(&phrase).map_err(|_| CoreError::Invalid("that is not a valid recovery phrase".into()))?;
            let verifier = recovery_verifier(&phrase)?;
            let srv = server.clone();
            let t = inner.blocking(move || rest::recover(&srv, &username, &verifier, &password, device.as_deref())).await?;
            // The phrase is still good, and this device now holds it.
            inner.start_session(server, t, Some(&phrase), false).await;
            Ok(())
        })
        .await
    }

    /// The recovery phrase this device holds, if any. A device that signed in with a password alone does not have it.
    pub fn recovery_phrase(&self) -> Option<String> {
        self.inner.cache.kv_get("recovery_phrase")
    }

    /// True from sign-up until the person says they saved the phrase.
    pub fn recovery_unconfirmed(&self) -> bool {
        self.inner.cache.kv_get("recovery_unconfirmed").is_some()
    }

    pub fn confirm_recovery_saved(&self) {
        self.inner.cache.kv_delete("recovery_unconfirmed");
    }

    /// Makes a new phrase, replacing the old one on the server. Needs the password.
    pub async fn new_recovery_phrase(&self, password: &str) -> Result<String, CoreError> {
        let phrase = new_phrase()?;
        let verifier = recovery_verifier(&phrase)?;
        self.api_put("/api/account/recovery".into(), serde_json::json!({ "password": password, "recovery": verifier })).await?;
        self.inner.cache.kv_set("recovery_phrase", &phrase);
        self.inner.cache.kv_set("recovery_unconfirmed", "1");
        Ok(phrase)
    }

    /// Whether the server has a recovery phrase on file for this account.
    pub async fn recovery_is_set(&self) -> Result<bool, CoreError> {
        let v = self.api_get("/api/account/recovery".into()).await?;
        Ok(v["set"].as_bool().unwrap_or(false))
    }

    /// For hosts that keep the token themselves. Starts the connection.
    pub fn restore_session(&self, server: String, username: String, token: String) {
        self.inner.cache.kv_set("server", &server);
        self.inner.cache.kv_set("username", &username);
        *lock(&self.inner.session) = Some(Session { server, token, username });
        self.inner.start_conn();
    }

    pub async fn sign_out(&self) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        self.run(async move {
            if let Some(s) = inner.session() {
                let _ = inner.blocking(move || rest::post(&s.server, Some(&s.token), "/api/logout", &serde_json::json!({})).map(|_| ())).await;
            }
            inner.sign_out_local("Signed out");
            Ok(())
        })
        .await
    }

    /// Call when the OS reports a network change: reconnects now instead of waiting out the backoff.
    pub fn network_changed(&self) {
        self.inner.wake.notify_one();
    }

    /// The chat the user is looking at. Messages there are marked read instead of notified.
    /// Called by the host when the app comes on screen and when it leaves it. Defaults to visible, so a client that
    /// never calls it behaves as it always did.
    pub fn set_visible(&self, visible: bool) {
        self.inner.visible.store(visible, Ordering::SeqCst);
    }

    pub fn set_foreground(&self, chat: Option<i64>) {
        *lock(&self.inner.foreground) = chat;
        if let Some(ch) = chat {
            self.inner.mark_read(ch);
        }
    }

    pub fn mark_read(&self, chat_id: i64) {
        self.inner.mark_read(chat_id);
    }

    /// Messages from others in `chat_id` that this device has not seen yet.
    pub fn unread(&self, chat_id: i64) -> i64 {
        self.inner.cache.unread(chat_id, &self.inner.me())
    }

    /// Stored messages ending before `before` (the newest page when `None`), oldest first. The server keeps
    /// no history, so this is everything there is.
    pub fn cached(&self, chat_id: i64, before: Option<i64>, limit: usize) -> Vec<Message> {
        self.inner.cache.messages(chat_id, before, limit)
    }

    /// Puts a refused message back in the queue. Returns false when there was nothing refused to retry.
    pub fn retry_send(&self, client_id: &str) -> bool {
        if !self.inner.cache.outbox_retry(client_id) {
            return false;
        }
        self.inner.emit(Event::OutboxChanged { chat_id: self.inner.cache.outbox_chat(client_id).unwrap_or(0) });
        self.inner.kick_flush();
        true
    }

    pub fn outbox(&self, chat_id: Option<i64>) -> Vec<OutboxItem> {
        self.inner.cache.outbox(chat_id)
    }

    /// Why a message is waiting, by client id, for the chat or for all of them. A row here is queued, not failed: it
    /// goes by itself when the reason stops being true, and until then the screen says who it is waiting for.
    pub fn outbox_waiting(&self, chat_id: Option<i64>) -> Vec<(String, String)> {
        self.inner.cache.outbox_waiting(chat_id)
    }

    /// Takes a message out of the queue and off the screen. For a message that can neither go nor be retried - one
    /// waiting for someone who may never install the app - this is the only thing the person can do with it, and a
    /// message that can neither send nor be removed is worse than one that failed, because a failure is over.
    pub fn discard_send(&self, client_id: &str) -> bool {
        let chat = self.inner.cache.outbox_chat(client_id);
        if !self.inner.cache.outbox_remove(client_id) {
            return false;
        }
        if let Some(chat_id) = chat {
            self.inner.emit(Event::OutboxChanged { chat_id });
        }
        true
    }

    /// The messages in this chat whose delete is still waiting to go out. The row says "sending" beside "message
    /// deleted" for these: the other devices still show the message until the queue drains.
    pub fn pending_deletes(&self, chat_id: i64) -> Vec<String> {
        self.inner
            .cache
            .outbox_kind(chat_id, "delete")
            .iter()
            .filter_map(|o| match serde_json::from_str::<Payload>(&o.payload) {
                Ok(Payload::Delete { target }) => Some(target),
                _ => None,
            })
            .collect()
    }

    /// Queues a message, seals it per device and sends it when connected. Returns its client id. Retries are idempotent.
    pub fn send(&self, chat_id: i64, content: &str, reply_to: Option<i64>) -> Result<String, CoreError> {
        let inner = &self.inner;
        inner.need_session()?;
        Self::check_text(content)?;
        let reply = reply_to.and_then(|id| inner.cache.get(id)).filter(|m| m.chat_id == chat_id).map(|m| Ref { author: m.author, id: m.client_id });
        let text = content.to_string();
        inner.queue(chat_id, "msg", content, reply_to, move |id| Payload::Msg { id: id.to_string(), text, reply, ts: now_secs(), image: None })
    }

    /// Sends a picture file with an optional caption. The file is drawn again at a sendable size (no camera
    /// metadata goes out). Decoding a large photo takes a moment: call this off the UI thread.
    pub fn send_picture(&self, chat_id: i64, caption: &str, file: &[u8], reply_to: Option<i64>) -> Result<String, CoreError> {
        let inner = &self.inner;
        inner.need_session()?;
        let image = prepare::picture(file).map_err(CoreError::Invalid)?;
        let text = if caption.trim().is_empty() { prepare::IMAGE_TEXT.to_string() } else { caption.to_string() };
        Self::check_text(&text)?;
        let reply = reply_to.and_then(|id| inner.cache.get(id)).filter(|m| m.chat_id == chat_id).map(|m| Ref { author: m.author, id: m.client_id });
        let content = text.clone();
        inner.queue(chat_id, "msg", &content, reply_to, move |id| Payload::Msg { id: id.to_string(), text, reply, ts: now_secs(), image: Some(image) })
    }

    /// Sets my profile picture from a picture file, or takes it back with `None`, and sends it to every chat,
    /// my own other devices included. Call it off the UI thread.
    pub fn set_avatar(&self, file: Option<&[u8]>) -> Result<(), CoreError> {
        let inner = &self.inner;
        inner.need_session()?;
        let image = file.map(prepare::avatar).transpose().map_err(CoreError::Invalid)?;
        // Milliseconds, so a change right after another one still wins. The web client counts the same way.
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        inner.cache.kv_set("avatar-mine", &serde_json::json!({ "image": image, "ts": ts }).to_string());
        inner.cache.avatar_put(&inner.me(), image.clone().and_then(Picture::from_wire).as_ref(), ts);
        inner.sync_avatar();
        inner.emit(Event::StateChanged);
        Ok(())
    }

    fn check_text(content: &str) -> Result<(), CoreError> {
        if content.trim().is_empty() {
            return Err(CoreError::Invalid("message is empty".into()));
        }
        if content.len() > kokogram_core::MESSAGE_MAX_BYTES {
            return Err(CoreError::Invalid(format!("message is longer than {} bytes", kokogram_core::MESSAGE_MAX_BYTES)));
        }
        Ok(())
    }

    fn own_message(&self, id: i64) -> Result<Message, CoreError> {
        let me = self.inner.need_session()?.username;
        match self.inner.cache.get(id) {
            Some(m) if m.author == me && !m.deleted => Ok(m),
            Some(_) => Err(CoreError::Invalid("you can only change your own messages".into())),
            None => Err(CoreError::Invalid("no such message".into())),
        }
    }

    /// Edits your own message here at once and tells the other devices as soon as there is a connection.
    /// Queued before it is applied: a queue that cannot store anything leaves the message as it was and says so,
    /// rather than changed on this screen and never sent to the other devices.
    pub fn edit(&self, id: i64, content: &str) -> Result<(), CoreError> {
        Self::check_text(content)?;
        let m = self.own_message(id)?;
        let at = now_secs();
        let target = m.client_id.clone();
        let text = content.to_string();
        self.inner.queue(m.chat_id, "edit", "", None, move |_| Payload::Edit { target, text, ts: at })?;
        self.inner.cache.set_content(id, content, at);
        self.inner.emit(Event::MessagesChanged { chat_id: m.chat_id });
        Ok(())
    }

    /// Deletes your own message here at once and on the other devices as soon as there is a connection. Queued before
    /// it is marked, for the same reason as an edit.
    pub fn delete(&self, id: i64) -> Result<(), CoreError> {
        let m = self.own_message(id)?;
        let target = m.client_id.clone();
        self.inner.queue(m.chat_id, "delete", "", None, move |_| Payload::Delete { target })?;
        self.inner.cache.mark_deleted(id);
        self.inner.emit(Event::MessagesChanged { chat_id: m.chat_id });
        Ok(())
    }

    pub fn typing(&self, chat_id: i64) {
        if !lock(&self.inner.privacy).2 {
            return;
        }
        // One frame every few seconds carries the same meaning as one per keystroke, and leaves the
        // connection's frame budget for the message itself.
        {
            let mut last = lock(&self.inner.last_typing);
            if let Some((chat, at)) = *last {
                if chat == chat_id && at.elapsed() < std::time::Duration::from_secs(3) {
                    return;
                }
            }
            *last = Some((chat_id, std::time::Instant::now()));
        }
        self.inner.frame(ClientMsg::Typing { chat_id });
    }

    /// The newest message of yours in `chat` that the other person has read, as this device numbers it.
    pub fn peer_read(&self, chat_id: i64) -> Option<i64> {
        let (_, peer) = self.inner.chat_info(chat_id)?;
        if peer == self.inner.me() {
            return None;
        }
        self.inner.cache.peer_read(chat_id, &peer)
    }

    /// The safety numbers shared with `username`, one per device of theirs this device has talked to.
    /// Both sides see the same digits for a pair of devices. Read them out or compare them in person.
    pub fn safety_numbers(&self, username: &str) -> Vec<(i64, String)> {
        let Some(own) = lock(&self.inner.identity).as_ref().map(|i| i.public_keys().0) else { return vec![] };
        self.inner.cache.pins_of(username).into_iter().map(|(d, idk)| (d, kokogram_crypto::safety_number(&own, &idk))).collect()
    }

    /// Trusts whatever identity `username`'s devices present next, after the user compared safety numbers.
    pub fn accept_key_change(&self, username: &str) {
        self.inner.cache.forget_peer(username);
        self.inner.emit(Event::StateChanged);
    }

    /// Searches stored messages, in one chat or across all of them.
    pub fn search(&self, query: &str, chat_id: Option<i64>, limit: usize) -> Vec<Message> {
        let chats: Vec<i64> = match (chat_id, self.state()) {
            (Some(c), _) => vec![c],
            (None, Some(st)) => st.chats.iter().map(|c| c.id).collect(),
            _ => vec![],
        };
        self.inner.cache.search(query, &chats, limit)
    }

    async fn api_post(&self, path: String, body: serde_json::Value) -> Result<serde_json::Value, CoreError> {
        let inner = self.inner.clone();
        self.run(async move {
            let s = inner.need_session()?;
            let v = inner.blocking(move || rest::post(&s.server, Some(&s.token), &path, &body)).await?;
            inner.refresh_state().await;
            Ok(v)
        })
        .await
    }

    async fn api_put(&self, path: String, body: serde_json::Value) -> Result<serde_json::Value, CoreError> {
        let inner = self.inner.clone();
        self.run(async move {
            let s = inner.need_session()?;
            inner.blocking(move || rest::put(&s.server, &s.token, &path, &body)).await
        })
        .await
    }

    async fn api_get(&self, path: String) -> Result<serde_json::Value, CoreError> {
        let inner = self.inner.clone();
        self.run(async move {
            let s = inner.need_session()?;
            inner.blocking(move || rest::get_json(&s.server, &s.token, &path)).await
        })
        .await
    }

    /// The account's synced appearance as `(theme, shape, accent)`, or None if never set or the server is unreachable.
    pub async fn appearance_get(&self) -> Option<(String, String, String)> {
        let v = self.api_get("/api/appearance".into()).await.ok()?;
        let a = v.get("appearance")?;
        Some((a["theme"].as_str()?.into(), a["shape"].as_str()?.into(), a["accent"].as_str().unwrap_or("").into()))
    }

    /// Saves the appearance on the account (last write wins). Returns the stored value.
    pub async fn appearance_set(&self, theme: &str, shape: &str, accent: &str) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        let body = serde_json::json!({ "theme": theme, "shape": shape, "accent": accent });
        self.run(async move {
            let s = inner.need_session()?;
            inner.blocking(move || rest::put(&s.server, &s.token, "/api/appearance", &body)).await.map(|_| ())
        })
        .await
    }

    /// Opens the dm with `username` (or the note to self for your own name). Idempotent. Returns the chat id.
    pub async fn open_chat(&self, username: &str) -> Result<i64, CoreError> {
        let v = self.api_post("/api/chats".into(), serde_json::json!({ "username": username })).await?;
        v["chat_id"].as_i64().ok_or_else(|| CoreError::Internal("bad reply".into()))
    }

    /// Makes a group you own with `members` (you are added). Returns the chat id.
    pub async fn create_group(&self, name: &str, members: &[String]) -> Result<i64, CoreError> {
        let v = self.api_post("/api/groups".into(), serde_json::json!({ "name": name, "members": members })).await?;
        v["chat_id"].as_i64().ok_or_else(|| CoreError::Internal("bad reply".into()))
    }

    /// Owner only.
    pub async fn add_group_member(&self, chat_id: i64, username: &str) -> Result<(), CoreError> {
        self.api_post(format!("/api/groups/{chat_id}/members"), serde_json::json!({ "username": username })).await.map(|_| ())
    }

    /// The owner removes `username`, or any member removes themselves to leave.
    pub async fn remove_group_member(&self, chat_id: i64, username: &str) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        let path = format!("/api/groups/{chat_id}/members/{username}");
        self.run(async move {
            let s = inner.need_session()?;
            inner.blocking(move || rest::delete(&s.server, &s.token, &path)).await?;
            inner.refresh_state().await;
            Ok(())
        })
        .await
    }

    /// Per-user flags on one chat. `None` leaves a flag alone.
    pub async fn set_chat_flags(&self, chat_id: i64, pinned: Option<bool>, muted: Option<bool>, archived: Option<bool>) -> Result<(), CoreError> {
        let mut body = serde_json::Map::new();
        if let Some(p) = pinned {
            body.insert("pinned".into(), p.into());
        }
        if let Some(m) = muted {
            body.insert("muted".into(), m.into());
        }
        if let Some(a) = archived {
            body.insert("archived".into(), a.into());
        }
        self.api_post(format!("/api/chats/{chat_id}/settings"), serde_json::Value::Object(body)).await.map(|_| ())
    }

    /// Usernames starting with `q` (empty on any failure: this only feeds a suggestion list).
    pub async fn search_users(&self, q: &str) -> Vec<String> {
        let enc: String = q.trim().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')).collect();
        let v = self.api_get(format!("/api/users?q={enc}")).await;
        v.ok().and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())).unwrap_or_default()
    }

    /// Blocks a person. Emits `StateChanged` like the other mutations, so a view already listening refreshes: the chat
    /// screen's composer stayed open to a blocked person because this returned without telling anyone (found by the iOS
    /// block scene).
    pub async fn block(&self, username: &str) -> Result<(), CoreError> {
        self.api_post(format!("/api/users/{username}/block"), serde_json::json!({})).await.map(|_| ())?;
        self.inner.emit(Event::StateChanged);
        Ok(())
    }

    pub async fn unblock(&self, username: &str) -> Result<(), CoreError> {
        self.api_post(format!("/api/users/{username}/unblock"), serde_json::json!({})).await.map(|_| ())?;
        self.inner.emit(Event::StateChanged);
        Ok(())
    }

    /// The blocked usernames, sorted.
    /// The people this account has blocked. The failure is returned rather than flattened into an empty list: an empty
    /// list is a fact about the account, and a server that could not be reached is not the same fact.
    pub async fn blocked(&self) -> Result<Vec<String>, CoreError> {
        let v = self.api_get("/api/blocks".into()).await?;
        Ok(v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default())
    }

    /// The account's devices, current first.
    pub async fn devices(&self) -> Result<Vec<DeviceInfo>, CoreError> {
        let v = self.api_get("/api/devices".into()).await?;
        serde_json::from_value(v).map_err(|e| CoreError::Internal(e.to_string()))
    }

    pub async fn revoke_device(&self, id: i64) -> Result<(), CoreError> {
        self.api_post("/api/devices/revoke".into(), serde_json::json!({ "id": id })).await.map(|_| ())
    }

    /// Revokes every device but the current one. Returns how many were revoked.
    pub async fn revoke_other_devices(&self) -> Result<i64, CoreError> {
        let v = self.api_post("/api/devices/revoke-others".into(), serde_json::json!({})).await?;
        Ok(v["revoked"].as_i64().unwrap_or(0))
    }

    pub async fn change_password(&self, current: &str, next: &str) -> Result<(), CoreError> {
        self.api_post("/api/account/password".into(), serde_json::json!({ "current": current, "next": next })).await.map(|_| ())
    }

    /// Deletes the account for good. `name` must be the exact username. Signs out locally on success.
    pub async fn delete_account(&self, name: &str) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        let username = self.session_info().ok_or(CoreError::NotSignedIn)?.username;
        if !username.eq_ignore_ascii_case(name) {
            return Err(CoreError::Invalid("type your username to confirm".into()));
        }
        let name = name.to_string();
        self.run(async move {
            let s = inner.need_session()?;
            inner.blocking(move || {
                let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).build();
                let r = agent
                    .delete(&format!("{}/api/account", rest::http_base(&s.server)))
                    .set("Authorization", &format!("Bearer {}", s.token))
                    .send_json(serde_json::json!({ "username": name }));
                match r {
                    Ok(_) => Ok(()),
                    Err(ureq::Error::Status(_, resp)) => Err(CoreError::Server(resp.into_json::<serde_json::Value>().ok().and_then(|v| v["error"].as_str().map(String::from)).unwrap_or_else(|| "request failed".into()))),
                    Err(ureq::Error::Transport(t)) => Err(CoreError::Network(t.to_string())),
                }
            })
            .await?;
            inner.sign_out_local("Account deleted");
            Ok(())
        })
        .await
    }

    /// The privacy settings as `(presence, read_receipts, typing)`, as the account has them.
    ///
    /// A failed read is returned as a failure, not as the values this device happens to be holding: those say what this
    /// device does, which is not the same claim as what the account says, and a switch drawn from them tells a person
    /// their account is set a way nobody asked about. The caller keeps the last values it had and says why they may be
    /// out of date.
    pub async fn settings_get(&self) -> Result<(bool, bool, bool), CoreError> {
        let v = self.api_get("/api/settings".into()).await?;
        let p = (
            v["presence"].as_bool().unwrap_or(true),
            v["read_receipts"].as_bool().unwrap_or(true),
            v["typing"].as_bool().unwrap_or(true),
        );
        *lock(&self.inner.privacy) = p;
        Ok(p)
    }

    pub async fn settings_set(&self, presence: bool, read_receipts: bool, typing: bool) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        let body = serde_json::json!({ "presence": presence, "read_receipts": read_receipts, "typing": typing });
        let r = self
            .run(async move {
                let s = inner.need_session()?;
                inner.blocking(move || rest::put(&s.server, &s.token, "/api/settings", &body)).await.map(|_| ())
            })
            .await;
        if r.is_ok() {
            *lock(&self.inner.privacy) = (presence, read_receipts, typing);
        }
        r
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_refusal_reaches_the_screen_in_our_words_and_not_the_servers() {
        assert_eq!(super::Inner::refusal_sentence("invalid", "the server refused this message"), "the server would not take this message");
        assert_eq!(super::Inner::refusal_sentence("invalid", "this message is too large to send to all the devices"), "this message is too large for the other devices to take");
        assert_eq!(super::Inner::refusal_sentence("forbidden", "forbidden"), "you cannot send to this chat");
        // A refusal while preparing a message: the block sentence is the server's own and is written for a person, so it
        // reaches the screen as it stands; a database string or a bare "internal error" never does.
        assert_eq!(super::Inner::prep_sentence("you cannot message this person"), "you cannot message this person");
        assert_eq!(super::Inner::prep_sentence("alice cannot be added to this group: one of you has blocked the other"),
                   "alice cannot be added to this group: one of you has blocked the other");
        assert_eq!(super::Inner::prep_sentence("SQLITE_CONSTRAINT: UNIQUE constraint failed"), "the server would not take this message");
        assert_eq!(super::Inner::prep_sentence("internal error"), "the server would not take this message");
        assert_eq!(super::Inner::refusal_sentence("db", "SQLITE_CONSTRAINT: UNIQUE constraint failed"), "the server could not store the message");
        let unknown = super::Inner::refusal_sentence("weird", "rqlite returned 500 at /db/execute");
        assert!(!unknown.contains("rqlite") && !unknown.contains("500"), "an unknown code never pastes the server's text: {unknown}");
        assert!(!unknown.is_empty(), "and it still says something");
    }

    use super::*;

    #[test]
    fn mention_matching() {
        assert!(mentions("hey @Bob look", "bob"));
        assert!(mentions("@bob", "bob"));
        assert!(mentions("ping @bob, ok", "bob"));
        assert!(!mentions("@bobby hi", "bob"));
        assert!(!mentions("mail bob@example.com", "bob"));
        assert!(!mentions("no mention", "bob"));
    }

    #[test]
    fn a_picture_and_a_profile_picture_from_another_client_are_kept_and_taken_back() {
        use crate::e2e::Image;
        use base64::Engine as _;
        let c = Core::open(None, false).unwrap();
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        let env = InEnvelope { id: 1, chat_id: 1, sender: "bob".into(), sender_device: 1, client_id: String::new(), prekey: false, body: String::new() };
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(1, 1, image::Rgba([10, 20, 30, 255]))).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let png = Image { mime: "image/png".into(), data: base64::engine::general_purpose::STANDARD.encode(bytes.into_inner()), w: 1, h: 1 };
        c.inner.apply(&env, Payload::Msg { id: "m1".into(), text: "[image]".into(), reply: None, ts: 5, image: Some(png.clone()) });
        c.inner.apply(&env, Payload::Msg { id: "m2".into(), text: "no picture".into(), reply: None, ts: 6, image: None });
        let shown = c.inner.cache.messages(1, None, 10);
        let pic = c.picture(shown[0].id).unwrap();
        assert_eq!((pic.mime.as_str(), pic.w, pic.h), ("image/png", 1, 1));
        assert!(!pic.bytes.is_empty());
        assert!(c.picture(shown[1].id).is_none());
        c.inner.apply(&env, Payload::Avatar { image: Some(png), ts: 10 });
        assert!(c.avatar("bob").is_some() && c.avatar("alice").is_none());
        c.inner.apply(&env, Payload::Avatar { image: None, ts: 11 });
        assert!(c.avatar("bob").is_none());
    }

    #[test]
    fn a_muted_chat_makes_no_sound() {
        // The notification is the sound. Android and the desktop both showed one for a muted chat, because neither asked
        // the core whether the chat was muted - so the switch silenced nothing. The core decides it once now.
        let c = Core::open(None, false).unwrap();
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        let chat = |muted: bool| kokogram_protocol::ChatInfo {
            id: 1,
            kind: ChatKind::Dm,
            peer: "bob".into(),
            pinned: false,
            muted,
            archived: false,
            owner: None,
            members: vec![],
            last_activity: 0,
        };
        let env = InEnvelope { id: 1, chat_id: 1, sender: "bob".into(), sender_device: 2, client_id: String::new(), prekey: false, body: String::new() };

        *lock(&c.inner.state) = Some(State { username: "alice".into(), chats: vec![chat(true)] });
        let mut events = c.events();
        c.inner.apply(&env, Payload::Msg { id: "m1".into(), text: "hi".into(), reply: None, ts: 1_700_000_000, image: None });
        let mut saw_notify = false;
        while let Ok(e) = events.0.try_recv() {
            if matches!(e, Event::Notify { .. }) {
                saw_notify = true;
            }
        }
        assert!(!saw_notify, "a muted chat must not raise a notification");

        *lock(&c.inner.state) = Some(State { username: "alice".into(), chats: vec![chat(false)] });
        let mut events = c.events();
        c.inner.apply(&env, Payload::Msg { id: "m2".into(), text: "again".into(), reply: None, ts: 1_700_000_100, image: None });
        let mut saw_notify = false;
        while let Ok(e) = events.0.try_recv() {
            if matches!(e, Event::Notify { .. }) {
                saw_notify = true;
            }
        }
        assert!(saw_notify, "an unmuted chat still makes its sound");
    }

    #[test]
    fn an_arriving_message_moves_its_chat_without_waiting_for_a_state_fetch() {
        // The list order is by activity, and the live path is the message itself: waiting for the next state fetch would
        // make the list right a round trip late, which is the case the ordering exists for.
        let c = Core::open(None, false).unwrap();
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        *lock(&c.inner.state) = Some(State {
            username: "alice".into(),
            chats: vec![kokogram_protocol::ChatInfo {
                id: 1,
                kind: ChatKind::Dm,
                peer: "bob".into(),
                pinned: false,
                muted: false,
                archived: false,
                owner: None,
                members: vec![],
                last_activity: 0,
            }],
        });
        let env = InEnvelope { id: 1, chat_id: 1, sender: "bob".into(), sender_device: 2, client_id: String::new(), prekey: false, body: String::new() };
        c.inner.apply(&env, Payload::Msg { id: "m1".into(), text: "hi".into(), reply: None, ts: 1_700_000_000, image: None });
        assert_eq!(
            c.state().unwrap().chats[0].last_activity,
            1_700_000_000,
            "the message's own timestamp moves the chat, with no state fetch in between"
        );
        // An older message never walks the chat backwards.
        c.inner.apply(&env, Payload::Msg { id: "m0".into(), text: "older".into(), reply: None, ts: 1_600_000_000, image: None });
        assert_eq!(c.state().unwrap().chats[0].last_activity, 1_700_000_000);
    }

    #[test]
    fn a_group_message_that_comes_before_its_key_waits_and_is_read_when_the_key_arrives() {
        let c = Core::open(None, false).unwrap();
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        let bob = Cache::open(":memory:").unwrap();
        let bob_key = [9u8; 32];
        let (sid, skey, _) = e2e::group_keys_needed(&bob, &bob_key, 1, &[("alice".into(), 1)]);
        let plain = serde_json::to_vec(&Payload::Msg { id: "g1".into(), text: "early".into(), reply: None, ts: 5, image: None }).unwrap();
        let body = e2e::group_seal(&bob, &bob_key, 1, &plain);
        let env = InEnvelope { id: 7, chat_id: 1, sender: "bob".into(), sender_device: 2, client_id: String::new(), prekey: false, body };

        c.block_on(c.inner.handle_envelope(env));
        assert!(c.inner.cache.messages(1, None, 10).is_empty());
        assert!(!c.inner.cache.is_processed(7), "it stays unacknowledged until it can be read");
        assert_eq!(lock(&c.inner.keyless).len(), 1);

        e2e::group_accept(&c.inner.cache, &c.inner.key, 1, "bob", 2, &sid, &skey).unwrap();
        // Any later envelope wakes the worker; this one was already handled.
        c.inner.cache.mark_processed(8);
        c.inner.inbox.send(InEnvelope { id: 8, chat_id: 1, sender: "bob".into(), sender_device: 2, client_id: String::new(), prekey: false, body: String::new() }).unwrap();
        let start = std::time::Instant::now();
        while c.inner.cache.messages(1, None, 10).is_empty() {
            assert!(start.elapsed() < Duration::from_secs(5), "the waiting message was never read");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(c.inner.cache.messages(1, None, 10)[0].content, "early");
        assert!(lock(&c.inner.keyless).is_empty());
    }

    #[test]
    fn send_validates_before_queueing() {
        let c = Core::open(None, false).unwrap();
        assert_eq!(c.send(1, "hi", None), Err(CoreError::NotSignedIn));
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        assert!(matches!(c.send(1, "   ", None), Err(CoreError::Invalid(_))));
        assert!(matches!(c.send(1, &"x".repeat(5000), None), Err(CoreError::Invalid(_))));
        let id = c.send(1, "queued while offline", None).unwrap();
        let out = c.outbox(None);
        assert_eq!((out.len(), out[0].client_id.as_str()), (1, id.as_str()));
    }

    #[test]
    fn edits_and_deletes_apply_locally_while_offline_and_only_to_your_own_messages() {
        let c = Core::open(None, false).unwrap();
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        let mine = c.inner.cache.put_message(&Message { id: 0, chat_id: 1, author: "alice".into(), client_id: "a".into(), content: "first".into(), reply_to: None, created: 1, edited: None, deleted: false }).unwrap();
        let theirs = c.inner.cache.put_message(&Message { id: 0, chat_id: 1, author: "bob".into(), client_id: "b".into(), content: "hi".into(), reply_to: None, created: 1, edited: None, deleted: false }).unwrap();
        c.edit(mine, "second").unwrap();
        assert_eq!(c.cached(1, None, 10)[0].content, "second");
        assert!(matches!(c.edit(theirs, "nope"), Err(CoreError::Invalid(_))));
        assert!(matches!(c.delete(theirs), Err(CoreError::Invalid(_))));
        c.delete(mine).unwrap();
        assert!(c.cached(1, None, 10)[0].deleted);
        assert_eq!(c.inner.cache.outbox_all().len(), 2, "both changes wait for a connection");
        assert!(c.outbox(None).is_empty(), "control items do not show as sending messages");
    }

    #[test]
    fn a_delete_that_cannot_be_queued_leaves_the_message_and_says_so() {
        let c = Core::open(None, false).unwrap();
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        let mine = c.inner.cache.put_message(&Message { id: 0, chat_id: 1, author: "alice".into(), client_id: "a".into(), content: "first".into(), reply_to: None, created: 1, edited: None, deleted: false }).unwrap();
        assert!(c.inner.cache.break_outbox());
        assert!(matches!(c.delete(mine), Err(CoreError::Invalid(_))), "a delete that cannot be queued is not a delete");
        assert!(!c.cached(1, None, 10)[0].deleted, "the message is still there, because nothing is on its way to the other devices");
        assert!(matches!(c.edit(mine, "second"), Err(CoreError::Invalid(_))));
        assert_eq!(c.cached(1, None, 10)[0].content, "first", "the words are what they were");
    }

    #[test]
    fn a_queued_delete_is_known_to_be_pending_until_it_goes_out() {
        let c = Core::open(None, false).unwrap();
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        let mine = c.inner.cache.put_message(&Message { id: 0, chat_id: 1, author: "alice".into(), client_id: "a".into(), content: "first".into(), reply_to: None, created: 1, edited: None, deleted: false }).unwrap();
        c.delete(mine).unwrap();
        assert!(c.cached(1, None, 10)[0].deleted);
        assert_eq!(c.pending_deletes(1), vec!["a".to_string()], "the row can say the delete has not gone out yet");
        assert!(c.pending_deletes(2).is_empty(), "another chat has no pending delete");
        // The queue draining is the outbox row going: the line goes with it.
        let row = c.inner.cache.outbox_kind(1, "delete").into_iter().next().unwrap();
        assert!(c.inner.cache.outbox_remove(&row.client_id));
        assert!(c.pending_deletes(1).is_empty());
    }

    #[test]
    fn a_queued_delete_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("kokogram-pending-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.to_str().unwrap();
        {
            let c = Core::open(Some(path), false).unwrap();
            c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
            let id = c.inner.cache.put_message(&Message { id: 0, chat_id: 1, author: "alice".into(), client_id: "a".into(), content: "first".into(), reply_to: None, created: 1, edited: None, deleted: false }).unwrap();
            c.delete(id).unwrap();
            assert_eq!(c.pending_deletes(1), vec!["a".to_string()]);
        }
        // The app is closed and opened again on the same database: the delete is still waiting, not lost with the process.
        let c = Core::open(Some(path), false).unwrap();
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        assert!(c.cached(1, None, 10)[0].deleted, "the message is still the tombstone it was");
        assert_eq!(c.pending_deletes(1), vec!["a".to_string()], "and the delete is still waiting to go out");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sealing_key_stays_put_and_is_private() {
        let dir = std::env::temp_dir().join(format!("kokogram-key-{}", std::process::id()));
        let d = dir.to_str().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = storage_key(Some(d)).unwrap();
        assert_eq!(storage_key(Some(d)).unwrap(), first);
        assert_ne!(storage_key(None).unwrap(), first);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join("storage.key")).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;

    fn devices(n: i64) -> Vec<OutEnvelope> {
        (0..n).map(|d| OutEnvelope { device_id: d, prekey: false, body: format!("b{d}") }).collect()
    }

    /// A message to more devices than one frame may carry: the parts have to cover every device once.
    #[test]
    fn more_devices_than_the_cap_is_split_without_losing_or_repeating_one() {
        let all = devices(24);
        let parts = Inner::split_envelopes(all.clone(), 20);
        assert_eq!(parts.len(), 2, "24 devices at 20 per frame is two frames");
        assert!(parts.iter().all(|p| p.len() <= 20), "no frame may carry more than the cap");
        let mut got: Vec<i64> = parts.iter().flatten().map(|e| e.device_id).collect();
        let mut want: Vec<i64> = all.iter().map(|e| e.device_id).collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "every device gets exactly one copy");
    }

    /// The row may only count as sent once every part is in. A dropped connection between parts leaves it
    /// unfinished, which is what makes the retry safe and the "sending" label honest.
    #[test]
    fn a_message_is_unfinished_until_the_last_part_is_acked() {
        assert!(!Inner::all_parts_acked(1, 2), "one of two parts is not a sent message");
        assert!(!Inner::all_parts_acked(0, 2));
        assert!(Inner::all_parts_acked(2, 2));
        assert!(Inner::all_parts_acked(3, 2), "a repeated ack still finishes it rather than leaving it stuck");
        assert!(!Inner::all_parts_acked(0, 0), "no parts is not a finished message");
    }

    #[test]
    fn a_message_that_fits_is_one_frame() {
        let parts = Inner::split_envelopes(devices(20), 20);
        assert_eq!(parts.len(), 1);
    }

    #[test]
    fn an_unknown_cap_still_sends_rather_than_building_one_oversized_frame() {
        let parts = Inner::split_envelopes(devices(3), 0);
        assert_eq!(parts.len(), 3);
    }
}

#[cfg(test)]
mod busy_tests {
    use super::*;

    /// A call that cannot get a thread comes back saying the client is busy, instead of waiting on a thread that may
    /// never come. Before this guard, `spawn_blocking` queued the task and the caller awaited a task that would not
    /// start - no error, no timeout, nothing anywhere to say why the client had stopped working.
    #[test]
    fn a_call_with_no_free_thread_is_told_the_client_is_busy() {
        let core = Core::open(None, false).unwrap();
        core.block_on(async {
            let mut held = Vec::new();
            for _ in 0..BLOCKING_CAP {
                held.push(core.inner.busy.clone().acquire_owned().await.unwrap());
            }
            let started = std::time::Instant::now();
            let r = core.inner.blocking(|| Ok::<i32, CoreError>(1)).await;
            assert!(
                matches!(r, Err(CoreError::Busy)),
                "with every slot taken the call must say the client is busy",
            );
            assert!(
                started.elapsed() >= BLOCKING_WAIT,
                "it must wait for a slot before giving up, not fail at once: {:?}",
                started.elapsed(),
            );
            drop(held);
            match core.inner.blocking(|| Ok::<i32, CoreError>(2)).await {
                Ok(v) => assert_eq!(v, 2),
                Err(_) => panic!("a call with a free slot must work again"),
            }
        });
    }

    /// How many blocking threads this process actually held at once, which is the number that says whether the pool's
    /// size was enough. Kept as a test because the phone stalled with three calls in flight against a pool of four and
    /// nothing could say what ordinary use held; the count and the file it is written to have to keep working.
    #[test]
    fn the_high_water_mark_says_how_many_threads_were_held_at_once() {
        let dir = std::env::temp_dir().join(format!("kokogram-high-water-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let core = Core::open(dir.to_str(), false).unwrap();
        // The counters are per process, and the rest of the suite shares it, so this test does not assume it starts at
        // zero: it asks what the count is after six of its own calls and that is the claim.

        // Six calls at once, each holding its thread long enough for the others to arrive.
        core.block_on(async {
            let mut all = Vec::new();
            for _ in 0..6 {
                all.push(core.inner.blocking(|| {
                    std::thread::sleep(Duration::from_millis(150));
                    Ok::<i32, CoreError>(1)
                }));
            }
            let done = futures_util::future::join_all(all).await;
            assert!(done.iter().all(|r| r.is_ok()), "every call must finish: {done:?}");
        });

        assert!(
            core.blocking_high_water() >= 6,
            "six calls in flight must be counted as six threads held, got {}",
            core.blocking_high_water(),
        );
        // The file a device reads is written by the same function the counter uses, proved directly: the counters are
        // process-wide and the rest of the suite shares the process, so which test owns the path at any moment is not
        // something this test can rely on.
        let path = dir.join("blocking-high-water");
        write_high_water(&path, 9);
        assert_eq!(std::fs::read_to_string(&path).unwrap_or_default().trim(), "9", "the mark must reach the file a device reads");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
