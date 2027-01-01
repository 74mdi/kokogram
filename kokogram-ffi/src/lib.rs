//! Kotlin-facing surface of kokogram-client-core, generated with UniFFI proc-macros.
//! Rules kept on purpose: ids and small records cross the boundary, never whole histories;
//! one listener receives every event; blocking work stays inside the core's own runtime.
use kokogram_client_core as core;
use kokogram_client_core::markdown;
use std::sync::{Arc, Mutex};

uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Error)]
pub enum FfiError {
    Invalid { reason: String },
    Network { reason: String },
    Auth { reason: String },
    Server { reason: String },
    NotSignedIn,
    Internal { reason: String },
}

impl std::fmt::Display for FfiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl From<core::CoreError> for FfiError {
    fn from(e: core::CoreError) -> Self {
        use core::CoreError as E;
        match e {
            E::Invalid(reason) => FfiError::Invalid { reason },
            E::Network(reason) => FfiError::Network { reason },
            E::Auth(reason) => FfiError::Auth { reason },
            E::Server(reason) => FfiError::Server { reason },
            E::NotSignedIn => FfiError::NotSignedIn,
            E::Internal(reason) => FfiError::Internal { reason },
            // Transient and retryable, which is what the Network error already means to every client. A new variant
            // would change the generated bindings for a condition the callers treat the same way.
            E::Busy => FfiError::Network { reason: "the client is busy; try again".into() },
        }
    }
}

/// A picture to draw: the bytes of a PNG, JPEG or WebP file.
#[derive(uniffi::Record)]
pub struct FfiPicture {
    pub mime: String,
    pub bytes: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

impl From<core::Picture> for FfiPicture {
    fn from(p: core::Picture) -> Self {
        FfiPicture { mime: p.mime, bytes: p.bytes, w: p.w, h: p.h }
    }
}

#[derive(uniffi::Record)]
pub struct FfiMessage {
    pub id: i64,
    pub chat_id: i64,
    pub author: String,
    pub client_id: String,
    pub content: String,
    pub reply_to: Option<i64>,
    pub created: i64,
    pub edited: Option<i64>,
    pub deleted: bool,
}

impl From<core::Message> for FfiMessage {
    fn from(m: core::Message) -> Self {
        FfiMessage { id: m.id, chat_id: m.chat_id, author: m.author, client_id: m.client_id, content: m.content, reply_to: m.reply_to, created: m.created, edited: m.edited, deleted: m.deleted }
    }
}

/// One run of a message with its style flags, from kokogram-client-core's markdown. `link` is an http(s) address.
#[derive(uniffi::Record)]
pub struct FfiMdSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub spoiler: bool,
    pub link: Option<String>,
}

#[derive(uniffi::Enum)]
pub enum FfiMdKind {
    Para,
    Quote,
    Pre,
}

#[derive(uniffi::Record)]
pub struct FfiMdBlock {
    pub kind: FfiMdKind,
    pub spans: Vec<FfiMdSpan>,
}

/// A message split into paragraphs, quotes and code blocks of styled runs. Never produces markup.
#[uniffi::export]
pub fn parse_markdown(text: String) -> Vec<FfiMdBlock> {
    markdown::parse(&text)
        .into_iter()
        .map(|b| FfiMdBlock {
            kind: match b.kind {
                markdown::BlockKind::Para => FfiMdKind::Para,
                markdown::BlockKind::Quote => FfiMdKind::Quote,
                markdown::BlockKind::Pre => FfiMdKind::Pre,
            },
            spans: b.spans.into_iter().map(|s| FfiMdSpan { text: s.text, bold: s.bold, italic: s.italic, strike: s.strike, code: s.code, spoiler: s.spoiler, link: s.link }).collect(),
        })
        .collect()
}

/// True when the text has letters and all of them are from a right-to-left script.
#[uniffi::export]
pub fn is_rtl(text: String) -> bool {
    markdown::is_rtl(&text)
}

#[derive(uniffi::Record)]
pub struct FfiSafetyNumber {
    pub device: i64,
    pub number: String,
}

#[derive(uniffi::Record)]
pub struct FfiChat {
    pub id: i64,
    /// "self", "dm" or "group".
    pub kind: String,
    /// The other user for a dm, your own username for the note to self, the name of a group.
    pub peer: String,
    pub pinned: bool,
    pub muted: bool,
    pub archived: bool,
    /// Groups only, empty otherwise.
    pub owner: String,
    pub members: Vec<String>,
    /// When the newest message was written, on the server's clock; 0 when there is none yet.
    pub last_activity: i64,
}

impl From<core::ChatInfo> for FfiChat {
    fn from(c: core::ChatInfo) -> Self {
        FfiChat {
            id: c.id,
            kind: match c.kind {
                core::ChatKind::SelfChat => "self".into(),
                core::ChatKind::Dm => "dm".into(),
                core::ChatKind::Group => "group".into(),
            },
            peer: c.peer,
            pinned: c.pinned,
            muted: c.muted,
            archived: c.archived,
            owner: c.owner.unwrap_or_default(),
            members: c.members,
            last_activity: c.last_activity,
        }
    }
}

/// The account's synced look: theme name, shape name and an accent as `#rrggbb` or empty.
#[derive(uniffi::Record)]
pub struct FfiAppearance {
    pub theme: String,
    pub shape: String,
    pub accent: String,
}

#[derive(uniffi::Record)]
pub struct FfiPrivacy {
    pub presence: bool,
    pub read_receipts: bool,
    pub typing: bool,
}

#[derive(uniffi::Record)]
pub struct FfiDevice {
    pub id: i64,
    pub name: String,
    pub created: i64,
    pub last_active: i64,
    pub current: bool,
}

impl From<core::DeviceInfo> for FfiDevice {
    fn from(d: core::DeviceInfo) -> Self {
        FfiDevice { id: d.id, name: d.name, created: d.created, last_active: d.last_active, current: d.current }
    }
}

#[derive(uniffi::Record)]
pub struct FfiState {
    pub username: String,
    pub chats: Vec<FfiChat>,
}

impl From<core::State> for FfiState {
    fn from(s: core::State) -> Self {
        FfiState { username: s.username, chats: s.chats.into_iter().map(Into::into).collect() }
    }
}

#[derive(uniffi::Record)]
pub struct FfiOutboxItem {
    pub client_id: String,
    pub chat_id: i64,
    pub content: String,
    pub reply_to: Option<i64>,
    /// The server refused it. The message is kept so the screen can show it as not sent, with a way to try again.
    pub failed: bool,
    /// Whether this file recorded the row as prepared: 'prepared', 'unprepared', 'queued' or 'unknown'. Only
    /// 'unprepared' has words on a screen; the other three draw exactly as they did before this field existed.
    pub prep: String,
}

/// A message waiting for something that is not the network, and the reason in a person's words.
#[derive(uniffi::Record)]
pub struct FfiWaiting {
    pub client_id: String,
    pub reason: String,
}

#[derive(uniffi::Record)]
pub struct FfiSession {
    pub server: String,
    pub username: String,
}

#[derive(uniffi::Enum)]
pub enum FfiEvent {
    Connected,
    Disconnected,
    SignedOut { reason: String },
    StateChanged,
    MessagesChanged { chat_id: i64 },
    OutboxChanged { chat_id: i64 },
    ChatRead { chat_id: i64 },
    /// The other person read messages of yours in this chat. Read `peer_read`.
    Receipt { chat_id: i64 },
    Typing { chat_id: i64, username: String },
    PresenceChanged,
    SendFailed { client_id: String, chat_id: i64, message: String },
    Notify { chat_id: i64, message_id: i64, author: String, content: String, mention: bool, direct: bool },
    KeyChanged { username: String },
    DecryptFailed { username: String },
}

impl From<core::Event> for FfiEvent {
    fn from(e: core::Event) -> Self {
        use core::Event as E;
        match e {
            E::Connected => FfiEvent::Connected,
            E::Disconnected => FfiEvent::Disconnected,
            E::SignedOut { reason } => FfiEvent::SignedOut { reason },
            E::StateChanged => FfiEvent::StateChanged,
            E::MessagesChanged { chat_id } => FfiEvent::MessagesChanged { chat_id },
            E::OutboxChanged { chat_id } => FfiEvent::OutboxChanged { chat_id },
            E::ChatRead { chat_id } => FfiEvent::ChatRead { chat_id },
            E::Receipt { chat_id } => FfiEvent::Receipt { chat_id },
            E::Typing { chat_id, username } => FfiEvent::Typing { chat_id, username },
            E::PresenceChanged => FfiEvent::PresenceChanged,
            E::SendFailed { client_id, chat_id, message } => FfiEvent::SendFailed { client_id, chat_id, message },
            E::Notify { chat_id, message_id, author, content, mention, direct } => FfiEvent::Notify { chat_id, message_id, author, content, mention, direct },
            E::KeyChanged { username } => FfiEvent::KeyChanged { username },
            E::DecryptFailed { username } => FfiEvent::DecryptFailed { username },
        }
    }
}

/// Implemented in Kotlin. Called from a core thread, so the implementation must hand off to its own dispatcher.
#[uniffi::export(with_foreign)]
pub trait EventListener: Send + Sync {
    fn on_event(&self, event: FfiEvent);
}

#[derive(uniffi::Object)]
pub struct KokogramCore {
    core: core::Core,
    listener_started: Mutex<bool>,
}

#[uniffi::export]
impl KokogramCore {
    /// `data_dir` holds the SQLite cache. With `persist_token` false the token never touches disk;
    /// Android keeps it in a Keystore-backed store and calls `restore_session`.
    #[uniffi::constructor]
    pub fn open(data_dir: Option<String>, persist_token: bool) -> Result<Arc<Self>, FfiError> {
        let core = core::Core::open(data_dir.as_deref(), persist_token)?;
        Ok(Arc::new(KokogramCore { core, listener_started: Mutex::new(false) }))
    }

    /// Starts delivering events to `listener`. Only the first call has an effect.
    pub fn start_events(&self, listener: Arc<dyn EventListener>) {
        let mut started = self.listener_started.lock().unwrap_or_else(|e| e.into_inner());
        if *started {
            return;
        }
        *started = true;
        let mut rx = self.core.events();
        if self.core.is_online() {
            listener.on_event(FfiEvent::Connected);
        }
        std::thread::Builder::new()
            .name("kokogram-events".into())
            .spawn(move || loop {
                match rx.recv() {
                    core::Recv::Event(e) => listener.on_event(e.into()),
                    core::Recv::Lagged => {
                        listener.on_event(FfiEvent::MessagesChanged { chat_id: 0 });
                        listener.on_event(FfiEvent::StateChanged);
                    }
                    core::Recv::Closed => return,
                }
            })
            .ok();
    }

    pub fn is_online(&self) -> bool {
        self.core.is_online()
    }

    /// Whether the queue on this device is sealed at rest. False means the app cannot vouch for it and has to say so.
    pub fn queue_sealed(&self) -> bool {
        self.core.queue_sealed()
    }

    pub fn user_online(&self, username: String) -> bool {
        self.core.user_online(&username)
    }

    /// The picture sent with this message, if it had one.
    pub fn picture(&self, message_id: i64) -> Option<FfiPicture> {
        self.core.picture(message_id).map(Into::into)
    }

    /// The profile picture this user last sent you, if any.
    pub fn avatar(&self, username: String) -> Option<FfiPicture> {
        self.core.avatar(&username).map(Into::into)
    }

    /// The display name this person last sent, if any. Clients show the username when there is none.
    pub fn display_name(&self, username: String) -> Option<String> {
        self.core.display_name(&username)
    }

    /// My own display name, as last set on this account.
    pub fn my_display_name(&self) -> Option<String> {
        self.core.my_display_name()
    }

    /// Sets my display name, or clears it with an empty one.
    pub fn set_display_name(&self, name: String) -> Result<(), FfiError> {
        Ok(self.core.set_display_name(&name)?)
    }

    pub fn session(&self) -> Option<FfiSession> {
        self.core.session_info().map(|s| FfiSession { server: s.server, username: s.username })
    }

    /// The recovery phrase this device holds, if any.
    pub fn recovery_phrase(&self) -> Option<String> {
        self.core.recovery_phrase()
    }

    /// True from sign-up until `confirm_recovery_saved`.
    pub fn recovery_unconfirmed(&self) -> bool {
        self.core.recovery_unconfirmed()
    }

    pub fn confirm_recovery_saved(&self) {
        self.core.confirm_recovery_saved();
    }

    pub fn session_token(&self) -> Option<String> {
        self.core.session_token()
    }

    pub fn state(&self) -> Option<FfiState> {
        self.core.state().map(Into::into)
    }

    pub fn restore_session(&self, server: String, username: String, token: String) {
        self.core.restore_session(server, username, token)
    }

    pub fn network_changed(&self) {
        self.core.network_changed()
    }

    /// Called by the host when the app comes on screen and when it leaves it: nothing is marked read while it is away.
    pub fn set_visible(&self, visible: bool) {
        self.core.set_visible(visible)
    }

    pub fn set_foreground(&self, chat_id: Option<i64>) {
        self.core.set_foreground(chat_id)
    }

    pub fn mark_read(&self, chat_id: i64) {
        self.core.mark_read(chat_id)
    }

    /// The newest message of yours in this chat that the other person has read, or none.
    pub fn peer_read(&self, chat_id: i64) -> Option<i64> {
        self.core.peer_read(chat_id)
    }

    /// Messages from others in the chat that this device has not seen yet.
    pub fn unread(&self, chat_id: i64) -> i64 {
        self.core.unread(chat_id)
    }

    /// The safety numbers shared with `username`: `(their device id, 60 digits)`, one per device.
    pub fn safety_numbers(&self, username: String) -> Vec<FfiSafetyNumber> {
        self.core.safety_numbers(&username).into_iter().map(|(device, number)| FfiSafetyNumber { device, number }).collect()
    }

    /// Trusts the keys `username`'s devices present next. Call it only after the numbers were compared.
    pub fn accept_key_change(&self, username: String) {
        self.core.accept_key_change(&username)
    }

    /// Stored messages ending before `before`, oldest first. The server keeps no history.
    pub fn cached(&self, chat_id: i64, before: Option<i64>, limit: u32) -> Vec<FfiMessage> {
        self.core.cached(chat_id, before, limit as usize).into_iter().map(Into::into).collect()
    }

    pub fn outbox(&self, chat_id: Option<i64>) -> Vec<FfiOutboxItem> {
        self.core.outbox(chat_id).into_iter().map(|o| FfiOutboxItem { client_id: o.client_id, chat_id: o.chat_id, content: o.content, reply_to: o.reply_to, failed: o.failed, prep: o.prep }).collect()
    }

    /// Puts a message the server refused back in the queue. False when there was nothing refused to retry.
    pub fn retry_send(&self, client_id: String) -> bool {
        self.core.retry_send(&client_id)
    }

    /// Why messages are waiting, by client id, for one chat or all of them. A row here is queued, not failed: it goes by
    /// itself when the reason stops being true, so the screen draws it as waiting rather than as a failure.
    pub fn outbox_waiting(&self, chat_id: Option<i64>) -> Vec<FfiWaiting> {
        self.core.outbox_waiting(chat_id).into_iter().map(|(client_id, reason)| FfiWaiting { client_id, reason }).collect()
    }

    /// Takes a message out of the queue and off the screen. For a message that can neither go nor be retried - one waiting
    /// for someone who may never install the app - this is the only thing a person can do with it.
    pub fn discard_send(&self, client_id: String) -> bool {
        self.core.discard_send(&client_id)
    }

    /// Queues the message and returns its client id. Delivery is retried until the server accepts or refuses it.
    pub fn send(&self, chat_id: i64, content: String, reply_to: Option<i64>) -> Result<String, FfiError> {
        Ok(self.core.send(chat_id, &content, reply_to)?)
    }

    /// Queues a picture file with an optional caption. The file is decoded and sent drawn again, so run this off the UI thread.
    pub fn send_picture(&self, chat_id: i64, caption: String, file: Vec<u8>, reply_to: Option<i64>) -> Result<String, FfiError> {
        Ok(self.core.send_picture(chat_id, &caption, &file, reply_to)?)
    }

    /// Sets my profile picture from a picture file, or takes it back with none. Run this off the UI thread.
    pub fn set_avatar(&self, file: Option<Vec<u8>>) -> Result<(), FfiError> {
        Ok(self.core.set_avatar(file.as_deref())?)
    }

    pub fn edit(&self, id: i64, content: String) -> Result<(), FfiError> {
        Ok(self.core.edit(id, &content)?)
    }

    pub fn delete(&self, id: i64) -> Result<(), FfiError> {
        Ok(self.core.delete(id)?)
    }

    /// The messages in this chat whose delete is still waiting to go out. A client draws these as "sending" beside
    /// "message deleted": the other devices still show the message until the queue drains.
    pub fn pending_deletes(&self, chat_id: i64) -> Vec<String> {
        self.core.pending_deletes(chat_id)
    }

    pub fn typing(&self, chat_id: i64) {
        self.core.typing(chat_id)
    }

    pub fn search(&self, query: String, chat_id: Option<i64>, limit: u32) -> Vec<FfiMessage> {
        self.core.search(&query, chat_id, limit as usize).into_iter().map(Into::into).collect()
    }
}

/// The calls that talk to the server. Each is an async function in the Kotlin binding. The `blocking` feature
/// turns them into plain blocking functions that run on the core's own runtime, so the Swift binding needs
/// no Swift concurrency and the iPhone app can target iOS 12. One of the two is built, never both.
macro_rules! net {
    ($($(#[$m:meta])* fn $name:ident(&$s:ident $(, $a:ident: $t:ty)*) -> $r:ty $body:block)*) => {
        #[cfg(not(feature = "blocking"))]
        #[uniffi::export]
        impl KokogramCore {
            $($(#[$m])* pub async fn $name(&$s $(, $a: $t)*) -> $r $body)*
        }

        #[cfg(feature = "blocking")]
        #[uniffi::export]
        impl KokogramCore {
            $($(#[$m])* pub fn $name(&$s $(, $a: $t)*) -> $r {
                let call = async $body;
                $s.core.block_on(call)
            })*
        }
    };
}

net! {
    fn sign_in(&self, server: String, username: String, password: String, register: bool, device: Option<String>) -> Result<(), FfiError> {
        Ok(self.core.sign_in(server, username, password, register, device).await?)
    }

    /// Signs in with the recovery phrase and sets a new password. Every other device is signed out.
    fn recover_account(&self, server: String, username: String, phrase: String, password: String, device: Option<String>) -> Result<(), FfiError> {
        Ok(self.core.recover_account(server, username, phrase, password, device).await?)
    }

    /// Makes a new recovery phrase and returns it. Needs the password. The old phrase stops working.
    fn new_recovery_phrase(&self, password: String) -> Result<String, FfiError> {
        Ok(self.core.new_recovery_phrase(&password).await?)
    }

    /// Whether the server has a recovery phrase on file for this account.
    fn recovery_is_set(&self) -> Result<bool, FfiError> {
        Ok(self.core.recovery_is_set().await?)
    }

    fn sign_out(&self) -> Result<(), FfiError> {
        Ok(self.core.sign_out().await?)
    }

    /// Opens the dm with `username` (or the note to self for your own name). Idempotent.
    fn open_chat(&self, username: String) -> Result<i64, FfiError> {
        Ok(self.core.open_chat(&username).await?)
    }

    /// Makes a group you own with these members (you are added). Returns the chat id.
    fn create_group(&self, name: String, members: Vec<String>) -> Result<i64, FfiError> {
        Ok(self.core.create_group(&name, &members).await?)
    }

    /// Owner only.
    fn add_group_member(&self, chat_id: i64, username: String) -> Result<(), FfiError> {
        Ok(self.core.add_group_member(chat_id, &username).await?)
    }

    /// The owner removes `username`, or any member removes themselves to leave.
    fn remove_group_member(&self, chat_id: i64, username: String) -> Result<(), FfiError> {
        Ok(self.core.remove_group_member(chat_id, &username).await?)
    }

    /// Per-user flags on one chat. Pass none to leave a flag alone.
    fn set_chat_flags(&self, chat_id: i64, pinned: Option<bool>, muted: Option<bool>, archived: Option<bool>) -> Result<(), FfiError> {
        Ok(self.core.set_chat_flags(chat_id, pinned, muted, archived).await?)
    }

    /// Usernames starting with the text, for the new chat search. Empty when offline.
    fn search_users(&self, query: String) -> Vec<String> {
        self.core.search_users(&query).await
    }

    fn block(&self, username: String) -> Result<(), FfiError> {
        Ok(self.core.block(&username).await?)
    }

    fn unblock(&self, username: String) -> Result<(), FfiError> {
        Ok(self.core.unblock(&username).await?)
    }

    /// The people this account has blocked. The failure crosses the boundary instead of being flattened into an empty
    /// list: an empty list is a fact about the account, and a server that could not be reached is not that fact.
    fn blocked(&self) -> Result<Vec<String>, FfiError> {
        Ok(self.core.blocked().await?)
    }

    fn devices(&self) -> Result<Vec<FfiDevice>, FfiError> {
        Ok(self.core.devices().await?.into_iter().map(Into::into).collect())
    }

    fn revoke_device(&self, id: i64) -> Result<(), FfiError> {
        Ok(self.core.revoke_device(id).await?)
    }

    fn revoke_other_devices(&self) -> Result<i64, FfiError> {
        Ok(self.core.revoke_other_devices().await?)
    }

    fn change_password(&self, current: String, next: String) -> Result<(), FfiError> {
        Ok(self.core.change_password(&current, &next).await?)
    }

    /// Deletes the account for good. `name` must be the exact username.
    fn delete_account(&self, name: String) -> Result<(), FfiError> {
        Ok(self.core.delete_account(&name).await?)
    }

    /// The privacy settings: presence, read receipts, typing, as the account has them.
    ///
    /// No client draws these switches yet. A client that does must carry the failure and say it could not ask, rather
    /// than drawing this device's values as the account's.
    fn settings_get(&self) -> Result<FfiPrivacy, FfiError> {
        let (presence, read_receipts, typing) = self.core.settings_get().await?;
        Ok(FfiPrivacy { presence, read_receipts, typing })
    }

    fn settings_set(&self, presence: bool, read_receipts: bool, typing: bool) -> Result<(), FfiError> {
        Ok(self.core.settings_set(presence, read_receipts, typing).await?)
    }

    fn appearance_get(&self) -> Option<FfiAppearance> {
        self.core.appearance_get().await.map(|(theme, shape, accent)| FfiAppearance { theme, shape, accent })
    }

    fn appearance_set(&self, theme: String, shape: String, accent: String) -> Result<(), FfiError> {
        Ok(self.core.appearance_set(&theme, &shape, &accent).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct Chan(Mutex<mpsc::Sender<String>>);
    impl EventListener for Chan {
        fn on_event(&self, e: FfiEvent) {
            let _ = self.0.lock().unwrap().send(match e { FfiEvent::SignedOut { .. } => "signed_out", FfiEvent::Connected => "connected", _ => "other" }.to_string());
        }
    }

    #[test]
    fn errors_keep_their_kind() {
        assert!(matches!(FfiError::from(core::CoreError::Auth("x".into())), FfiError::Auth { .. }));
        assert!(matches!(FfiError::from(core::CoreError::NotSignedIn), FfiError::NotSignedIn));
        assert!(matches!(FfiError::from(core::CoreError::Network("x".into())), FfiError::Network { .. }));
        // A busy client has to say so in words a person can act on. The variant is not what anyone reads; the sentence
        // is, and it is the one new error path the client gained today.
        match FfiError::from(core::CoreError::Busy) {
            FfiError::Network { reason } => {
                assert!(reason.contains("busy"), "the message must name the condition: {reason}");
                assert!(reason.contains("try again"), "and say what to do about it: {reason}");
            }
            other => panic!("a busy client must map to the retryable network error, got {other:?}"),
        }
    }

    #[test]
    fn open_without_session_has_no_state_and_send_is_refused() {
        let c = KokogramCore::open(None, false).unwrap();
        assert!(c.session().is_none() && c.state().is_none() && !c.is_online());
        assert!(c.send(1, "hi".into(), None).is_err());
        assert!(c.cached(1, None, 10).is_empty() && c.outbox(None).is_empty());
    }

    #[test]
    fn restored_session_and_events_reach_the_listener_once() {
        let c = KokogramCore::open(None, false).unwrap();
        let (tx, rx) = mpsc::channel();
        c.start_events(Arc::new(Chan(Mutex::new(tx.clone()))));
        c.start_events(Arc::new(Chan(Mutex::new(tx)))); // second call is ignored
        c.restore_session("http://127.0.0.1:1".into(), "alice".into(), "t".into());
        assert_eq!(c.session().unwrap().username, "alice");
        // The server is unreachable, so nothing connects; the listener must stay quiet and the thread alive.
        assert!(rx.recv_timeout(std::time::Duration::from_millis(500)).is_err());
    }

    #[cfg(feature = "blocking")]
    #[test]
    fn blocking_calls_return_without_an_async_runtime() {
        let c = KokogramCore::open(None, false).unwrap();
        // Nothing listens on port 1, so the call must come back with an error instead of hanging or panicking.
        let r = c.sign_in("http://127.0.0.1:1".into(), "alice".into(), "pw".into(), false, None);
        assert!(matches!(r, Err(FfiError::Network { .. })), "{r:?}");
        assert!(matches!(c.open_chat("x".into()), Err(FfiError::NotSignedIn)));
        assert!(c.search_users("a".into()).is_empty());
    }
}
