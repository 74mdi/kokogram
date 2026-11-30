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
        }
    }
}

#[derive(uniffi::Enum)]
pub enum FfiRole {
    Owner,
    Admin,
    Member,
}

impl From<core::Role> for FfiRole {
    fn from(r: core::Role) -> Self {
        match r {
            core::Role::Owner => FfiRole::Owner,
            core::Role::Admin => FfiRole::Admin,
            core::Role::Member => FfiRole::Member,
        }
    }
}

#[derive(uniffi::Record)]
pub struct FfiMessage {
    pub id: i64,
    pub channel_id: i64,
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
        FfiMessage { id: m.id, channel_id: m.channel_id, author: m.author, client_id: m.client_id, content: m.content, reply_to: m.reply_to, created: m.created, edited: m.edited, deleted: m.deleted }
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
pub struct FfiChannel {
    pub id: i64,
    pub server_id: Option<i64>,
    pub name: String,
    pub unread: i64,
    pub last_id: i64,
    pub category: Option<i64>,
}

impl From<core::ChannelInfo> for FfiChannel {
    fn from(c: core::ChannelInfo) -> Self {
        FfiChannel { id: c.id, server_id: c.server_id, name: c.name, unread: c.unread, last_id: c.last_id, category: c.category }
    }
}

#[derive(uniffi::Record)]
pub struct FfiMember {
    pub username: String,
    pub role: FfiRole,
}

/// The account's synced look: theme name, shape name and an accent as `#rrggbb` or empty.
#[derive(uniffi::Record)]
pub struct FfiAppearance {
    pub theme: String,
    pub shape: String,
    pub accent: String,
}

/// A server's rail icon: one letter, a font name (sans, serif, mono, cursive) and `#rrggbb` colors.
#[derive(uniffi::Record, Clone)]
pub struct FfiIcon {
    pub letter: String,
    pub font: String,
    pub fg: String,
    pub bg: String,
}

/// What the server knows about one member.
#[derive(uniffi::Record)]
pub struct FfiMemberInfo {
    pub username: String,
    pub role: FfiRole,
    pub joined: i64,
    pub account_created: i64,
    pub messages: i64,
    pub online: bool,
}

#[derive(uniffi::Record)]
pub struct FfiCategory {
    pub id: i64,
    pub name: String,
}

#[derive(uniffi::Record)]
pub struct FfiServer {
    pub id: i64,
    pub name: String,
    pub role: FfiRole,
    pub channels: Vec<FfiChannel>,
    pub members: Vec<FfiMember>,
    pub categories: Vec<FfiCategory>,
    pub icon: Option<FfiIcon>,
}

#[derive(uniffi::Record)]
pub struct FfiState {
    pub username: String,
    pub servers: Vec<FfiServer>,
    pub dms: Vec<FfiChannel>,
}

impl From<core::State> for FfiState {
    fn from(s: core::State) -> Self {
        FfiState {
            username: s.username,
            servers: s
                .servers
                .into_iter()
                .map(|v| FfiServer {
                    id: v.id,
                    name: v.name,
                    role: v.role.into(),
                    channels: v.channels.into_iter().map(Into::into).collect(),
                    members: v.members.into_iter().map(|(username, role)| FfiMember { username, role: role.into() }).collect(),
                    categories: v.categories.into_iter().map(|c| FfiCategory { id: c.id, name: c.name }).collect(),
                    icon: v.icon.map(|i| FfiIcon { letter: i.letter, font: i.font, fg: i.fg, bg: i.bg }),
                })
                .collect(),
            dms: s.dms.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(uniffi::Record)]
pub struct FfiOutboxItem {
    pub client_id: String,
    pub channel_id: i64,
    pub content: String,
    pub reply_to: Option<i64>,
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
    MessagesChanged { channel_id: i64 },
    OutboxChanged { channel_id: i64 },
    ChannelRead { channel_id: i64 },
    Typing { channel_id: i64, username: String },
    PresenceChanged,
    SendFailed { client_id: String, channel_id: i64, message: String },
    Notify { channel_id: i64, message_id: i64, author: String, content: String, mention: bool, direct: bool },
}

impl From<core::Event> for FfiEvent {
    fn from(e: core::Event) -> Self {
        use core::Event as E;
        match e {
            E::Connected => FfiEvent::Connected,
            E::Disconnected => FfiEvent::Disconnected,
            E::SignedOut { reason } => FfiEvent::SignedOut { reason },
            E::StateChanged => FfiEvent::StateChanged,
            E::MessagesChanged { channel_id } => FfiEvent::MessagesChanged { channel_id },
            E::OutboxChanged { channel_id } => FfiEvent::OutboxChanged { channel_id },
            E::ChannelRead { channel_id } => FfiEvent::ChannelRead { channel_id },
            E::Typing { channel_id, username } => FfiEvent::Typing { channel_id, username },
            E::PresenceChanged => FfiEvent::PresenceChanged,
            E::SendFailed { client_id, channel_id, message } => FfiEvent::SendFailed { client_id, channel_id, message },
            E::Notify { channel_id, message_id, author, content, mention, direct } => FfiEvent::Notify { channel_id, message_id, author, content, mention, direct },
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
                        listener.on_event(FfiEvent::MessagesChanged { channel_id: 0 });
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

    pub fn user_online(&self, username: String) -> bool {
        self.core.user_online(&username)
    }

    pub fn session(&self) -> Option<FfiSession> {
        self.core.session_info().map(|s| FfiSession { server: s.server, username: s.username })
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

    pub fn set_foreground(&self, channel_id: Option<i64>) {
        self.core.set_foreground(channel_id)
    }

    pub fn mark_read(&self, channel_id: i64) {
        self.core.mark_read(channel_id)
    }

    pub fn cached(&self, channel_id: i64, before: Option<i64>, limit: u32) -> Vec<FfiMessage> {
        self.core.cached(channel_id, before, limit as usize).into_iter().map(Into::into).collect()
    }

    pub fn outbox(&self, channel_id: Option<i64>) -> Vec<FfiOutboxItem> {
        self.core.outbox(channel_id).into_iter().map(|o| FfiOutboxItem { client_id: o.client_id, channel_id: o.channel_id, content: o.content, reply_to: o.reply_to }).collect()
    }

    /// Queues the message and returns its client id. Delivery is retried until the server accepts or refuses it.
    pub fn send(&self, channel_id: i64, content: String, reply_to: Option<i64>) -> Result<String, FfiError> {
        Ok(self.core.send(channel_id, &content, reply_to)?)
    }

    pub fn edit(&self, id: i64, content: String) -> Result<(), FfiError> {
        Ok(self.core.edit(id, &content)?)
    }

    pub fn delete(&self, id: i64) -> Result<(), FfiError> {
        Ok(self.core.delete(id)?)
    }

    pub fn typing(&self, channel_id: i64) {
        self.core.typing(channel_id)
    }

    pub fn search(&self, query: String, channel_id: Option<i64>, server_id: Option<i64>, limit: u32) -> Vec<FfiMessage> {
        self.core.search(&query, channel_id, server_id, limit as usize).into_iter().map(Into::into).collect()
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
    fn sign_in(&self, server: String, username: String, password: String, register: bool) -> Result<(), FfiError> {
        Ok(self.core.sign_in(server, username, password, register).await?)
    }

    fn sign_out(&self) -> Result<(), FfiError> {
        Ok(self.core.sign_out().await?)
    }

    fn page(&self, channel_id: i64, before: Option<i64>, limit: u32) -> Result<Vec<FfiMessage>, FfiError> {
        Ok(self.core.page(channel_id, before, limit as usize).await?.into_iter().map(Into::into).collect())
    }

    /// Renames the server and sets its icon. Admins only; the server rejects anyone else.
    fn update_server(&self, server_id: i64, name: Option<String>, icon: Option<FfiIcon>) -> Result<(), FfiError> {
        let icon = icon.map(|i| Some(core::ServerIcon { letter: i.letter, font: i.font, fg: i.fg, bg: i.bg }));
        Ok(self.core.update_server(server_id, name, icon).await?)
    }

    fn clear_server_icon(&self, server_id: i64) -> Result<(), FfiError> {
        Ok(self.core.update_server(server_id, None, Some(None)).await?)
    }

    fn rename_channel(&self, channel_id: i64, name: String) -> Result<(), FfiError> {
        Ok(self.core.rename_channel(channel_id, &name).await?)
    }

    fn delete_server(&self, server_id: i64, name: String) -> Result<(), FfiError> {
        Ok(self.core.delete_server(server_id, &name).await?)
    }

    fn delete_channel(&self, channel_id: i64) -> Result<(), FfiError> {
        Ok(self.core.delete_channel(channel_id).await?)
    }

    fn rename_category(&self, id: i64, name: String) -> Result<(), FfiError> {
        Ok(self.core.rename_category(id, &name).await?)
    }

    fn delete_category(&self, id: i64) -> Result<(), FfiError> {
        Ok(self.core.delete_category(id).await?)
    }

    fn member_info(&self, server_id: i64, username: String) -> Result<FfiMemberInfo, FfiError> {
        let i = self.core.member_info(server_id, &username).await?;
        let role = match i.role.as_str() { "owner" => FfiRole::Owner, "admin" => FfiRole::Admin, _ => FfiRole::Member };
        Ok(FfiMemberInfo { username: i.username, role, joined: i.joined, account_created: i.account_created, messages: i.messages, online: i.online })
    }

    /// Usernames starting with the text, for the new message search. Empty when offline.
    fn search_users(&self, query: String) -> Vec<String> {
        self.core.search_users(&query).await
    }

    fn create_server(&self, name: String) -> Result<i64, FfiError> {
        Ok(self.core.create_server(&name).await?)
    }

    fn create_channel(&self, server_id: i64, name: String) -> Result<i64, FfiError> {
        Ok(self.core.create_channel(server_id, &name).await?)
    }

    fn create_category(&self, server_id: i64, name: String) -> Result<(), FfiError> {
        Ok(self.core.create_category(server_id, &name).await?)
    }

    fn set_channel_category(&self, channel_id: i64, category: Option<i64>) -> Result<(), FfiError> {
        Ok(self.core.set_channel_category(channel_id, category).await?)
    }

    fn create_webhook(&self, channel_id: i64, name: String) -> Result<String, FfiError> {
        Ok(self.core.create_webhook(channel_id, &name).await?)
    }

    fn create_invite(&self, server_id: i64) -> Result<String, FfiError> {
        Ok(self.core.create_invite(server_id).await?)
    }

    fn join_server(&self, code: String) -> Result<i64, FfiError> {
        Ok(self.core.join_server(&code).await?)
    }

    fn leave_server(&self, server_id: i64) -> Result<(), FfiError> {
        Ok(self.core.leave_server(server_id).await?)
    }

    fn open_dm(&self, username: String) -> Result<i64, FfiError> {
        Ok(self.core.open_dm(&username).await?)
    }

    fn set_admin(&self, server_id: i64, username: String, admin: bool) -> Result<(), FfiError> {
        Ok(self.core.set_admin(server_id, &username, admin).await?)
    }

    fn kick(&self, server_id: i64, username: String) -> Result<(), FfiError> {
        Ok(self.core.kick(server_id, &username).await?)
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
            let _ = self.0.lock().unwrap().send(format!("{}", match e { FfiEvent::SignedOut { .. } => "signed_out", FfiEvent::Connected => "connected", _ => "other" }));
        }
    }

    #[test]
    fn errors_keep_their_kind() {
        assert!(matches!(FfiError::from(core::CoreError::Auth("x".into())), FfiError::Auth { .. }));
        assert!(matches!(FfiError::from(core::CoreError::NotSignedIn), FfiError::NotSignedIn));
        assert!(matches!(FfiError::from(core::CoreError::Network("x".into())), FfiError::Network { .. }));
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
        let r = c.sign_in("http://127.0.0.1:1".into(), "alice".into(), "pw".into(), false);
        assert!(matches!(r, Err(FfiError::Network { .. })), "{r:?}");
        assert!(matches!(c.create_server("x".into()), Err(FfiError::NotSignedIn)));
        assert!(c.search_users("a".into()).is_empty());
    }
}
