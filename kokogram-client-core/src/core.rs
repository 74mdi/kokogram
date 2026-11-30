use crate::cache::{Cache, OutboxItem};
use crate::rest;
use kokogram_protocol::{decode, encode, ChannelInfo, ClientMsg, Message, ServerMsg, State};
use futures_util::{FutureExt, SinkExt, StreamExt};
use std::fmt;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::{broadcast, mpsc, Notify};
use tokio_tungstenite::tungstenite::Message as T;

const PING_EVERY: Duration = Duration::from_secs(25);
const DEAD_AFTER: Duration = Duration::from_secs(60);
const PAGE: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub enum CoreError {
    Invalid(String),
    Network(String),
    Auth(String),
    Server(String),
    NotSignedIn,
    Internal(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Invalid(m) | CoreError::Server(m) | CoreError::Auth(m) => write!(f, "{m}"),
            CoreError::Network(m) => write!(f, "cannot reach server: {m}"),
            CoreError::NotSignedIn => write!(f, "not signed in"),
            CoreError::Internal(m) => write!(f, "internal error: {m}"),
        }
    }
}

impl std::error::Error for CoreError {}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Connected,
    Disconnected,
    SignedOut { reason: String },
    /// Servers, channels, members, roles or unread counts changed. Read `Core::state`.
    StateChanged,
    /// Cached messages of a channel changed. `channel_id` 0 means the whole cache was reset.
    MessagesChanged { channel_id: i64 },
    OutboxChanged { channel_id: i64 },
    /// The channel was read here or on another device; clear its notifications.
    ChannelRead { channel_id: i64 },
    Typing { channel_id: i64, username: String },
    /// Someone came online or went offline. Read `Core::user_online`.
    PresenceChanged,
    SendFailed { client_id: String, channel_id: i64, message: String },
    /// A message arrived over the socket for a channel the user is not looking at.
    Notify { channel_id: i64, message_id: i64, author: String, content: String, mention: bool, direct: bool },
}

/// Blocking event reader for hosts without an async runtime (the FFI layer).
pub struct EventStream(broadcast::Receiver<Event>);

pub enum Recv {
    Event(Event),
    /// Events were dropped because the reader was slow. Re-read state and the foreground channel.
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
pub struct MemberInfo {
    pub username: String,
    pub role: String,
    /// Unix ms.
    pub joined: i64,
    /// Unix ms.
    pub account_created: i64,
    pub messages: i64,
    pub online: bool,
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
    session: Mutex<Option<Session>>,
    state: Mutex<Option<State>>,
    events: broadcast::Sender<Event>,
    ws_tx: Mutex<Option<mpsc::UnboundedSender<ClientMsg>>>,
    online: AtomicBool,
    present: Mutex<std::collections::HashSet<String>>,
    foreground: Mutex<Option<i64>>,
    wake: Notify,
    conn: Mutex<Option<tokio::task::JoinHandle<()>>>,
    counter: AtomicU64,
    nonce: u64,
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

fn nanos() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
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

    fn frame(&self, m: ClientMsg) -> bool {
        lock(&self.ws_tx).as_ref().map(|tx| tx.send(m).is_ok()).unwrap_or(false)
    }

    fn save_state(&self, st: &State) {
        if let Ok(j) = serde_json::to_string(st) {
            self.cache.kv_set("state", &j);
        }
    }

    fn bump_last_seen(&self, id: i64) {
        let cur: i64 = self.cache.kv_get("last_seen").and_then(|v| v.parse().ok()).unwrap_or(0);
        if id > cur {
            self.cache.kv_set("last_seen", &id.to_string());
        }
    }

    fn with_channel<R>(&self, id: i64, f: impl FnOnce(&mut ChannelInfo, bool) -> R) -> Option<R> {
        let mut g = lock(&self.state);
        let st = g.as_mut()?;
        for s in st.servers.iter_mut() {
            if let Some(c) = s.channels.iter_mut().find(|c| c.id == id) {
                return Some(f(c, false));
            }
        }
        st.dms.iter_mut().find(|c| c.id == id).map(|c| f(c, true))
    }

    fn mark_read(&self, channel_id: i64) {
        let newest = self.cache.newest_id(channel_id).max(self.with_channel(channel_id, |c, _| c.last_id).unwrap_or(0));
        let had = self.with_channel(channel_id, |c, _| std::mem::replace(&mut c.unread, 0)).unwrap_or(0);
        if newest > 0 {
            self.frame(ClientMsg::Read { channel_id, message_id: newest });
        }
        if had > 0 {
            self.emit(Event::StateChanged);
        }
        self.emit(Event::ChannelRead { channel_id });
    }

    fn sign_out_local(&self, reason: &str) {
        if let Some(h) = lock(&self.conn).take() {
            h.abort();
        }
        *lock(&self.session) = None;
        *lock(&self.state) = None;
        *lock(&self.ws_tx) = None;
        self.online.store(false, Ordering::SeqCst);
        self.cache.clear_all();
        self.emit(Event::SignedOut { reason: reason.to_string() });
    }

    async fn blocking<T: Send + 'static>(&self, f: impl FnOnce() -> Result<T, CoreError> + Send + 'static) -> Result<T, CoreError> {
        self.handle.spawn_blocking(f).await.map_err(|e| CoreError::Internal(e.to_string()))?
    }

    async fn refresh_state(self: &Arc<Self>) {
        let Some(s) = self.session() else { return };
        match self.blocking(move || rest::state(&s.server, &s.token)).await {
            Ok(st) => {
                self.save_state(&st);
                *lock(&self.state) = Some(st);
                self.emit(Event::StateChanged);
            }
            Err(CoreError::Auth(_)) => self.sign_out_local("Your session ended. Sign in again."),
            Err(_) => {}
        }
    }

    async fn fetch_page(self: &Arc<Self>, channel: i64, before: Option<i64>) -> Result<usize, CoreError> {
        let s = self.need_session()?;
        let list = self.blocking(move || rest::history(&s.server, &s.token, channel, before, PAGE)).await?;
        let n = list.len();
        if let Some(max) = list.iter().map(|m| m.id).max() {
            self.bump_last_seen(max);
        }
        self.cache.put_messages(&list);
        self.emit(Event::MessagesChanged { channel_id: channel });
        Ok(n)
    }

    fn on_frame(self: &Arc<Self>, f: ServerMsg) {
        match f {
            ServerMsg::New { message } => {
                let ch = message.channel_id;
                self.bump_last_seen(message.id);
                self.cache.put_messages(std::slice::from_ref(&message));
                self.emit(Event::MessagesChanged { channel_id: ch });
                let me = self.session().map(|s| s.username).unwrap_or_default();
                if message.author == me {
                    return;
                }
                if *lock(&self.foreground) == Some(ch) {
                    self.mark_read(ch);
                } else {
                    let direct = self.with_channel(ch, |c, dm| {
                        // A state refresh that raced this frame may already count the message, and its last_id says so.
                        if message.id > c.last_id {
                            c.unread += 1;
                        }
                        c.last_id = c.last_id.max(message.id);
                        dm
                    });
                    self.emit(Event::StateChanged);
                    self.emit(Event::Notify { channel_id: ch, message_id: message.id, mention: mentions(&message.content, &me), direct: direct.unwrap_or(false), author: message.author, content: message.content });
                }
            }
            ServerMsg::Ack { message } => {
                let ch = message.channel_id;
                self.bump_last_seen(message.id);
                self.cache.put_messages(std::slice::from_ref(&message));
                self.cache.outbox_remove(&message.client_id);
                self.with_channel(ch, |c, _| c.last_id = c.last_id.max(message.id));
                self.emit(Event::OutboxChanged { channel_id: ch });
                self.emit(Event::MessagesChanged { channel_id: ch });
            }
            ServerMsg::Edited { message } => {
                let ch = message.channel_id;
                self.cache.put_messages(&[message]);
                self.emit(Event::MessagesChanged { channel_id: ch });
            }
            ServerMsg::Deleted { id, channel_id } => {
                self.cache.mark_deleted(id);
                self.emit(Event::MessagesChanged { channel_id });
            }
            ServerMsg::Presence { username, online } => {
                let changed = {
                    let mut p = lock(&self.present);
                    if online { p.insert(username) } else { p.remove(&username) }
                };
                if changed {
                    self.emit(Event::PresenceChanged);
                }
            }
            ServerMsg::Typing { channel_id, username } => self.emit(Event::Typing { channel_id, username }),
            ServerMsg::Rejected { client_id, message, .. } => {
                let channel_id = self.cache.outbox(None).iter().find(|o| o.client_id == client_id).map(|o| o.channel_id).unwrap_or(0);
                self.cache.outbox_remove(&client_id);
                self.emit(Event::OutboxChanged { channel_id });
                self.emit(Event::SendFailed { client_id, channel_id, message });
            }
            ServerMsg::ReadUpTo { channel_id, .. } => {
                if self.with_channel(channel_id, |c, _| std::mem::replace(&mut c.unread, 0)).unwrap_or(0) > 0 {
                    self.emit(Event::StateChanged);
                }
                self.emit(Event::ChannelRead { channel_id });
            }
            ServerMsg::StateChanged => {
                let me = self.clone();
                self.handle.spawn(async move { me.refresh_state().await });
            }
            ServerMsg::Welcome { .. } | ServerMsg::Pong => {}
            ServerMsg::Error { code, message } => {
                if code == "auth" {
                    self.sign_out_local(&message);
                }
            }
        }
    }

    /// Owns the socket for as long as a session exists: connect, Hello with last_seen, serve frames,
    /// reconnect with exponential backoff and jitter. `wake` skips the wait (network changed).
    async fn conn_loop(self: Arc<Self>) {
        let mut attempt = 0u32;
        loop {
            let Some(sess) = self.session() else { return };
            let last_seen: i64 = self.cache.kv_get("last_seen").and_then(|v| v.parse().ok()).unwrap_or(0);
            let _ = self.wake.notified().now_or_never(); // drop a stale wake-up
            if let Ok((ws, _)) = tokio_tungstenite::connect_async(rest::ws_url(&sess.server)).await {
                let (mut sink, mut stream) = ws.split();
                let hello = ClientMsg::Hello { token: sess.token.clone(), last_seen };
                if sink.send(T::Binary(encode(&hello))).await.is_ok() {
                    let (tx, mut rx) = mpsc::unbounded_channel::<ClientMsg>();
                    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + PING_EVERY, PING_EVERY);
                    let mut heard = tokio::time::Instant::now();
                    loop {
                        tokio::select! {
                            f = stream.next() => {
                                let Some(Ok(f)) = f else { break };
                                heard = tokio::time::Instant::now();
                                let T::Binary(b) = f else { continue };
                                let Ok(m) = decode::<ServerMsg>(&b) else { continue };
                                if let ServerMsg::Welcome { gap, .. } = &m {
                                    attempt = 0;
                                    *lock(&self.ws_tx) = Some(tx.clone());
                                    self.online.store(true, Ordering::SeqCst);
                                    if *gap {
                                        self.cache.clear_messages();
                                        self.emit(Event::MessagesChanged { channel_id: 0 });
                                    }
                                    for o in self.cache.outbox(None) {
                                        self.frame(ClientMsg::Send { channel_id: o.channel_id, client_id: o.client_id, content: o.content, reply_to: o.reply_to });
                                    }
                                    let me = self.clone();
                                    self.handle.spawn(async move {
                                        me.refresh_state().await;
                                        let fg = *lock(&me.foreground);
                                        if let Some(ch) = fg {
                                            let _ = me.fetch_page(ch, None).await;
                                        }
                                    });
                                    self.emit(Event::Connected);
                                    continue;
                                }
                                self.on_frame(m);
                            }
                            c = rx.recv() => {
                                let Some(c) = c else { break };
                                if sink.send(T::Binary(encode(&c))).await.is_err() { break }
                            }
                            _ = ping.tick() => {
                                if heard.elapsed() > DEAD_AFTER { break }
                                if sink.send(T::Binary(encode(&ClientMsg::Ping))).await.is_err() { break }
                            }
                            _ = self.wake.notified() => break,
                        }
                    }
                }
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
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs_f64(base * jitter)) => {}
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
    /// `data_dir` holds the cache database; `None` keeps everything in memory (tests).
    /// With `persist_token` false the token is never written to disk: the host app keeps it
    /// in a secure store and calls `restore_session` on start.
    pub fn open(data_dir: Option<&str>, persist_token: bool) -> Result<Core, CoreError> {
        let rt = Builder::new_multi_thread().worker_threads(1).max_blocking_threads(4).thread_name("kokogram-core").enable_all().build().map_err(|e| CoreError::Internal(e.to_string()))?;
        let path = match data_dir {
            Some(d) => {
                std::fs::create_dir_all(d).map_err(|e| CoreError::Internal(e.to_string()))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700));
                }
                let _ = kokogram_core::migrate_legacy_path(&std::path::Path::new(d).join("cord-cache.db"), &std::path::Path::new(d).join("kokogram-cache.db"));
                format!("{d}/kokogram-cache.db")
            }
            None => ":memory:".to_string(),
        };
        let cache = Cache::open(&path).map_err(|e| CoreError::Internal(e.to_string()))?;
        let (events, _) = broadcast::channel(256);
        let saved = match (cache.kv_get("server"), cache.kv_get("token"), cache.kv_get("username")) {
            (Some(server), Some(token), Some(username)) => Some(Session { server, token, username }),
            _ => None,
        };
        let state = cache.kv_get("state").and_then(|j| serde_json::from_str::<State>(&j).ok());
        let inner = Arc::new(Inner {
            handle: rt.handle().clone(),
            cache,
            persist_token,
            session: Mutex::new(saved.clone()),
            state: Mutex::new(state),
            events,
            ws_tx: Mutex::new(None),
            online: AtomicBool::new(false),
            present: Mutex::new(Default::default()),
            foreground: Mutex::new(None),
            wake: Notify::new(),
            conn: Mutex::new(None),
            counter: AtomicU64::new(0),
            nonce: nanos(),
        });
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

    pub fn is_online(&self) -> bool {
        self.inner.online.load(Ordering::SeqCst)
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

    pub async fn sign_in(&self, server: String, username: String, password: String, register: bool) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        self.run(async move {
            if register {
                kokogram_core::normalize_username(&username).map_err(|e| CoreError::Invalid(format!("username: {e:?}")))?;
            }
            let (srv, u) = (server.clone(), username.clone());
            let t = inner.blocking(move || rest::auth(&srv, register, &u, &password)).await?;
            if inner.session().map(|s| s.username != t.username || s.server != server).unwrap_or(false) {
                inner.cache.clear_all();
            }
            inner.cache.kv_set("server", &server);
            inner.cache.kv_set("username", &t.username);
            if inner.persist_token {
                inner.cache.kv_set("token", &t.token);
            }
            *lock(&inner.session) = Some(Session { server, token: t.token, username: t.username });
            inner.start_conn();
            inner.refresh_state().await;
            Ok(())
        })
        .await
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

    /// The channel the user is looking at. Messages there are marked read instead of notified.
    pub fn set_foreground(&self, channel: Option<i64>) {
        *lock(&self.inner.foreground) = channel;
        if let Some(ch) = channel {
            self.inner.mark_read(ch);
        }
    }

    pub fn mark_read(&self, channel_id: i64) {
        self.inner.mark_read(channel_id);
    }

    /// A page of messages ending before `before` (newest page when `None`), oldest first.
    /// Reads the cache and asks the server only when the cache cannot fill the page.
    pub async fn page(&self, channel_id: i64, before: Option<i64>, limit: usize) -> Result<Vec<Message>, CoreError> {
        let inner = self.inner.clone();
        self.run(async move {
            let cached = inner.cache.messages(channel_id, before, limit);
            if before.is_none() || cached.len() < limit {
                // Newest page always refreshes so edits and deletes made while away are applied.
                if let Err(e) = inner.fetch_page(channel_id, before).await {
                    if cached.is_empty() {
                        return Err(e);
                    }
                }
            }
            Ok(inner.cache.messages(channel_id, before, limit))
        })
        .await
    }

    /// Cache-only read for fast first paint and event-driven refresh.
    pub fn cached(&self, channel_id: i64, before: Option<i64>, limit: usize) -> Vec<Message> {
        self.inner.cache.messages(channel_id, before, limit)
    }

    pub fn outbox(&self, channel_id: Option<i64>) -> Vec<OutboxItem> {
        self.inner.cache.outbox(channel_id)
    }

    /// Queues a message and sends it when connected. Returns its client id. Retries are idempotent.
    pub fn send(&self, channel_id: i64, content: &str, reply_to: Option<i64>) -> Result<String, CoreError> {
        let inner = &self.inner;
        inner.need_session()?;
        if content.trim().is_empty() {
            return Err(CoreError::Invalid("message is empty".into()));
        }
        if content.len() > kokogram_core::MESSAGE_MAX_BYTES {
            return Err(CoreError::Invalid(format!("message is longer than {} bytes", kokogram_core::MESSAGE_MAX_BYTES)));
        }
        let client_id = format!("{:x}-{}", inner.nonce, inner.counter.fetch_add(1, Ordering::Relaxed));
        let item = OutboxItem { client_id: client_id.clone(), channel_id, content: content.to_string(), reply_to };
        inner.cache.outbox_add(&item);
        inner.emit(Event::OutboxChanged { channel_id });
        inner.frame(ClientMsg::Send { channel_id, client_id: client_id.clone(), content: item.content, reply_to });
        Ok(client_id)
    }

    fn online_frame(&self, m: ClientMsg) -> Result<(), CoreError> {
        self.inner.need_session()?;
        if self.inner.frame(m) { Ok(()) } else { Err(CoreError::Network("offline".into())) }
    }

    pub fn edit(&self, id: i64, content: &str) -> Result<(), CoreError> {
        self.online_frame(ClientMsg::Edit { id, content: content.to_string() })
    }

    pub fn delete(&self, id: i64) -> Result<(), CoreError> {
        self.online_frame(ClientMsg::Delete { id })
    }

    pub fn typing(&self, channel_id: i64) {
        self.inner.frame(ClientMsg::Typing { channel_id });
    }

    /// Searches cached messages. Scope: one channel, or all channels of one server, or everything.
    pub fn search(&self, query: &str, channel_id: Option<i64>, server_id: Option<i64>, limit: usize) -> Vec<Message> {
        let channels: Vec<i64> = match (channel_id, server_id, self.state()) {
            (Some(c), _, _) => vec![c],
            (None, Some(s), Some(st)) => st.servers.iter().find(|x| x.id == s).map(|x| x.channels.iter().map(|c| c.id).collect()).unwrap_or_default(),
            _ => vec![],
        };
        if channel_id.is_none() && server_id.is_some() && channels.is_empty() {
            return vec![];
        }
        self.inner.cache.search(query, &channels, limit)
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

    /// Facts about one member of a server (role, join date, message count, online now).
    pub async fn member_info(&self, server_id: i64, name: &str) -> Result<MemberInfo, CoreError> {
        let inner = self.inner.clone();
        let path = format!("/api/servers/{server_id}/members/{name}");
        let v = self
            .run(async move {
                let s = inner.need_session()?;
                inner.blocking(move || rest::get_json(&s.server, &s.token, &path)).await
            })
            .await?;
        Ok(MemberInfo {
            username: v["username"].as_str().unwrap_or_default().into(),
            role: v["role"].as_str().unwrap_or("member").into(),
            joined: v["joined"].as_i64().unwrap_or(0),
            account_created: v["account_created"].as_i64().unwrap_or(0),
            messages: v["messages"].as_i64().unwrap_or(0),
            online: v["online"].as_bool().unwrap_or(false),
        })
    }

    /// The account's synced appearance as `(theme, shape, accent)`, or None if never set or the server is unreachable.
    pub async fn appearance_get(&self) -> Option<(String, String, String)> {
        let inner = self.inner.clone();
        let v = self.run(async move {
            let s = inner.need_session()?;
            inner.blocking(move || rest::get_json(&s.server, &s.token, "/api/appearance")).await
        })
        .await
        .ok()?;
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

    pub async fn create_server(&self, name: &str) -> Result<i64, CoreError> {
        let v = self.api_post("/api/servers".into(), serde_json::json!({ "name": name })).await?;
        v["server_id"].as_i64().ok_or_else(|| CoreError::Internal("bad reply".into()))
    }

    pub async fn create_channel(&self, server_id: i64, name: &str) -> Result<i64, CoreError> {
        let v = self.api_post(format!("/api/servers/{server_id}/channels"), serde_json::json!({ "name": name })).await?;
        v["channel_id"].as_i64().ok_or_else(|| CoreError::Internal("bad reply".into()))
    }

    /// Rename the server and/or set its icon. `icon`: None leaves it, Some(None) clears it.
    pub async fn update_server(&self, server_id: i64, name: Option<String>, icon: Option<Option<kokogram_protocol::ServerIcon>>) -> Result<(), CoreError> {
        let mut body = serde_json::Map::new();
        if let Some(n) = name {
            body.insert("name".into(), n.into());
        }
        if let Some(i) = icon {
            body.insert("icon".into(), serde_json::to_value(i).unwrap_or(serde_json::Value::Null));
        }
        self.api_post(format!("/api/servers/{server_id}/settings"), serde_json::Value::Object(body)).await.map(|_| ())
    }

    pub async fn rename_channel(&self, channel_id: i64, name: &str) -> Result<(), CoreError> {
        self.api_post(format!("/api/channels/{channel_id}/rename"), serde_json::json!({ "name": name })).await.map(|_| ())
    }

    pub async fn delete_channel(&self, channel_id: i64) -> Result<(), CoreError> {
        self.api_post(format!("/api/channels/{channel_id}/delete"), serde_json::json!({})).await.map(|_| ())
    }

    pub async fn create_category(&self, server_id: i64, name: &str) -> Result<(), CoreError> {
        self.api_post(format!("/api/servers/{server_id}/categories"), serde_json::json!({ "name": name })).await.map(|_| ())
    }

    pub async fn rename_category(&self, id: i64, name: &str) -> Result<(), CoreError> {
        self.api_post(format!("/api/categories/{id}/rename"), serde_json::json!({ "name": name })).await.map(|_| ())
    }

    pub async fn delete_category(&self, id: i64) -> Result<(), CoreError> {
        self.api_post(format!("/api/categories/{id}/delete"), serde_json::json!({})).await.map(|_| ())
    }

    pub async fn set_channel_category(&self, channel_id: i64, category: Option<i64>) -> Result<(), CoreError> {
        self.api_post(format!("/api/channels/{channel_id}/category"), serde_json::json!({ "category": category })).await.map(|_| ())
    }

    /// Adds a webhook to a server channel (admins and owners). Returns the full URL to POST
    /// `{"content": "..."}` to. The secret in it is shown only now.
    pub async fn create_webhook(&self, channel_id: i64, name: &str) -> Result<String, CoreError> {
        let server = self.session_info().ok_or(CoreError::NotSignedIn)?.server;
        let v = self.api_post(format!("/api/channels/{channel_id}/webhooks"), serde_json::json!({ "name": name })).await?;
        let path = v["path"].as_str().ok_or_else(|| CoreError::Internal("bad reply".into()))?;
        Ok(format!("{}{path}", server.trim_end_matches('/')))
    }

    pub async fn create_invite(&self, server_id: i64) -> Result<String, CoreError> {
        let v = self.api_post(format!("/api/servers/{server_id}/invites"), serde_json::json!({})).await?;
        v["code"].as_str().map(String::from).ok_or_else(|| CoreError::Internal("bad reply".into()))
    }

    pub async fn join_server(&self, code: &str) -> Result<i64, CoreError> {
        let v = self.api_post("/api/join".into(), serde_json::json!({ "code": code.trim() })).await?;
        v["server_id"].as_i64().ok_or_else(|| CoreError::Internal("bad reply".into()))
    }

    /// Owner only. `name` must be the server's exact name, so a stray call cannot wipe a server.
    pub async fn delete_server(&self, server_id: i64, name: &str) -> Result<(), CoreError> {
        self.api_post(format!("/api/servers/{server_id}/delete"), serde_json::json!({ "name": name })).await.map(|_| ())
    }

    pub async fn leave_server(&self, server_id: i64) -> Result<(), CoreError> {
        self.api_post(format!("/api/servers/{server_id}/leave"), serde_json::json!({})).await.map(|_| ())
    }

    pub async fn open_dm(&self, username: &str) -> Result<i64, CoreError> {
        let v = self.api_post("/api/dms".into(), serde_json::json!({ "username": username })).await?;
        v["channel_id"].as_i64().ok_or_else(|| CoreError::Internal("bad reply".into()))
    }

    /// Usernames starting with `q` (empty on any failure: this only feeds a suggestion list).
    pub async fn search_users(&self, q: &str) -> Vec<String> {
        let inner = self.inner.clone();
        let enc: String = q.trim().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')).collect();
        let path = format!("/api/users?q={enc}");
        let v = self.run(async move {
            let s = inner.need_session()?;
            inner.blocking(move || rest::get_json(&s.server, &s.token, &path)).await
        }).await;
        v.ok().and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())).unwrap_or_default()
    }

    pub async fn set_admin(&self, server_id: i64, username: &str, admin: bool) -> Result<(), CoreError> {
        self.api_post(format!("/api/servers/{server_id}/members/{username}/role"), serde_json::json!({ "role": if admin { "admin" } else { "member" } })).await.map(|_| ())
    }

    pub async fn kick(&self, server_id: i64, username: &str) -> Result<(), CoreError> {
        let inner = self.inner.clone();
        let u = username.to_string();
        self.run(async move {
            let s = inner.need_session()?;
            inner.blocking(move || rest::delete(&s.server, &s.token, &format!("/api/servers/{server_id}/members/{u}"))).await?;
            inner.refresh_state().await;
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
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
    fn send_validates_before_queueing() {
        let c = Core::open(None, false).unwrap();
        assert_eq!(c.send(1, "hi", None), Err(CoreError::NotSignedIn));
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        assert!(matches!(c.send(1, "   ", None), Err(CoreError::Invalid(_))));
        assert!(matches!(c.send(1, &"x".repeat(5000), None), Err(CoreError::Invalid(_))));
        let id = c.send(1, "queued while offline", None).unwrap();
        let out = c.outbox(None);
        assert_eq!((out.len(), out[0].client_id.as_str()), (1, id.as_str()));
        assert!(matches!(c.edit(1, "x"), Err(CoreError::Network(_))), "edits need a live socket");
    }
}
