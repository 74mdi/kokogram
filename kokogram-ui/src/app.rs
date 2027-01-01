use crate::anim::Tween;
use crate::appearance::{self, hex, parse_hex, r_lg, r_md, r_row, r_sm, Appearance, Shape, PRESETS};
use crate::design::{self, Palette, Theme as DTheme, *};
use crate::icons::*;
use crate::identity::{mix, user_color};
use crate::tokens::{layout_for, Layout};
use kokogram_client_core::{ChatKind, Core, CoreError, DeviceInfo, Event, Message, State};
use kokogram_client_core::update;
use iced::font::Weight;
use iced::widget::{button, checkbox, column, container, mouse_area, row, scrollable, space, stack, text, text_input, tooltip, Column, Row};
use iced::{Background, Border, Color, Element, Fill, Font, Length, Point, Size, Subscription, Task, Theme};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const FONT_REGULAR: &[u8] = include_bytes!("../assets/PaperMono-Regular.subset.ttf");
const FONT_MEDIUM: &[u8] = include_bytes!("../assets/PaperMono-Medium.subset.ttf");
const FAMILY: Font = Font::with_name("Paper Mono");
const MEDIUM: Font = Font { weight: Weight::Medium, ..Font::with_name("Paper Mono") };
/// Rows rendered at once. Scrolling to the top grows the window and pages older history in.
/** How long a delete waits so it can be taken back. */
const DELETE_HOLD_SECS: u64 = 5;
const WINDOW_STEP: usize = 60;
/// Error toasts close themselves after this long.
const NOTICE_TTL: Duration = Duration::from_secs(8);
const TYPING_TTL: Duration = Duration::from_secs(5);
/// The "copied" notice, top left, closes itself after this long.
const COPIED_TTL: Duration = Duration::from_secs(4);

/// A yes/no setting kept as a one-character file in the config dir.
fn flag(dir: &std::path::Path, name: &str, default: bool) -> bool {
    std::fs::read_to_string(dir.join(name)).map(|t| t.trim() == "1").unwrap_or(default)
}

fn save_flag(name: &str, on: bool) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(name), if on { "1" } else { "0" });
}

fn data_dir() -> PathBuf {
    if let Ok(d) = kokogram_core::env_var("KOKOGRAM_DATA_DIR") {
        return PathBuf::from(d);
    }
    let base = kokogram_platform::paths::config_dir();
    base.join("kokogram")
}

/// What the tray asks for. Windows, macOS and Linux (through StatusNotifierItem) send these.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(any(windows, target_os = "macos", target_os = "linux")), allow(dead_code))]
pub(crate) enum Action {
    Open,
    Quit,
    /// Linux only: the tray host accepted the icon, so closing the window may hide it.
    #[cfg(target_os = "linux")]
    Ready,
}

#[cfg(any(windows, target_os = "macos"))]
fn tray_create() -> bool {
    crate::tray::create()
}

/// Linux starts its tray from a subscription (the D-Bus side is async) and reports back with Action::Ready.
#[cfg(not(any(windows, target_os = "macos")))]
fn tray_create() -> bool {
    false
}

pub fn run() -> iced::Result {
    // A download staged by the updater is installed before anything opens.
    if kokogram_client_core::update::apply_pending(&data_dir()) {
        return Ok(());
    }
    iced::application(App::boot, App::update, App::view)
        .title("Kokogram")
        .subscription(App::subscription)
        .theme(App::theme)
        .font(FONT_REGULAR)
        .font(FONT_MEDIUM)
        .default_font(FAMILY)
        .window(iced::window::Settings {
            icon: iced::window::icon::from_rgba(include_bytes!("../assets/tray-64.rgba").to_vec(), 64, 64).ok(),
            min_size: Some(Size::new(720.0, 520.0)),
            ..Default::default()
        })
        // Never wider or taller than the screen it opens on: without a window manager to fit it, a 1100-wide window on a
        // narrower display puts its right-hand controls off the edge. The minimum keeps the layout whole when someone
        // drags it small.
        .window_size({
            let (w, h) = kokogram_platform::display::usable_size().unwrap_or((1100.0, 720.0));
            Size::new(w.min(1100.0), h.min(720.0))
        })
        .exit_on_close_request(false)
        .run()
}

/// Where the update check stands, shown in settings.
#[derive(Debug, Clone, PartialEq)]
enum Upd {
    Idle,
    Checking,
    Current,
    Available(update::Found),
    Downloading,
    Staged(String),
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Pane {
    Chats,
    Messages,
}

#[derive(Debug, Clone, PartialEq)]
enum Dialog {
    NewChat,
    /// Name in `dialog_text`, members in `group_members`.
    NewGroup,
    /// Members of the open group; `dialog_text` is the name to add.
    Members,
    Search,
    /// Safety numbers for the open direct chat's devices.
    Safety,
    Settings,
    /// Asks before signing out: one click used to end the session and take every message with it.
    SignOut,
    /// Type your username to confirm.
    DeleteAccount,
    ChangePassword,
    /// Password in `dialog_text`: makes a new recovery phrase.
    NewPhrase,
    /// A local image opened from the chat.
    Image(i64),
    /// Send a picture: the system chooser, or a path typed into `dialog_text`.
    Attach,
}

struct CoreKey(Core);

/// The key is the core's identity, not the address of the value built beside it. Hashing the
/// temporary rebuilt the event stream on nearly every view, and each rebuild announced a
/// Connected of its own: 1012 of them in a 35 second drive on a socket that never dropped.
impl Hash for CoreKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.id().hash(state);
    }
}

/// The composer bar and the space around it: a toast sits above the field a person is typing
/// in, rather than on top of it.
const COMPOSER_CLEAR: f32 = 56.0;

/// Row height in the small popup menus.
const CMENU_ROW: f32 = 28.0;

const MSG_LIST: &str = "msgs";

fn msg_id(id: i64) -> iced::widget::Id {
    iced::widget::Id::from(format!("m{id}"))
}

/// Finds where a message sits in the message list and returns the list offset (distance from the bottom) that puts it near the top.
struct Locate {
    target: iced::widget::Id,
    list: iced::widget::Id,
    rel: Option<f32>,
    view: Option<(f32, f32)>,
}

impl iced::advanced::widget::Operation<Option<f32>> for Locate {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<Option<f32>>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&iced::widget::Id>, bounds: iced::Rectangle) {
        if id == Some(&self.target) {
            self.rel = Some(bounds.y);
        }
    }

    fn scrollable(&mut self, id: Option<&iced::widget::Id>, bounds: iced::Rectangle, content: iced::Rectangle, _: iced::Vector, _: &mut dyn iced::advanced::widget::operation::Scrollable) {
        if id == Some(&self.list) {
            self.view = Some((content.y, content.height - bounds.height));
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<Option<f32>> {
        let to = self.rel.zip(self.view).map(|(y, (top, room))| (room - (y - top - SPACE_2)).clamp(0.0, room.max(0.0)));
        iced::advanced::widget::operation::Outcome::Some(to)
    }
}

struct App {
    core: Core,
    tray_on: bool,
    signed_in: bool,
    /// Whether this window has focus. The core is told which chat is being looked at, and a window in the background
    /// is not looking at anything.
    focused: bool,
    // sign-in form
    server_in: String,
    user_in: String,
    pass_in: String,
    registering: bool,
    /// The sign-in form takes a recovery phrase and a new password.
    recovering: bool,
    phrase_in: String,
    /// The recovery phrase this device holds, read when it can change.
    phrase: Option<String>,
    /// Right after sign-up the phrase page comes before the app.
    phrase_pending: bool,
    phrase_saved: bool,
    phrase_shown: bool,
    copied: Option<(String, Instant)>,
    busy: bool,
    // view of the core
    state: Option<State>,
    online: bool,
    current: Option<i64>,
    msgs: Vec<Message>,
    /// The newest message of mine in the open chat that the other person has read.
    peer_read: Option<i64>,
    /// The messages in the open chat whose delete has not gone out yet. Their row says "still going out" beside
    /// "message deleted": the other devices still show the message until the queue drains.
    pending_deletes: Vec<String>,
    window: usize,
    typing: Vec<(i64, String, Instant)>,
    selected_msg: Option<i64>,
    /// A delete waiting out its undo window. Nothing has left the device while this is set.
    held_delete: Option<i64>,
    // composer
    input: String,
    reply: Option<i64>,
    editing: Option<i64>,
    // chrome
    pane: Pane,
    chan_open: bool,
    chan_w: f32,
    drag: bool,
    width: f32,
    height: f32,
    /// Where the context menu opens: the pointer position when the message was right-clicked.
    menu_at: Point,
    ap: Appearance,
    pal: &'static Palette,
    pal_cache: Vec<(Appearance, &'static Palette)>,
    accent_in: String,
    reduce_motion: bool,
    notify: bool,
    hide_text: bool,
    autostart: bool,
    updates: bool,
    upd: Upd,
    msg_menu: Option<i64>,
    hl: Tween,
    /// Smoothly opens and closes the desktop chat panel without waking the UI at rest.
    panel: Tween,
    /// Smooth scroll to a quoted message: eased distance from the bottom, and the last offset the list reported.
    jump: Tween,
    jumping: bool,
    scroll_off: f32,
    dialog: Option<Dialog>,
    dialog_text: String,
    /// Group members whose name matches the @token being typed in the composer.
    mention_hits: Vec<String>,
    /// Said inside the picture card when the chooser returns nothing.
    attach_note: Option<String>,
    /// The display name field in settings.
    name_in: String,
    /// What the last save said, shown under the field.
    name_note: Option<String>,
    pw_next: String,
    group_members: String,
    dm_hits: Vec<String>,
    /// Decoded pictures by message id and profile pictures by name, so a redraw does not read the database. Cleared when the data changes.
    pics: RefCell<HashMap<i64, Option<iced::widget::image::Handle>>>,
    avatars: RefCell<HashMap<String, Option<iced::widget::image::Handle>>>,
    results: Vec<Message>,
    notice: Option<String>,
    notice_since: Option<Instant>,
    /// A notice that says something did not happen stays until it is dismissed. The ones that close themselves are the
    /// confirmations - "copied" - where closing loses nothing. A failure that closes itself leaves a person with an
    /// action that did not take effect and no word about why.
    notice_sticky: bool,
    /// The refused message the notice is about, so a retry that works takes the sentence with it: the notice says the
    /// message was not sent, and it must not still say so after the message has gone.
    send_failure_notice: Option<String>,
    /// Why the chat asked for in the new-chat card was not made. It lives in the card, under the name, because the card
    /// is what stays on screen: a toast is gone in a few seconds, and it left the composer armed in whatever chat was
    /// open before, so the next message a person wrote went there instead of to the person they meant.
    dialog_error: Option<String>,
    /// A block or unblock the server refused: the person it was about, whether it was a block, and the sentence. A block
    /// is a safety decision, and it used to be thrown away - `let _ = core.block(...)` - so someone could believe a person
    /// was blocked while every message from them still arrived.
    block_error: Option<(String, bool, String)>,
    /// A pin, mute or archive the server refused: the chat, which of the three, and the sentence. It used to be thrown
    /// away with `let _ =`, so a mute that failed looked exactly like a mute that worked.
    flag_error: Option<(i64, u8, String)>,
    /// What the members card was last asked to do, so a refusal says what did not happen and to whom. A removal is
    /// refused in the server's own words ("not found", "only the group owner can do that"), which do not say that a
    /// removal was what failed.
    group_verb: Option<String>,
    /// Account data loaded while settings are open.
    devices: Vec<DeviceInfo>,
    /// The new-device line, while it is being shown. Cleared when dismissed, and never set twice for the same account.
    device_notice: Option<&'static str>,
    /// Said once per account when the core cannot confirm the queue is sealed. A sealed queue says nothing.
    queue_notice: Option<&'static str>,
    blocked: Vec<String>,
    /// Whether the list above came from the server. Without it an empty list and a server that was never reached drew the
    /// same sentence, and "nobody blocked" is a claim about the account that nothing had checked.
    blocked_known: bool,
    blocked_ask_error: Option<String>,
    privacy: (bool, bool, bool),
    /// Why the three privacy switches went back to where they were, while the switches are showing it.
    privacy_error: Option<String>,
    /// Why the last thing typed in the composer did not leave it. It stays while the words do.
    send_error: Option<String>,
    /// Whether the privacy switches came from the account, and why they did not.
    privacy_known: bool,
    privacy_ask_error: Option<String>,
    /// Why an appearance change has not reached the account, so the other devices have not got it.
    appearance_error: Option<String>,
    /// Why a profile picture did not reach the account.
    avatar_error: Option<String>,
    /// Why a revoke did not happen, where the device it was about is listed.
    device_action_error: Option<String>,
    /// Whether the device list came from the server, and why it did not.
    devices_known: bool,
    devices_ask_error: Option<String>,
    show_archived: bool,
}

#[derive(Debug, Clone)]
enum Msg {
    TrayInit,
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Tray(Action),
    CloseRequested(iced::window::Id),
    ServerIn(String),
    UserIn(String),
    PassIn(String),
    ToggleRegister,
    ToggleRecover,
    PhraseIn(String),
    /// Copies text and shows the notice with this label.
    Copy(String, &'static str),
    DismissCopied,
    PhraseSaved(bool),
    PhraseContinue,
    PhraseShow,
    PhraseMade(Result<String, CoreError>),
    Submit,
    Authed(Result<(), CoreError>),
    SignOut,
    Open(i64),
    OpenImage(i64),
    CycleChat(i32),
    Pane(Pane),
    SetTheme(DTheme),
    SetShape(Shape),
    SetReduceMotion(bool),
    SetNotify(bool),
    SetHideText(bool),
    SetAutostart(bool),
    SetUpdates(bool),
    UpdateCheck,
    UpdateFound(Result<Option<update::Found>, String>),
    UpdateGet,
    UpdateStaged(Result<String, String>),
    SetAccent(Option<[u8; 3]>),
    AccentIn(String),
    Synced(Option<(String, String, String)>),
    Resized(Size),
    /// A click that lands on a dialog's own card; it must not reach the scrim behind it.
    Keep,
    Core(Event),
    Input(String),
    Send,
    /// Open the card that sends a picture: the system chooser, or a path.
    Attach,
    /// Ask the system chooser for a picture.
    AttachPick,
    /// The chooser came back with nothing, so the card says what to do instead.
    AttachNothing,
    /// A picture file chosen or dropped on the window, to send to the open chat.
    Picture(PathBuf),
    SaveImage(i64),
    /// Put the picture of this message on the system clipboard.
    CopyImage(i64),
    /// The clipboard copy of a picture finished.
    Copied(Result<(), CoreError>),
    /// Open a file dialog to pick my profile picture.
    PickAvatar,
    /// Set my profile picture from the path in `dialog_text`, for a desktop where no file chooser answers.
    SetAvatarPath,
    /// Put this member's name into the composer in place of the @token being typed.
    MentionPick(String),
    /// Tab completes the name the picker is showing.
    MentionTab,
    /// Text in the display name field.
    NameIn(String),
    /// Save the display name in the field.
    SaveName,
    /// Set my profile picture from this file, or take it back with none.
    SetAvatar(Option<PathBuf>),
    /// A profile picture that was set or removed, and whether the account took it.
    AvatarSet(Result<(), CoreError>),
    Select(i64),
    JumpTo(i64),
    JumpAt(Option<f32>),
    Reply(i64),
    Edit(i64),
    Delete(i64),
    /// Puts a message the server refused back in the queue. The row that offers it is the only control a refused message
    /// has, so this is the click that retries it.
    RetrySend(String),
    /// Takes a message out of the queue for good: the one thing a person can do with a message that can neither go nor
    /// be retried.
    DiscardSend(String),
    CommitDelete(i64),
    /// Pin, mute or archive the open chat: 0, 1, 2.
    Flag(u8),
    /// A pin, mute or archive that was asked for: the chat, which one, whether it was turning on, and the answer.
    FlagResult(i64, u8, bool, Result<(), CoreError>),
    /// The answer to sending a picture: the chat, the path that was chosen, and what the core said.
    PictureDone(i64, std::path::PathBuf, String, Option<i64>, Result<(), CoreError>),
    UndoDelete,
    CancelCompose,
    Scrolled(f32),
    OpenDialog(Dialog),
    DialogIn(String),
    PwNext(String),
    DialogOk,
    DialogCancel,
    /// A click beside a dialog. Different from the card's own close control: a refusal holds the card against this, so a
    /// stray click cannot take the only explanation of why the chat was not made.
    DialogOutside,
    Chat(Result<i64, CoreError>),
    GroupCreated(Result<i64, CoreError>),
    GroupMembers(String),
    GroupRemove(String),
    GroupDone(Result<(), CoreError>),
    Tick,
    /// A clicked link in a message: an http(s) address opens in the browser.
    Link(String),
    ToggleChats,
    GripDown,
    GripMove(iced::Point),
    GripUp,
    GripCollapse,
    CopyText(String),
    Escape,
    DmHits(String, Vec<String>),
    PickChat(String),
    BubbleMenu(Option<i64>),
    DismissNotice,
    SignOutNow,
    ClearSelect,
    Unblock(String),
    /// Block this person, so their messages stop arriving here.
    Block(String),
    Devices(Result<Vec<DeviceInfo>, CoreError>),
    /// The device list, asked for when a session comes up: it is what the new-device line is made of.
    OtherDevices(Result<Vec<DeviceInfo>, CoreError>),
    DismissDeviceNotice,
    DismissQueueNotice,
    /// The window took or lost focus: a window in the background is not looking at any chat.
    Focus(bool),
    Blocked(Result<Vec<String>, CoreError>),
    /// Ask again who is blocked, after a failed ask.
    BlockedRetry,
    /// A block or unblock that was asked for, with the list the server has afterwards either way.
    BlockResult(String, bool, Result<(), CoreError>, Result<Vec<String>, CoreError>),
    PrivacyGot(Result<(bool, bool, bool), CoreError>),
    SetPrivacy(u8, bool),
    /// The appearance change this device just made, and whether the account took it.
    AppearanceSet(Result<(), CoreError>),
    /// Ask again which devices are on the account, after a failed ask.
    DevicesRetry,
    /// Ask again which privacy settings the account has, after a failed ask.
    PrivacyRetry,
    /// A privacy save that came back, with the three switches as they were before it was asked for.
    PrivacySet((bool, bool, bool), Result<(), CoreError>),
    RevokeDevice(i64),
    /// Signing out came back.
    SignedOut(Result<(), CoreError>),
    /// Saving a picture to disk came back.
    ImageSaved(Result<(), CoreError>),
    /// Deleting the account came back.
    AccountDeleted(Result<(), CoreError>),
    /// Changing the password came back.
    PasswordChanged(Result<(), CoreError>),
    /// A revoke came back, with the list as the server has it after the answer (only when the revoke went through).
    DeviceRevoked(Result<(), CoreError>, Option<Result<Vec<DeviceInfo>, CoreError>>),
    RevokeOthers,
    /// The revoke-all came back.
    OthersRevoked(Result<(), CoreError>),
    ShowArchived(bool),
}

const PANEL_MIN: f32 = 140.0;
const PANEL_MAX: f32 = 360.0;
const MSG_MIN: f32 = 320.0;
const GRIP_W: f32 = 6.0;
const TIME_W: f32 = 38.0;
/// Side of a profile picture beside a name.
const AVATAR_PX: f32 = 18.0;

/// Panel size and open state, kept in the data dir: `chats_w chats_open`.
fn load_panels(dir: &std::path::Path) -> (f32, bool) {
    let t = std::fs::read_to_string(dir.join("panels")).unwrap_or_default();
    let mut it = t.split_whitespace();
    let w = it.next().and_then(|x| x.parse().ok()).unwrap_or(SIZE_LIST).clamp(PANEL_MIN, PANEL_MAX);
    let open = it.next().map(|x| x == "1").unwrap_or(true);
    (w, open)
}

fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn ymd(ms: i64) -> String {
    let (y, m, d) = civil(ms.div_euclid(86_400_000));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Clock time of a message timestamp (kept in seconds) in the given time zone.
fn hhmm_in<Tz: chrono::TimeZone>(secs: i64, zone: &Tz) -> String {
    use chrono::Timelike;
    zone.timestamp_opt(secs, 0).single().map(|t| format!("{:02}:{:02}", t.hour(), t.minute())).unwrap_or_default()
}

/// A short window of `text` around the first case-insensitive match of `query`, so a long message still shows the
/// word it was found by.
fn around_match(text: &str, query: &str, width: usize) -> String {
    let q = query.trim().to_lowercase();
    let Some(at) = (if q.is_empty() { None } else { text.to_lowercase().find(&q) }) else {
        return text.chars().take(width).collect();
    };
    let chars: Vec<char> = text.chars().collect();
    let byte_to_char = |b: usize| text[..b].chars().count();
    let hit = byte_to_char(at);
    let half = width / 2;
    let start = hit.saturating_sub(half);
    let end = (start + width).min(chars.len());
    let mut out: String = chars[start..end].iter().collect();
    if start > 0 {
        out.insert_str(0, "...");
    }
    if end < chars.len() {
        out.push_str("...");
    }
    out
}

/// Splits `text` into runs, marking every case-insensitive occurrence of `query`, so a result can show the word.
fn match_parts(text: &str, query: &str) -> Vec<(String, bool)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return vec![(text.to_string(), false)];
    }
    let hay = text.to_lowercase();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = hay[at..].find(&q) {
        let start = at + i;
        if start > at {
            out.push((text[at..start].to_string(), false));
        }
        out.push((text[start..start + q.len()].to_string(), true));
        at = start + q.len();
    }
    if at < text.len() {
        out.push((text[at..].to_string(), false));
    }
    if out.is_empty() {
        out.push((text.to_string(), false));
    }
    out
}

fn hhmm(secs: i64) -> String {
    hhmm_in(secs, &chrono::Local)
}

/// The file the person picks in the system dialog, or none when they cancel.
async fn pick_picture() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("pictures", &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "ico", "pnm", "ppm", "pgm", "pbm", "qoi", "tga"])
        .pick_file()
        .await
        .map(|f| f.path().to_path_buf())
}

/// The largest file read for a picture. The core draws it again at a sendable size.
const PICK_MAX: u64 = 32 * 1024 * 1024;

fn read_picture(path: &std::path::Path) -> Result<Vec<u8>, CoreError> {
    let big = std::fs::metadata(path).map_err(|e| CoreError::Invalid(format!("That file cannot be opened: {e}")))?.len() > PICK_MAX;
    if big {
        return Err(CoreError::Invalid("That picture is too large.".into()));
    }
    std::fs::read(path).map_err(|e| CoreError::Invalid(format!("That file cannot be opened: {e}")))
}

async fn send_picture(core: Core, chat: i64, caption: String, path: PathBuf, reply: Option<i64>) -> Result<(), CoreError> {
    tokio::task::spawn_blocking(move || core.send_picture(chat, &caption, &read_picture(&path)?, reply).map(|_| ())).await.map_err(|e| CoreError::Internal(e.to_string()))?
}

async fn set_avatar(core: Core, path: Option<PathBuf>) -> Result<(), CoreError> {
    tokio::task::spawn_blocking(move || {
        let file = path.map(|p| read_picture(&p)).transpose()?;
        core.set_avatar(file.as_deref())
    })
    .await
    .map_err(|e| CoreError::Internal(e.to_string()))?
}

async fn save_picture(core: Core, id: i64) -> Result<(), CoreError> {
    let picture = core.picture(id).ok_or_else(|| CoreError::Invalid("That picture is no longer available.".into()))?;
    let ext = picture.mime.rsplit('/').next().unwrap_or("img");
    let Some(file) = rfd::AsyncFileDialog::new().set_file_name(format!("kokogram-{id}.{ext}")).save_file().await else { return Ok(()); };
    tokio::task::spawn_blocking(move || std::fs::write(file.path(), picture.bytes).map_err(|e| CoreError::Invalid(format!("Could not save that picture: {e}"))))
        .await
        .map_err(|e| CoreError::Internal(e.to_string()))?
}

async fn copy_picture(core: Core, id: i64) -> Result<(), CoreError> {
    let picture = core.picture(id).ok_or_else(|| CoreError::Invalid("That picture is no longer available.".into()))?;
    tokio::task::spawn_blocking(move || {
        let img = image::load_from_memory(&picture.bytes).map_err(|e| CoreError::Invalid(format!("Could not read that picture: {e}")))?.to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let mut clip = arboard::Clipboard::new().map_err(|e| CoreError::Internal(e.to_string()))?;
        clip.set_image(arboard::ImageData { width: w, height: h, bytes: img.into_raw().into() }).map_err(|e| CoreError::Internal(e.to_string()))
    })
    .await
    .map_err(|e| CoreError::Internal(e.to_string()))?
}

fn err(e: CoreError) -> String {
    e.to_string()
}

/// What the app says when the server refuses to block or unblock someone. The person made a safety decision and it did
/// not happen; the sentence says that in those words, with the server's reason after it.
/// What the composer says when the core refused the words. The person's words are still in the field, so this sits
/// with them until a send goes through.
/// Whether the notice closes itself. Only the confirmations do; a failure waits to be dismissed.
fn notice_expires(sticky: bool, age: Option<std::time::Duration>) -> bool {
    !sticky && age.is_some_and(|a| a > NOTICE_TTL)
}

/// What the app says when an action did not happen, in the person's terms. The transport detail goes to the log.
fn action_refusal(what: &str, e: &CoreError) -> String {
    format!("{what}: {}", plain_reason(e))
}

/// What a row in the outbox says. "sending" is a claim that it is on its way; a message the server refused is not on its
/// way anywhere, so it says so. The words "not sent" are the claim Android and iOS make too; the desktop stops there
/// because its control is the "try again" button beside them, and a line that also said "tap to try again" would point at
/// itself while the thing to press sat next to it.
fn outbox_state(failed: bool, waiting: bool, online: bool) -> &'static str {
    if failed {
        "not sent"
    } else if waiting {
        // Waiting is not sending: nothing is on its way anywhere yet. It is not failing either, so it is neither the
        // danger colour nor the claim that the message is moving.
        "waiting"
    } else if !online {
        // No link: nothing is on its way, and "sending" would be a claim this machine cannot back. The same sentence the
        // web, Android and iOS rows carry, and not the "waiting" above, which is a message blocked by a reason that
        // outlasts the link.
        "waiting for the connection"
    } else {
        "sending"
    }
}

/// Whether the composer's words were taken. The field is cleared only for `true`, so a send or an edit the core refused
/// leaves the words where the person can try again, with the reason beside them. Its own function so a test can pin the
/// rule without a core or a window. This is the refusal that comes back from the core before there is a row: once the
/// words are in the outbox, the row is the copy and a server's refusal marks it instead.
fn draft_taken<T>(res: &Result<T, CoreError>) -> bool {
    res.is_ok()
}

fn send_refusal(e: &CoreError) -> String {
    format!("that message was not sent: {}", plain_reason(e))
}

fn plain_reason(e: &CoreError) -> String {
    // The transport's own words - a URL, "Connection refused (os error 111)" - say nothing to the person who pressed the
    // control, so the kinds that carry machine detail are said in plain words here and the detail goes to the log.
    match e {
        CoreError::Network(_) => "the server could not be reached".to_string(),
        CoreError::Busy => "the client was busy".to_string(),
        CoreError::NotSignedIn => "you are not signed in".to_string(),
        CoreError::Internal(_) => "something went wrong on this device".to_string(),
        other => other.to_string(),
    }
}

/// What the chat says when the server refuses to pin, mute or archive it. A mute that failed is the loud kind of quiet:
/// the person believes they will not be interrupted and every message still arrives.
fn flag_refusal(which: u8, on: bool, e: &CoreError) -> String {
    let what = match (which, on) {
        (0, true) => "this chat is not pinned",
        (0, false) => "this chat is still pinned",
        (1, true) => "this chat is not muted",
        (1, false) => "this chat is still muted",
        (2, true) => "this chat is not archived",
        _ => "this chat is still archived",
    };
    format!("{what}: {}", plain_reason(e))
}

/// What the chat says when a picture did not go. The words the person typed with it are still in the field and the
/// picture is one press away, so the sentence only has to say what happened, in the same plain words as the rest.
fn picture_refusal(e: &CoreError) -> String {
    let why = plain_reason(e);
    // "That picture format is not supported" tells someone what went wrong and nothing about what would work. The
    // formats named here are the ones this build can decode (the image crate features in kokogram-client-core), and
    // prepare.rs has a test that decodes a picture in each of them, so the sentence is not a promise nobody checked.
    let about_the_file = why.contains("format is not supported") || why.contains("not a picture") || why.contains("cannot be read");
    if about_the_file {
        return format!("that picture was not sent: {why} png, jpeg, webp, gif, bmp or tiff work here.");
    }
    format!("that picture was not sent: {why}")
}

/// What the Blocked card says above the list. "nobody blocked" is a claim about the account, so it is only said when the
/// server answered and the answer was empty.
#[derive(Debug, PartialEq)]
enum BlockedLine {
    Failed(String),
    Asking,
    Empty,
    Listed,
}

/// What the privacy switches can say about the values under them.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PrivacyLine {
    /// The ask failed. Carries the sentence, so a switch is never drawn as the account's on the strength of memory.
    Failed(String),
    Asking,
    Known,
}

fn privacy_line(known: bool, ask_error: Option<&str>) -> PrivacyLine {
    if let Some(why) = ask_error {
        return PrivacyLine::Failed(why.to_string());
    }
    if !known {
        return PrivacyLine::Asking;
    }
    PrivacyLine::Known
}

/// What the Linked devices section can say about the list under it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum DevicesLine {
    /// The ask failed. Carries the sentence, so a heading with nothing under it never reads as "no devices linked".
    Failed(String),
    Asking,
    Known(usize),
}

fn devices_line(known: bool, ask_error: Option<&str>, count: usize) -> DevicesLine {
    if let Some(why) = ask_error {
        return DevicesLine::Failed(why.to_string());
    }
    if !known {
        return DevicesLine::Asking;
    }
    DevicesLine::Known(count)
}

fn blocked_line(known: bool, ask_error: Option<&str>, list: &[String]) -> BlockedLine {
    if let Some(why) = ask_error {
        return BlockedLine::Failed(why.to_string());
    }
    if !known {
        return BlockedLine::Asking;
    }
    if list.is_empty() {
        return BlockedLine::Empty;
    }
    BlockedLine::Listed
}

/// The three switches after a save has come back: unchanged when it worked, and back where the account still has them
/// when it did not, with the reason kept beside them.
fn privacy_settled(
    asked: (bool, bool, bool),
    before: (bool, bool, bool),
    result: &Result<(), CoreError>,
) -> ((bool, bool, bool), Option<String>) {
    match result {
        Ok(()) => (asked, None),
        Err(e) => (before, Some(format!("these settings did not change: {}", plain_reason(e)))),
    }
}

/// What Settings says when it could not learn who is blocked. The list under it is either the last list that did arrive or
/// nothing at all, so the sentence has to say which of those the person is looking at.
fn blocked_list_refusal(e: &CoreError) -> String {
    format!("could not ask the server who is blocked: {}", plain_reason(e))
}

fn block_refusal(who: &str, blocking: bool, e: &CoreError) -> String {
    let why = plain_reason(e);
    if blocking {
        format!("{who} is not blocked: {why}")
    } else {
        format!("{who} is still blocked: {why}")
    }
}

/// What a members card says when a removal comes back refused. `who` is the name the person typed, absent when the
/// server was asked about nobody in particular. The server's own words go in only when they already read as a sentence:
/// "not found" is not one, and "alice was not removed: not found" is a double negative around a database word.
fn member_refusal(who: Option<&str>, why: &str) -> String {
    let not_found = why.trim().eq_ignore_ascii_case("not found");
    match (who, not_found) {
        (Some(name), true) => format!("{name} is not in this group"),
        (None, true) => "that person is not in this group".to_string(),
        (Some(name), false) => format!("{name} was not removed: {why}"),
        (None, false) => why.to_string(),
    }
}

impl App {
    fn boot() -> (App, Task<Msg>) {
        let dir = data_dir();
        let core = match Core::open(dir.to_str(), true) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("cannot open cache in {}: {e}", dir.display());
                std::process::exit(1);
            }
        };
        let panels = load_panels(&dir);
        let ap = std::fs::read_to_string(dir.join("appearance"))
            .map(|t| Appearance::parse(&t))
            .or_else(|_| std::fs::read_to_string(dir.join("theme")).map(|t| Appearance { theme: DTheme::from_name(t.trim()), ..Appearance::default() }))
            .unwrap_or_default();
        appearance::set_shape(ap.shape);
        let reduce_motion = std::fs::read_to_string(dir.join("reduce_motion")).map(|t| t.trim() == "1").unwrap_or(false);
        crate::anim::set_reduced(reduce_motion);
        let pal: &'static Palette = Box::leak(Box::new(ap.palette()));
        let info = core.session_info();
        let (signed, held, pending) = (info.is_some(), core.recovery_phrase(), core.recovery_unconfirmed());
        let mut app = App {
            tray_on: false,
            signed_in: signed,
            focused: true,
            server_in: info.map(|i| i.server).unwrap_or_else(|| "http://127.0.0.1:8080".into()),
            state: core.state(),
            online: false,
            core,
            user_in: String::new(),
            pass_in: String::new(),
            registering: false,
            recovering: false,
            phrase_in: String::new(),
            phrase: held,
            phrase_pending: signed && pending,
            phrase_saved: false,
            phrase_shown: false,
            copied: None,
            busy: false,
            current: None,
            msgs: vec![],
            peer_read: None,
            pending_deletes: Vec::new(),
            window: WINDOW_STEP,
            typing: vec![],
            selected_msg: None,
            held_delete: None,
            input: String::new(),
            reply: None,
            editing: None,
            pane: Pane::Chats,
            chan_open: panels.1,
            chan_w: panels.0,
            drag: false,
            width: 1100.0,
            height: 720.0,
            menu_at: Point::ORIGIN,
            accent_in: ap.accent.map(hex).unwrap_or_default(),
            reduce_motion,
            notify: flag(&dir, "notify", true),
            hide_text: flag(&dir, "hide_text", false),
            autostart: kokogram_platform::autostart::is_enabled(),
            updates: flag(&dir, "updates", true),
            upd: Upd::Idle,
            ap,
            pal,
            pal_cache: vec![(ap, pal)],
            msg_menu: None,
            jump: Tween::new(0.0, MS_UI, EASE_OUT),
            jumping: false,
            scroll_off: 0.0,
            panel: Tween::new(if panels.1 { 1.0 } else { 0.0 }, MS_UI, EASE_OUT),
            hl: Tween::new(0.0, if kokogram_core::env_var_os("KOKOGRAM_REDUCED_MOTION").is_some() { 0 } else { MS_UI }, EASE_IN_OUT),
            dialog: None,
            dialog_text: String::new(),
            mention_hits: Vec::new(),
            attach_note: None,
            name_in: String::new(),
            name_note: None,
            pw_next: String::new(),
            group_members: String::new(),
            dm_hits: Vec::new(),
            pics: RefCell::new(HashMap::new()),
            avatars: RefCell::new(HashMap::new()),
            results: vec![],
            notice: None,
            notice_since: None,
            notice_sticky: false,
            send_failure_notice: None,
            dialog_error: None,
            block_error: None,
            flag_error: None,
            group_verb: None,
            devices: vec![],
            device_notice: None,
            queue_notice: None,
            blocked: vec![],
            blocked_known: false,
            blocked_ask_error: None,
            // The same starting point as the core: nothing of that kind is sent until the account's settings are known,
            // so the switches must not open on values the device is not using.
            privacy: (false, false, false),
            privacy_error: None,
            send_error: None,
            privacy_known: false,
            privacy_ask_error: None,
            appearance_error: None,
            avatar_error: None,
            device_action_error: None,
            devices_known: false,
            devices_ask_error: None,
            show_archived: false,
        };
        app.check_queue_seal();
        let mut t = Task::batch([app.first_chat(), app.sync_pull(), app.other_devices_task(), app.blocked_task(), Task::done(Msg::TrayInit)]);
        if update::current().is_some() && app.updates {
            match update::staged(&dir) {
                Some(v) => app.upd = Upd::Staged(v),
                None => t = Task::batch([t, Task::done(Msg::UpdateCheck)]),
            }
        }
        (app, t)
    }

    fn pal(&self) -> &'static Palette {
        self.pal
    }

    /// Applies and saves a new appearance. Palettes are built once per distinct combination and kept for the
    /// life of the process (a few hundred bytes each), so views can hold `&'static Palette`.
    fn set_appearance_local(&mut self, ap: Appearance) {
        self.ap = ap;
        appearance::set_shape(ap.shape);
        self.pal = match self.pal_cache.iter().find(|(a, _)| *a == ap) {
            Some((_, p)) => p,
            None => {
                let p: &'static Palette = Box::leak(Box::new(ap.palette()));
                self.pal_cache.push((ap, p));
                p
            }
        };
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("appearance"), ap.serialize());
    }

    /// Applies a change made on this device and sends it to the account so other devices follow.
    fn set_appearance(&mut self, ap: Appearance) -> Task<Msg> {
        self.set_appearance_local(ap);
        self.sync_push()
    }

    fn sync_push(&self) -> Task<Msg> {
        if !self.signed_in {
            return Task::none();
        }
        let core = self.core.clone();
        let ap = self.ap;
        let accent = ap.accent.map(hex).unwrap_or_default();
        // The answer used to be dropped. The change is real on this device either way, but the line under these controls
        // promises the other devices follow, and nothing checked that they could.
        Task::perform(async move { core.appearance_set(ap.theme.name(), ap.shape.name(), &accent).await }, Msg::AppearanceSet)
    }

    /// Asks which devices are on the account, once a session is up. Nothing to ask before that.
    fn other_devices_task(&self) -> Task<Msg> {
        if !self.signed_in {
            return Task::none();
        }
        let core = self.core.clone();
        Task::perform(async move { core.devices().await }, Msg::OtherDevices)
    }

    /// The people this account has blocked, asked for once a session is up. It used to be asked only when Settings
    /// opened, so a chat with a blocked person looked ordinary - and offered to block them again - until the person
    /// happened to visit Settings in that session.
    fn privacy_task(&self) -> Task<Msg> {
        if !self.signed_in {
            return Task::none();
        }
        let core = self.core.clone();
        Task::perform(async move { core.settings_get().await }, Msg::PrivacyGot)
    }

    fn devices_task(&self) -> Task<Msg> {
        if !self.signed_in {
            return Task::none();
        }
        let core = self.core.clone();
        Task::perform(async move { core.devices().await }, Msg::Devices)
    }

    fn blocked_task(&self) -> Task<Msg> {
        if !self.signed_in {
            return Task::none();
        }
        let core = self.core.clone();
        Task::perform(async move { core.blocked().await }, Msg::Blocked)
    }

    /// Reads the account's appearance. Last write wins: the server's value replaces the local one.
    fn sync_pull(&self) -> Task<Msg> {
        if !self.signed_in {
            return Task::none();
        }
        let core = self.core.clone();
        Task::perform(async move { core.appearance_get().await }, Msg::Synced)
    }

    fn theme(&self) -> Theme {
        let p = self.pal();
        Theme::custom("kokogram", iced::theme::Palette { background: p.bg, text: p.ink, primary: p.accent, success: p.ok, warning: p.warn, danger: p.danger })
    }

    fn me(&self) -> String {
        self.core.session_info().map(|s| s.username).unwrap_or_default()
    }

    /// Says so, once per account, when the core cannot confirm this device's queue is sealed at rest. The question is
    /// asked of the core, which answers from the file itself rather than from a build's assumption; a sealed queue says
    /// nothing, because silence is the correct signal and it is what keeps the line meaningful the one time it appears.
    fn check_queue_seal(&mut self) {
        let me = self.me();
        if me.is_empty() {
            return;
        }
        let told = flag(&data_dir(), &format!("queue_told-{me}"), false);
        if let Some(line) = crate::devices::queue_notice(self.core.queue_sealed(), told) {
            self.queue_notice = Some(line);
            // Written when it is shown, like the other-device line: a window closed without reading it has still been
            // told, and a notice that returns on every launch is a notice people learn to dismiss.
            save_flag(&format!("queue_told-{me}"), true);
        }
    }

    /// Whether the card on screen is holding a refusal, which is the one case a click beside it does not close.
    fn refusal_holds_card(&self) -> bool {
        matches!(self.dialog, Some(Dialog::NewChat) | Some(Dialog::NewGroup) | Some(Dialog::Members))
            && self.dialog_error.is_some()
    }

    fn save_panels(&self) {
        let _ = std::fs::write(data_dir().join("panels"), format!("{} {}\n", self.chan_w, u8::from(self.chan_open)));
    }

    /// Effective chats panel width, clamped so the message column keeps at least MSG_MIN.
    fn panel_w(&self) -> f32 {
        let avail = (self.width - MSG_MIN).max(PANEL_MIN);
        self.chan_w.clamp(PANEL_MIN, PANEL_MAX).min(avail) * self.panel.value()
    }

    /// Width of the author column: the longest author in the open chat, capped at 16 characters.
    fn who_w(&self) -> f32 {
        let n = self.msgs.iter().filter(|m| !m.deleted).map(|m| m.author.chars().count()).max().unwrap_or(4).clamp(3, 16);
        let chip = if self.msgs.iter().any(|m| !m.deleted && self.avatar_of(&m.author).is_some()) { AVATAR_PX + SPACE_1 } else { 0.0 };
        (n as f32 * 8.2 + 4.0 + chip).ceil()
    }

    fn gutter(&self) -> f32 {
        if self.touch() { 0.0 } else { TIME_W + self.who_w() + 2.0 * SPACE_2 }
    }

    fn layout(&self) -> Layout {
        layout_for(self.width)
    }

    /// Group members whose name starts with the @token at the end of `text`, the ones worth offering while someone
    /// types a mention. Only in a group: a mention is how you call one person out of several.
    fn mentions_for(&self, text: &str) -> Vec<String> {
        let Some(chat) = self.current.and_then(|id| self.chat(id)) else { return Vec::new() };
        if chat.kind != ChatKind::Group {
            return Vec::new();
        }
        let Some(at) = text.rfind('@') else { return Vec::new() };
        // Only the word being typed counts: an @ earlier in the sentence is already a mention.
        let token = &text[at + 1..];
        if token.contains(char::is_whitespace) {
            return Vec::new();
        }
        let me = self.me();
        let mut hits: Vec<String> = chat
            .members
            .iter()
            .filter(|m| *m != &me)
            .filter(|m| m.to_lowercase().starts_with(&token.to_lowercase()))
            .cloned()
            .collect();
        hits.sort();
        hits.truncate(6);
        hits
    }

    fn chat(&self, id: i64) -> Option<&kokogram_client_core::ChatInfo> {
        self.state.as_ref()?.chats.iter().find(|c| c.id == id)
    }

    /// What to call a person here: the name they set, or their username when they have none.
    fn display(&self, user: &str) -> String {
        self.core.display_name(user).unwrap_or_else(|| user.to_string())
    }

    fn peer_of(&self, id: i64) -> String {
        self.chat(id).map(|c| c.peer.clone()).unwrap_or_default()
    }

    /// Chats as the list shows them, in chat order, minus the archived ones unless asked for.
    fn visible_chats(&self) -> Vec<&kokogram_client_core::ChatInfo> {
        let Some(st) = &self.state else { return vec![] };
        let mut v: Vec<&kokogram_client_core::ChatInfo> = st.chats.iter().filter(|c| self.show_archived || !c.archived).collect();
        v.sort_by(|a, b| chat_order(a, b));
        v
    }

    /// Picks the first chat when nothing is open yet.
    fn first_chat(&mut self) -> Task<Msg> {
        if self.current.is_some() {
            return Task::none();
        }
        let ch = self.visible_chats().first().map(|c| c.id);
        match ch {
            Some(ch) => {
                let pane = self.pane;
                let t = self.open(ch);
                self.pane = pane;
                t
            }
            None => Task::none(),
        }
    }

    fn open(&mut self, ch: i64) -> Task<Msg> {
        self.current = Some(ch);
        self.window = WINDOW_STEP;
        self.editing = None;
        self.reply = None;
        self.selected_msg = None;
        self.msgs = self.core.cached(ch, None, self.window);
        self.peer_read = self.core.peer_read(ch);
        self.core.set_foreground(foreground_for(self.focused, Some(ch)));
        if self.layout() == Layout::Phone {
            self.pane = Pane::Messages;
        }
        Task::none()
    }

    fn refresh_msgs(&mut self) {
        if let Some(ch) = self.current {
            self.msgs = self.core.cached(ch, None, self.window);
            self.peer_read = self.core.peer_read(ch);
        }
        self.refresh_pending_deletes();
    }

    /// Asks the core which deletes in the open chat are still in the outbox. The answer is the queue's, not this
    /// window's guess, so it clears by itself when the queue drains.
    fn refresh_pending_deletes(&mut self) {
        self.pending_deletes = self.current.map(|ch| self.core.pending_deletes(ch)).unwrap_or_default();
    }

    fn touch(&self) -> bool {
        self.layout() == Layout::Phone
    }

    fn row_h(&self) -> f32 {
        if self.touch() { SIZE_TOUCH } else { 30.0 }
    }

    /// Row index of the open chat inside the visible list, if any.
    /// Whether a composer is on screen, which is the only case a toast has to clear.
    fn composer_shown(&self) -> bool {
        if self.current.is_none() {
            return false;
        }
        match self.layout() {
            Layout::Phone => self.pane == Pane::Messages,
            _ => true,
        }
    }

    fn hl_index(&self) -> Option<usize> {
        let cur = self.current?;
        self.visible_chats().iter().position(|c| c.id == cur)
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        let closes_menu = matches!(msg, Msg::Reply(_) | Msg::Edit(_) | Msg::Delete(_) | Msg::SaveImage(_) | Msg::CopyImage(_));
        let focus_composer = matches!(msg, Msg::Reply(_) | Msg::Edit(_));
        let t = self.update_inner(msg);
        let t = if focus_composer { Task::batch([t, iced::widget::operation::focus("composer")]) } else { t };
        if closes_menu {
            self.msg_menu = None;
        }
        match (&self.notice, self.notice_since) {
            (Some(_), None) => self.notice_since = Some(Instant::now()),
            (None, Some(_)) => self.notice_since = None,
            _ => {}
        }
        if let Some(i) = self.hl_index() {
            self.hl.go(i as f32 * self.row_h());
        }
        t
    }

    fn update_inner(&mut self, msg: Msg) -> Task<Msg> {
        // Window and tray plumbing. These return early because they produce their own tasks.
        match msg {
            Msg::TrayInit => {
                self.tray_on = tray_create();
                return Task::none();
            }
            Msg::Tray(Action::Open) => {
                return iced::window::oldest().and_then(|id| Task::batch([iced::window::set_mode(id, iced::window::Mode::Windowed), iced::window::gain_focus(id)]));
            }
            Msg::Tray(Action::Quit) => return iced::exit(),
            #[cfg(target_os = "linux")]
            Msg::Tray(Action::Ready) => {
                self.tray_on = true;
                return Task::none();
            }
            // With a tray, closing the window hides it. Without one, closing quits, as before.
            Msg::CloseRequested(id) => return if self.tray_on { iced::window::set_mode(id, iced::window::Mode::Hidden) } else { iced::window::close(id) },
            _ => {}
        }
        match msg {
            Msg::ServerIn(v) => self.server_in = v,
            Msg::UserIn(v) => self.user_in = v,
            Msg::PassIn(v) => self.pass_in = v,
            Msg::ToggleRegister => {
                self.registering = !self.registering;
                self.recovering = false;
            }
            Msg::ToggleRecover => {
                self.recovering = !self.recovering;
                self.registering = false;
            }
            Msg::PhraseIn(v) => self.phrase_in = v,
            Msg::Copy(t, what) => {
                self.copied = Some((what.to_string(), Instant::now()));
                return iced::clipboard::write(t);
            }
            Msg::DismissCopied => self.copied = None,
            Msg::PhraseSaved(on) => self.phrase_saved = on,
            Msg::PhraseContinue => {
                if self.phrase_saved {
                    self.core.confirm_recovery_saved();
                    self.phrase_pending = false;
                    self.phrase_saved = false;
                }
            }
            Msg::PhraseShow => self.phrase_shown = !self.phrase_shown,
            Msg::PhraseMade(r) => match r {
                Ok(p) => {
                    self.dialog = None;
                    self.phrase = Some(p);
                    self.phrase_shown = true;
                }
                Err(e) => self.notice = Some(err(e)),
            },
            Msg::Submit => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.notice = None;
                self.notice_sticky = false;
                let (core, s, u, p, r) = (self.core.clone(), self.server_in.trim().to_string(), self.user_in.clone(), self.pass_in.clone(), self.registering);
                if self.recovering {
                    let phrase = self.phrase_in.clone();
                    return Task::perform(async move { core.recover_account(s, u, phrase, p, Some("desktop".into())).await }, Msg::Authed);
                }
                return Task::perform(async move { core.sign_in(s, u, p, r, Some("desktop".into())).await }, Msg::Authed);
            }
            Msg::Authed(r) => {
                self.busy = false;
                match r {
                    Ok(()) => {
                        self.signed_in = true;
                        self.pass_in.clear();
                        self.phrase_in.clear();
                        self.recovering = false;
                        self.phrase = self.core.recovery_phrase();
                        self.phrase_pending = self.core.recovery_unconfirmed();
                        self.state = self.core.state();
                        self.check_queue_seal();
                        return Task::batch([self.first_chat(), self.sync_pull(), self.other_devices_task(), self.blocked_task()]);
                    }
                    Err(e) => self.notice = Some(err(e)),
                }
            }
            Msg::Focus(on) => {
                self.focused = on;
                self.core.set_foreground(foreground_for(on, self.current));
            }
            // Signing out forgets this device's keys and the messages it holds, so it asks first - the same rule the
            // web client follows, in words a person can act on.
            Msg::SignOut => {
                self.dialog = Some(Dialog::SignOut);
                return Task::none();
            }
            Msg::SignOutNow => {
                self.dialog = None;
                // Nobody is looking at anything once this window is signed out, and the next account must not inherit it.
                self.core.set_foreground(None);
                let core = self.core.clone();
                return Task::perform(async move { core.sign_out().await }, Msg::SignedOut);
            }
            Msg::Open(ch) => return self.open(ch),
            Msg::OpenImage(id) => {
                if self.core.picture(id).is_some() { self.dialog = Some(Dialog::Image(id)); }
            }
            Msg::CycleChat(step) => {
                let ids: Vec<i64> = self.visible_chats().iter().map(|c| c.id).collect();
                if !ids.is_empty() && self.dialog.is_none() {
                    let at = self.current.and_then(|c| ids.iter().position(|i| *i == c));
                    let next = match at {
                        Some(i) => (i as i32 + step).rem_euclid(ids.len() as i32) as usize,
                        None => 0,
                    };
                    return self.open(ids[next]);
                }
            }
            Msg::Pane(p) => self.pane = p,
            Msg::SetTheme(t) => return self.set_appearance(Appearance { theme: t, ..self.ap }),
            Msg::SetReduceMotion(on) => {
                self.reduce_motion = on;
                crate::anim::set_reduced(on);
                let dir = data_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(dir.join("reduce_motion"), if on { "1" } else { "0" });
            }
            Msg::SetNotify(on) => {
                self.notify = on;
                save_flag("notify", on);
            }
            Msg::SetHideText(on) => {
                self.hide_text = on;
                save_flag("hide_text", on);
            }
            Msg::SetAutostart(on) => match kokogram_platform::autostart::set_enabled(on) {
                Ok(()) => self.autostart = on,
                Err(e) => {
                    // The switch stays where it was, which is the truth. The reason stays until it is dismissed, and it
                    // is said in a person's terms: the system's own error is not a sentence anybody can act on.
                    eprintln!("autostart: {e}");
                    self.notice = Some("start with the computer was not changed: the system would not take the setting".into());
                    self.notice_sticky = true;
                }
            },
            Msg::SetUpdates(on) => {
                self.updates = on;
                save_flag("updates", on);
                if on && self.upd == Upd::Idle {
                    return Task::done(Msg::UpdateCheck);
                }
            }
            Msg::UpdateCheck => {
                if self.updates && matches!(self.upd, Upd::Idle | Upd::Current | Upd::Failed(_) | Upd::Available(_)) {
                    self.upd = Upd::Checking;
                    return Task::perform(update::check_async(), Msg::UpdateFound);
                }
            }
            Msg::UpdateFound(r) => match r {
                Ok(Some(f)) => {
                    self.notice = Some(format!("kokogram {} is out. Open settings to update.", f.version));
                    self.upd = Upd::Available(f);
                }
                Ok(None) => self.upd = Upd::Current,
                Err(e) => self.upd = Upd::Failed(e),
            },
            Msg::UpdateGet => {
                if let Upd::Available(f) = std::mem::replace(&mut self.upd, Upd::Downloading) {
                    return Task::perform(update::download_async(data_dir(), f), Msg::UpdateStaged);
                }
            }
            Msg::UpdateStaged(r) => self.upd = r.map(Upd::Staged).unwrap_or_else(Upd::Failed),
            Msg::SetShape(sh) => return self.set_appearance(Appearance { shape: sh, ..self.ap }),
            Msg::SetAccent(a) => {
                self.accent_in = a.map(hex).unwrap_or_default();
                return self.set_appearance(Appearance { accent: a, ..self.ap });
            }
            Msg::Synced(Some((t, sh, ac))) => {
                let ap = Appearance { theme: DTheme::from_name(&t), shape: Shape::from_name(&sh), accent: parse_hex(&ac) };
                if ap != self.ap {
                    self.accent_in = ap.accent.map(hex).unwrap_or_default();
                    self.set_appearance_local(ap);
                }
            }
            Msg::Synced(None) => {
                // The account has none yet: publish this device's choice so the next device starts from it.
                if self.ap != Appearance::default() {
                    return self.sync_push();
                }
            }
            Msg::AccentIn(v) => {
                if let Some(c) = parse_hex(&v) {
                    if Some(c) != self.ap.accent {
                        self.accent_in = v;
                        return self.set_appearance(Appearance { accent: Some(c), ..self.ap });
                    }
                }
                self.accent_in = v;
            }
            Msg::Resized(s) => {
                self.width = s.width;
                self.height = s.height;
            }
            Msg::Keep => {}
            Msg::Core(ev) => return self.on_event(ev),
            Msg::Input(v) => {
                if let (Some(ch), None, false) = (self.current, self.editing, v.is_empty()) {
                    self.core.typing(ch);
                }
                let picker_was = !self.mention_hits.is_empty();
                self.mention_hits = self.mentions_for(&v);
                self.input = v;
                self.selected_msg = None;
                // The picker row appears and disappears above the composer, which rebuilds the field and
                // used to leave it without the keyboard: typing after an @ went nowhere. Ask for it back.
                if picker_was != !self.mention_hits.is_empty() {
                    return iced::widget::operation::focus("composer");
                }
            }
            Msg::Send => {
                // Enter completes the name the picker is showing before it ever sends the message.
                if let Some(name) = self.mention_hits.first().cloned() {
                    return self.update(Msg::MentionPick(name));
                }
                let (Some(ch), content) = (self.current, self.input.trim().to_string()) else { return Task::none() };
                if content.is_empty() {
                    return Task::none();
                }
                let res = match self.editing.take() {
                    Some(id) => self.core.edit(id, &content).map(|_| None),
                    None => self.core.send(ch, &content, self.reply.take()).map(Some),
                };
                // The words leave the field only when the core took them. A send or an edit that failed leaves them where
                // the person can try again, and the reason stays beside them: a notice that closes itself left someone
                // with a message that did not go and no word about why.
                if !draft_taken(&res) {
                    if let Err(e) = &res {
                        eprintln!("send(): {e}");
                        self.send_error = Some(send_refusal(e));
                    }
                    return Task::none();
                }
                if let Ok(_id) = res {
                    // The core only answers Ok once the words are in the outbox, and from there the row in the chat is the
                    // copy: a refusal marks that row rather than putting a second copy back in the field.
                    self.input.clear();
                    self.reply = None;
                    self.send_error = None;
                }
            }
            Msg::Attach => return self.update(Msg::OpenDialog(Dialog::Attach)),
            // The chooser may not answer at all on a desktop without a portal, so the card stays open with the
            // path field in front of the person instead of the click doing nothing.
            // The card stays behind the chooser, so a chooser that never appears or returns nothing leaves a
            // person with a path field and the drop hint in front of them rather than a dead click.
            Msg::AttachPick => return Task::perform(pick_picture(), |p| p.map_or(Msg::AttachNothing, Msg::Picture)),
            Msg::AttachNothing => self.attach_note = Some("Nothing chosen. Type a path, or drop a file on the window.".into()),
            Msg::Picture(path) => {
                self.dialog = None;
                let Some(ch) = self.current else { return Task::none() };
                if !self.signed_in || self.editing.is_some() {
                    return Task::none();
                }
                let (core, caption, reply) = (self.core.clone(), self.input.trim().to_string(), self.reply.take());
                // The caption stays in the field until the core has it: a send that fails immediately leaves the words
                // where the person typed them, and the card comes back with the reason and the path still in it.
                let kept = path.clone();
                let said = caption.clone();
                return Task::perform(send_picture(core, ch, caption, path, reply), move |r| Msg::PictureDone(ch, kept.clone(), said.clone(), reply, r));
            }
            Msg::SaveImage(id) => return Task::perform(save_picture(self.core.clone(), id), Msg::ImageSaved),
            Msg::CopyImage(id) => return Task::perform(copy_picture(self.core.clone(), id), Msg::Copied),
            Msg::Copied(r) => match r {
                Ok(()) => self.copied = Some(("Image copied".into(), Instant::now())),
                Err(e) => {
                    self.notice = Some(format!("the picture was not copied: {}", plain_reason(&e)));
                    self.notice_sticky = true;
                }
            },
            Msg::NameIn(v) => {
                self.name_in = v;
                self.name_note = None;
            }
            Msg::SaveName => match self.core.set_display_name(&self.name_in) {
                Ok(()) => self.name_note = Some(if self.name_in.trim().is_empty() { "Cleared. People see your username again.".into() } else { "Saved. Your chats get it now.".into() }),
                Err(e) => self.name_note = Some(e.to_string()),
            },
            Msg::PickAvatar => return Task::perform(pick_picture(), |p| p.map_or(Msg::AttachNothing, |p| Msg::SetAvatar(Some(p)))),
            Msg::MentionTab => {
                if let Some(name) = self.mention_hits.first().cloned() {
                    return self.update(Msg::MentionPick(name));
                }
            }
            Msg::MentionPick(name) => {
                // Replace the @token being typed with the whole name, and leave the cursor after it.
                let mut text = self.input.clone();
                if let Some(at) = text.rfind('@') {
                    text.truncate(at);
                }
                text.push('@');
                text.push_str(&name);
                text.push(' ');
                self.input = text;
                self.mention_hits.clear();
                return iced::widget::operation::focus("composer");
            }
            Msg::SetAvatarPath => {
                let path = self.dialog_text.trim().to_string();
                if path.is_empty() {
                    return Task::none();
                }
                self.dialog_text.clear();
                return self.update(Msg::SetAvatar(Some(PathBuf::from(path))));
            }
            Msg::SetAvatar(path) => {
                let core = self.core.clone();
                self.avatar_error = None;
                return Task::perform(set_avatar(core, path), Msg::AvatarSet);
            }
            Msg::AvatarSet(r) => {
                // What can fail here is reading the file, not reaching the account: the avatar goes into the outbox per
                // chat and is carried when the server is back, which is why the line under the row can promise the other
                // devices without an answer. A path that is not a picture is the failure this arm actually sees.
                self.avatar_error = match r {
                    Ok(()) => None,
                    Err(e) => {
                        eprintln!("set_avatar: {e}");
                        Some(format!("that picture was not set: {}", plain_reason(&e)))
                    }
                };
            }
            Msg::Select(id) => self.selected_msg = if self.selected_msg == Some(id) { None } else { Some(id) },
            Msg::Reply(id) => {
                self.reply = Some(id);
                self.editing = None;
                self.selected_msg = None;
            }
            Msg::Edit(id) => {
                if let Some(m) = self.msgs.iter().find(|m| m.id == id) {
                    self.input = m.content.clone();
                    self.editing = Some(id);
                    self.reply = None;
                    self.selected_msg = None;
                }
            }
            Msg::DiscardSend(client_id) => {
                if !self.core.discard_send(&client_id) {
                    self.send_error = Some("that message is no longer waiting to be sent".into());
                }
            }
            Msg::RetrySend(client_id) => {
                // The row is the only surface a refused message has: the words and the retry live on it, and the field
                // stays empty, so there is one copy of the message and one thing to press.
                if !self.core.retry_send(&client_id) {
                    // Nothing was refused to retry: say so rather than leaving the click doing nothing.
                    self.send_error = Some("that message is no longer waiting to be sent".into());
                } else if self.send_failure_notice.as_deref() == Some(client_id.as_str()) {
                    // The message is on its way again, so the sentence saying it was not sent goes with it. The row now
                    // carries the state; a notice left behind would contradict the chat it sits under.
                    self.notice = None;
                    self.notice_sticky = false;
                    self.send_failure_notice = None;
                }
            }
            Msg::Delete(id) => {
                // Hold the delete for a moment so a mistap can be taken back. The core sends nothing until it lands.
                self.selected_msg = None;
                self.held_delete = Some(id);
                return Task::perform(
                    async move {
                        tokio::time::sleep(std::time::Duration::from_secs(DELETE_HOLD_SECS)).await;
                        id
                    },
                    Msg::CommitDelete,
                );
            }
            Msg::CommitDelete(id) => {
                if self.held_delete == Some(id) {
                    self.held_delete = None;
                    if let Err(e) = self.core.delete(id) {
                        // The message is still there, which is the truth. The reason stays until it is dismissed.
                        self.notice = Some(format!("that message was not deleted: {}", plain_reason(&e)));
                        self.notice_sticky = true;
                    }
                }
            }
            Msg::UndoDelete => self.held_delete = None,
            Msg::Flag(which) => {
                if let Some(ch) = self.current {
                    let (pinned, muted, archived) = self.chat(ch).map(|c| (c.pinned, c.muted, c.archived)).unwrap_or((false, false, false));
                    let on = match which {
                        0 => !pinned,
                        1 => !muted,
                        _ => !archived,
                    };
                    let core = self.core.clone();
                    self.flag_error = None;
                    return Task::perform(
                        async move {
                            let r = core
                                .set_chat_flags(ch, (which == 0).then_some(on), (which == 1).then_some(on), (which == 2).then_some(on))
                                .await;
                            r
                        },
                        move |r| Msg::FlagResult(ch, which, on, r),
                    );
                }
            }
            Msg::PictureDone(ch, path, caption, reply, r) => match r {
                Ok(()) => {
                    if !caption.is_empty() && self.input.trim() == caption {
                        self.input.clear();
                    }
                }
                Err(e) => {
                    if self.reply.is_none() {
                        self.reply = reply;
                    }
                    // A picture that reaches the outbox is queued, not failed - the row says "sending" and the core
                    // carries it when the server is back. What arrives here is the immediate kind: a path that is not a
                    // picture, a core that is busy, a session that is gone. Those are the card's business, so the card
                    // comes back with the path still in it and the reason in its own words, where the toast used to be
                    // the only sign and the words the person had typed went with it.
                    eprintln!("send_picture({ch}, {}): {e}", path.display());
                    if self.current == Some(ch) {
                        self.dialog = Some(Dialog::Attach);
                        self.dialog_text = path.display().to_string();
                        self.attach_note = Some(picture_refusal(&e));
                    }
                }
            },
            Msg::FlagResult(ch, which, on, r) => {
                self.state = self.core.state();
                match r {
                    Ok(()) => self.flag_error = None,
                    Err(e) => {
                        eprintln!("set_chat_flags({ch}, which={which}, on={on}) failed: {e}");
                        self.flag_error = Some((ch, which, flag_refusal(which, on, &e)));
                    }
                }
            }
            Msg::CancelCompose => {
                self.editing = None;
                self.reply = None;
                self.input.clear();
            }
            Msg::JumpTo(id) => {
                if let Some(i) = self.msgs.iter().position(|m| m.id == id) {
                    let start = self.msgs.len().saturating_sub(self.window);
                    if i < start {
                        self.window = self.msgs.len() - i + 3;
                    }
                    return iced::advanced::widget::operate(Locate { target: msg_id(id), list: MSG_LIST.into(), rel: None, view: None }).map(Msg::JumpAt);
                }
            }
            Msg::JumpAt(Some(to)) => {
                self.jump = Tween::new(self.scroll_off, MS_UI, EASE_OUT);
                self.jump.go(to);
                self.jumping = true;
                return iced::widget::operation::scroll_to(MSG_LIST, scrollable::AbsoluteOffset { x: None, y: Some(self.jump.value()) });
            }
            Msg::JumpAt(None) => {}
            Msg::Scrolled(y) => {
                self.scroll_off = y;
                if y <= 2.0 {
                    if let (Some(ch), Some(first)) = (self.current, self.msgs.first().map(|m| m.id)) {
                        if self.msgs.len() >= self.window {
                            let older = self.core.cached(ch, Some(first), WINDOW_STEP);
                            if !older.is_empty() {
                                self.window += older.len();
                                self.refresh_msgs();
                            }
                        }
                    }
                }
            }
            Msg::OpenDialog(d) => {
                self.dialog_text.clear();
                self.dialog_error = None;
                self.group_verb = None;
                self.attach_note = None;
                self.pw_next.clear();
                self.group_members.clear();
                self.results.clear();
                self.dm_hits.clear();
                let opening_settings = d == Dialog::Settings;
                self.dialog = Some(d);
                if opening_settings {
                    self.name_in = self.core.my_display_name().unwrap_or_default();
                    self.name_note = None;
                    // Opening the card asks again, so what the last ask ended in is not the state of this one: without
                    // this, a card opened after a failed ask went on showing that failure while a fresh ask was in the
                    // air, which is the same lie in the other direction.
                    self.blocked_known = false;
                    self.blocked_ask_error = None;
                    self.devices_known = false;
                    self.devices_ask_error = None;
                    self.privacy_known = false;
                    self.privacy_ask_error = None;
                    let core = self.core.clone();
                    let core2 = self.core.clone();
                    let core3 = self.core.clone();
                    return Task::batch([
                        Task::perform(async move { core.devices().await }, Msg::Devices),
                        Task::perform(async move { core2.blocked().await }, Msg::Blocked),
                        Task::perform(async move { core3.settings_get().await }, Msg::PrivacyGot),
                    ]);
                }
                if !opening_settings {
                    return iced::widget::operation::focus("dialog-input");
                }
            }
            Msg::DialogIn(v) => {
                if self.dialog == Some(Dialog::Search) {
                    self.results = self.core.search(&v, None, 30);
                }
                let ask = self.dialog == Some(Dialog::NewChat) && !v.trim().trim_start_matches('@').is_empty();
                self.dialog_text = v.clone();
                // The name changed, so the last refusal is about a different name. It goes with the old one.
                self.dialog_error = None;
                if ask {
                    let core = self.core.clone();
                    return Task::perform(async move { let h = core.search_users(&v).await; (v, h) }, |(q, h)| Msg::DmHits(q, h));
                }
                self.dm_hits.clear();
            }
            Msg::PwNext(v) => self.pw_next = v,
            Msg::GroupMembers(v) => {
                self.group_members = v;
                self.dialog_error = None;
            }
            Msg::GroupRemove(name) => {
                if let Some(ch) = self.current {
                    let core = self.core.clone();
                    // Kept so a refusal can say whose removal failed. The sentence is built when the answer comes back,
                    // because what it says depends on what the server said.
                    self.group_verb = if name.is_empty() { None } else { Some(name.clone()) };
                    return Task::perform(async move { core.remove_group_member(ch, &name).await }, Msg::GroupDone);
                }
            }
            Msg::GroupDone(r) => {
                self.state = self.core.state();
                // A member who could not be added, or a group that could not be changed, says so in the card that asked.
                // A toast expired and left the card looking as if the change had gone through.
                if let Err(e) = r {
                    let why = err(e);
                    let who = self.group_verb.take();
                    self.dialog_error = Some(member_refusal(who.as_deref(), &why));
                } else {
                    // It worked, so the name has no further use: the card's field is empty for the next one.
                    self.dialog_text.clear();
                    self.group_verb = None;
                }
                if self.current.is_some_and(|c| self.chat(c).is_none()) {
                    self.current = None;
                    self.dialog = None;
                }
            }
            Msg::DmHits(q, h) => {
                if q == self.dialog_text {
                    self.dm_hits = h;
                }
            }
            Msg::PickChat(name) => {
                self.dialog_error = None;
                let core = self.core.clone();
                return Task::perform(async move { core.open_chat(&name).await }, Msg::Chat);
            }
            Msg::DialogCancel => {
                self.dialog = None;
                self.dialog_error = None;
            }
            // A card holding a refusal is not closed by a click beside it: the refusal has nowhere else to live, and the
            // card's own close control is one click away for a person who is done with it.
            Msg::DialogOutside => {
                if !self.refusal_holds_card() {
                    self.dialog = None;
                    self.dialog_error = None;
                }
            }
            Msg::BubbleMenu(m) => {
                self.msg_menu = m;
                self.menu_at = pointer();
            }
            Msg::CopyText(t) => {
                self.msg_menu = None;
                self.copied = Some(("Copied".into(), Instant::now()));
                return iced::clipboard::write(t);
            }
            Msg::ClearSelect => self.selected_msg = None,
            Msg::DismissNotice => {
                self.notice_sticky = false;
                self.notice = None;
                self.notice_since = None;
            }
            Msg::TrayInit | Msg::Tray(_) | Msg::CloseRequested(_) => {}
            // Esc closes the topmost layer: message menu, then dialog, then the error toast.
            Msg::Escape => {
                if self.msg_menu.is_some() {
                    self.msg_menu = None;
                } else if self.dialog.is_some() {
                    if !self.refusal_holds_card() {
                        self.dialog = None;
                        self.dialog_error = None;
                    }
                } else if self.copied.is_some() {
                    self.copied = None;
                } else if self.notice.is_some() {
                    self.notice = None;
                    self.notice_since = None;
                    self.notice_sticky = false;
                } else if self.selected_msg.is_some() {
                    self.selected_msg = None;
                }
            }
            Msg::DialogOk => {
                let v = self.dialog_text.trim().to_string();
                let core = self.core.clone();
                match self.dialog {
                    Some(Dialog::Attach) => {
                        if v.is_empty() {
                            return Task::none();
                        }
                        self.dialog = None;
                        return self.update(Msg::Picture(PathBuf::from(v)));
                    }
                    Some(Dialog::DeleteAccount) => {
                        if v != self.me() {
                            return Task::none();
                        }
                        // The card stays until the answer comes back: closing it first leaves a failed deletion with
                        // nothing on screen to say it did not happen.
                        self.dialog_error = None;
                        return Task::perform(async move { core.delete_account(&v).await }, Msg::AccountDeleted);
                    }
                    Some(Dialog::ChangePassword) => {
                        let next = self.pw_next.clone();
                        if v.len() < 8 || next.len() < 8 {
                            self.notice = Some("passwords are at least 8 characters".into());
                            return Task::none();
                        }
                        self.dialog_error = None;
                        return Task::perform(async move { core.change_password(&v, &next).await }, Msg::PasswordChanged);
                    }
                    Some(Dialog::NewPhrase) => {
                        if v.len() < 8 {
                            self.notice = Some("passwords are at least 8 characters".into());
                            return Task::none();
                        }
                        self.dialog = None;
                        return Task::perform(async move { core.new_recovery_phrase(&v).await }, Msg::PhraseMade);
                    }
                    Some(Dialog::NewGroup) => {
                        let members: Vec<String> = self.group_members.split([',', ' ']).map(|m| m.trim().trim_start_matches('@').to_string()).filter(|m| !m.is_empty()).collect();
                        if v.is_empty() || members.is_empty() {
                            return Task::none();
                        }
                        // The card stays up while the server answers, for the same reason the new-chat card does.
                        self.dialog_error = None;
                        return Task::perform(async move { core.create_group(&v, &members).await }, Msg::GroupCreated);
                    }
                    Some(Dialog::Members) => {
                        let Some(ch) = self.current else { return Task::none() };
                        let name = v.trim_start_matches('@').to_string();
                        if name.is_empty() {
                            return Task::none();
                        }
                        // The name stays in the field while the server answers, so a refusal comes back with it still
                        // there: retyping a name the person already typed is work the card invented for them.
                        return Task::perform(async move { core.add_group_member(ch, &name).await }, Msg::GroupDone);
                    }
                    Some(Dialog::NewChat) => {
                        if v.is_empty() {
                            return Task::none();
                        }
                        let name = v.trim_start_matches('@').to_string();
                        // The card stays up while the server answers. Closing it first meant a refusal had nowhere to
                        // show itself, and the person was left typing into the chat they were already in.
                        self.dialog_error = None;
                        return Task::perform(async move { core.open_chat(&name).await }, Msg::Chat);
                    }
                    _ => {}
                }
            }
            Msg::SignedOut(r) => {
                if let Err(e) = r {
                    eprintln!("sign_out(): {e}");
                    self.notice = Some(action_refusal("you are still signed in on this device", &e));
                    self.notice_sticky = true;
                }
            }
            Msg::ImageSaved(r) => {
                if let Err(e) = r {
                    eprintln!("save_picture(): {e}");
                    self.notice = Some(action_refusal("that picture was not saved", &e));
                    self.notice_sticky = true;
                }
            }
            Msg::AccountDeleted(Ok(())) => self.dialog = None,
            Msg::AccountDeleted(Err(e)) => {
                eprintln!("delete_account(): {e}");
                self.dialog_error = Some(action_refusal("the account was not deleted", &e));
            }
            Msg::PasswordChanged(Ok(())) => self.dialog = None,
            Msg::PasswordChanged(Err(e)) => {
                eprintln!("change_password(): {e}");
                self.dialog_error = Some(action_refusal("the password was not changed", &e));
            }
            Msg::Chat(r) => match r {
                Ok(ch) => {
                    self.dialog = None;
                    self.dialog_text.clear();
                    self.dialog_error = None;
                    self.state = self.core.state();
                    return self.open(ch);
                }
                // The chat was not made, so there is no screen for this to live on except the card that asked for it.
                // It comes back with the name still in it and the reason under it, and nothing behind it is reachable
                // while it is up: the composer belongs to a chat the person did not choose.
                Err(e) => {
                    self.dialog_error = Some(err(e));
                    self.dialog = Some(Dialog::NewChat);
                }
            },
            // A group that was refused comes back into the group card, with the name and the members still in it.
            Msg::GroupCreated(r) => match r {
                Ok(ch) => {
                    self.dialog = None;
                    self.dialog_text.clear();
                    self.group_members.clear();
                    self.dialog_error = None;
                    self.state = self.core.state();
                    return self.open(ch);
                }
                Err(e) => {
                    self.dialog_error = Some(err(e));
                    self.dialog = Some(Dialog::NewGroup);
                }
            },
            Msg::Block(name) => {
                // No toast on success: the chat says "You blocked {name}. Their messages are refused." for as long as it
                // is true. A failure is the opposite case - nothing changes on screen - so it keeps the sentence here.
                let core = self.core.clone();
                let who = name.clone();
                let asked = who.clone();
                self.block_error = None;
                return Task::perform(
                    async move { let r = core.block(&who).await; (r, core.blocked().await) },
                    move |(r, list)| Msg::BlockResult(asked.clone(), true, r, list),
                );
            }
            Msg::Unblock(name) => {
                let core = self.core.clone();
                let who = name.clone();
                let asked = who.clone();
                self.block_error = None;
                return Task::perform(
                    async move { let r = core.unblock(&who).await; (r, core.blocked().await) },
                    move |(r, list)| Msg::BlockResult(asked.clone(), false, r, list),
                );
            }
            Msg::BlockResult(who, on, r, list) => {
                if let Ok(list) = list {
                    self.blocked = list;
                    self.blocked_known = true;
                }
                self.block_error = match r {
                    Ok(()) => None,
                    Err(e) => {
                        eprintln!("block({who}, on={on}) failed: {e}");
                        Some((who.clone(), on, block_refusal(&who, on, &e)))
                    }
                };
            }
            Msg::Devices(Ok(v)) => {
                self.devices = v;
                self.devices_known = true;
                self.devices_ask_error = None;
            }
            Msg::Devices(Err(e)) => {
                // The list below is the last one that arrived. An empty card is not "no devices are linked": that is a
                // claim about the account, and this ask did not get an answer.
                eprintln!("devices(): {e}");
                self.devices_ask_error = Some(format!("could not ask the server which devices are linked: {}", plain_reason(&e)));
            }
            Msg::DevicesRetry => {
                self.devices_ask_error = None;
                self.devices_known = false;
                return self.devices_task();
            }
            Msg::OtherDevices(r) => {
                // A server that will not say leaves this silent: a warning about a device the person may not have is
                // worse than the silence it warns about.
                let others = match r {
                    Ok(list) => list.iter().filter(|d| !d.current).count(),
                    Err(_) => 0,
                };
                let me = self.me();
                if !me.is_empty() {
                    let told = flag(&data_dir(), &format!("devices_told-{me}"), false);
                    if let Some(line) = crate::devices::other_device_notice(others, told) {
                        self.device_notice = Some(line);
                        // Written when it is shown, not when it is dismissed: a line a person closes the window on has
                        // still been said, and saying it again on every launch is what "once" rules out.
                        save_flag(&format!("devices_told-{me}"), true);
                    }
                }
            }
            Msg::DismissDeviceNotice => self.device_notice = None,
            Msg::DismissQueueNotice => self.queue_notice = None,
            Msg::Blocked(Ok(v)) => {
                self.blocked = v;
                self.blocked_known = true;
                self.blocked_ask_error = None;
            }
            Msg::Blocked(Err(e)) => {
                eprintln!("blocked(): {e}");
                self.blocked_ask_error = Some(blocked_list_refusal(&e));
            }
            Msg::BlockedRetry => {
                self.blocked_ask_error = None;
                return self.blocked_task();
            }
            Msg::PrivacyGot(Ok(v)) => {
                self.privacy = v;
                self.privacy_known = true;
                self.privacy_ask_error = None;
            }
            Msg::PrivacyGot(Err(e)) => {
                // The switches keep showing what this device will do. They are not drawn as the account's, because this
                // ask did not get an answer: a start with no server used to show every switch on.
                eprintln!("settings_get(): {e}");
                self.privacy_ask_error = Some(format!("could not ask the server which settings this account has: {}", plain_reason(&e)));
            }
            Msg::PrivacyRetry => {
                self.privacy_ask_error = None;
                self.privacy_known = false;
                return self.privacy_task();
            }
            Msg::AppearanceSet(r) => {
                self.appearance_error = match r {
                    Ok(()) => None,
                    Err(e) => {
                        eprintln!("appearance_set: {e}");
                        Some(format!("this change is on this device only: {}", plain_reason(&e)))
                    }
                };
            }
            Msg::PrivacySet(before, r) => {
                // A switch that failed was left showing a value the server never took, and the only word about it was a
                // notice that closes itself. The switches go back to what the account still has, and the reason stays
                // where they are.
                let (shown, why) = privacy_settled(self.privacy, before, &r);
                self.privacy = shown;
                self.privacy_error = why;
            }
            Msg::SetPrivacy(which, on) => {
                let (mut a, mut b, mut c) = self.privacy;
                match which {
                    0 => a = on,
                    1 => b = on,
                    _ => c = on,
                }
                let before = self.privacy;
                self.privacy = (a, b, c);
                self.privacy_error = None;
                let core = self.core.clone();
                return Task::perform(async move { core.settings_set(a, b, c).await }, move |r| Msg::PrivacySet(before, r));
            }
            Msg::RevokeDevice(id) => {
                let core = self.core.clone();
                // One after the other, not both at once: the reload used to race the revoke, so the list could come back
                // before the server had answered and show a device that was already gone - or keep one it had refused to
                // revoke, with the reason in a notice that closes.
                return Task::perform(async move {
                    let r = core.revoke_device(id).await;
                    let list = if r.is_ok() { Some(core.devices().await) } else { None };
                    (r, list)
                }, |(r, list)| Msg::DeviceRevoked(r, list));
            }
            Msg::DeviceRevoked(r, list) => {
                self.device_action_error = None;
                match r {
                    Ok(()) => {
                        if let Some(Ok(v)) = list {
                            self.devices = v;
                            self.devices_known = true;
                            self.devices_ask_error = None;
                        } else {
                            return self.devices_task();
                        }
                    }
                    Err(e) => {
                        eprintln!("revoke_device(): {e}");
                        self.device_action_error = Some(format!("that device was not revoked: {}", plain_reason(&e)));
                    }
                }
            }
            Msg::RevokeOthers => {
                let core = self.core.clone();
                return Task::perform(async move { core.revoke_other_devices().await.map(|_| ()) }, Msg::OthersRevoked);
            }
            Msg::OthersRevoked(r) => {
                self.device_action_error = None;
                match r {
                    Ok(()) => return self.devices_task(),
                    Err(e) => {
                        eprintln!("revoke_other_devices(): {e}");
                        self.device_action_error = Some(format!("the other devices were not revoked: {}", plain_reason(&e)));
                    }
                }
            }
            Msg::ShowArchived(on) => self.show_archived = on,
            Msg::Tick => {
                if self.signed_in && notice_expires(self.notice_sticky, self.notice_since.map(|t| t.elapsed())) {
                    self.notice = None;
                    self.notice_since = None;
                }
                if self.copied.as_ref().is_some_and(|(_, t)| t.elapsed() > COPIED_TTL) {
                    self.copied = None;
                }
                self.typing.retain(|(_, _, t)| t.elapsed() < TYPING_TTL);
                self.hl.settle();
                self.panel.settle();
                if self.jumping {
                    let y = self.jump.value();
                    self.jumping = self.jump.running();
                    self.jump.settle();
                    return iced::widget::operation::scroll_to(MSG_LIST, scrollable::AbsoluteOffset { x: None, y: Some(y) });
                }
            }
            Msg::Link(l) => {
                if l.starts_with("http") {
                    kokogram_platform::open::url(&l);
                }
            }
            Msg::ToggleChats => {
                self.chan_open = !self.chan_open;
                self.panel.go(if self.chan_open { 1.0 } else { 0.0 });
                self.save_panels();
            }
            Msg::GripDown => self.drag = true,
            Msg::GripMove(pt) => {
                if self.drag {
                    self.chan_w = (pt.x - GRIP_W / 2.0).clamp(PANEL_MIN, PANEL_MAX);
                }
            }
            Msg::GripUp => {
                if std::mem::take(&mut self.drag) {
                    self.save_panels();
                }
            }
            Msg::GripCollapse => {
                self.drag = false;
                self.chan_open = false;
                self.panel.go(0.0);
                self.save_panels();
            }
        }
        Task::none()
    }

    fn on_event(&mut self, ev: Event) -> Task<Msg> {
        match ev {
            // A toast leaves when its time is up, when the user dismisses it, or on Esc.
            // It never leaves because the socket reconnected behind the user's back: the
            // connection event fires on every reconnect, and clearing here erased the
            // refusal notice before a single frame could draw it.
            Event::Connected => self.online = true,
            Event::Disconnected => self.online = false,
            Event::SignedOut { reason } => {
                self.signed_in = false;
                self.state = None;
                self.current = None;
                self.msgs.clear();
                self.pane = Pane::Chats;
                self.phrase = None;
                self.phrase_pending = false;
                self.phrase_shown = false;
                self.notice = Some(reason);
            }
            Event::StateChanged => {
                self.state = self.core.state();
                self.avatars.borrow_mut().clear();
                // A chat archived or deleted elsewhere closes here too.
                if let (Some(cur), Some(st)) = (self.current, &self.state) {
                    if !st.chats.iter().any(|c| c.id == cur) {
                        self.current = None;
                        self.msgs.clear();
                        self.reply = None;
                        self.editing = None;
                    }
                }
                return Task::batch([self.first_chat(), self.sync_pull()]);
            }
            Event::MessagesChanged { chat_id } => {
                self.pics.borrow_mut().clear();
                if chat_id == 0 || Some(chat_id) == self.current {
                    self.refresh_msgs();
                }
                // An open search re-runs against what the store holds now: results are a present-tense answer, and
                // a list kept from when the question was typed can outlive the message it points at.
                if self.dialog == Some(Dialog::Search) && !self.dialog_text.trim().is_empty() {
                    self.results = self.core.search(&self.dialog_text, None, 30);
                }
            }
            Event::Notify { chat_id, message_id, author, content, .. } => {
                if self.notify {
                    let (title, body) = kokogram_platform::notify::text(&author, &content, self.hide_text);
                    // The request is the half that can be checked on a machine with no notification daemon: what
                    // would be shown, and for which message. Written before the notifier is asked, so a log shows
                    // the app asked even when nothing can appear on screen.
                    eprintln!("notification: chat={chat_id} message={message_id} title={title:?} body={body:?}");
                    kokogram_platform::notify::show(&title, &body);
                }
            }
            Event::OutboxChanged { chat_id } => {
                // A queued delete says so from the moment it is queued until the queue drains: both ends arrive here.
                if chat_id == 0 || Some(chat_id) == self.current {
                    self.refresh_pending_deletes();
                }
            }
            Event::ChatRead { .. } => {}
            Event::Receipt { chat_id } => {
                if Some(chat_id) == self.current {
                    self.peer_read = self.core.peer_read(chat_id);
                }
            }
            Event::Typing { chat_id, username } => {
                self.typing.retain(|(c, u, _)| !(*c == chat_id && *u == username));
                self.typing.push((chat_id, username, Instant::now()));
            }
            // The views read `Core::user_online` on every draw, so the event only has to trigger one.
            Event::PresenceChanged => {}
            Event::SendFailed { client_id, message, .. } => {
                // The words of a message the server refused are in its row in the chat, and the retry is on that row, so
                // the field is left alone. Two live copies of one unsent message disagree the moment either is edited,
                // and a stray Enter then sends the same message twice. The field gets the reason, where the typing is,
                // and it stays until it is dismissed: a failure that closes itself leaves a person with no word about why.
                self.notice = Some(format!("Message not sent: {message}"));
                self.notice_since = Some(Instant::now());
                self.notice_sticky = true;
                self.send_failure_notice = Some(client_id);
            }
            Event::KeyChanged { username } => self.notice = Some(format!("{username}'s safety number changed. Nothing is sent to them until you check it.")),
            Event::DecryptFailed { username } => self.notice = Some(format!("A message from {username} could not be decrypted and was dropped.")),
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Msg> {
        let mut subs = vec![iced::window::close_requests().map(Msg::CloseRequested), iced::window::resize_events().map(|(_, s)| Msg::Resized(s)), Subscription::run_with(CoreKey(self.core.clone()), core_events).map(Msg::Core)];
        #[cfg(any(windows, target_os = "macos"))]
        if self.tray_on {
            subs.push(Subscription::run(crate::tray::events).map(Msg::Tray));
        }
        #[cfg(target_os = "linux")]
        subs.push(Subscription::run(crate::tray::events).map(Msg::Tray));
        if self.updates && update::current().is_some() {
            subs.push(iced::time::every(Duration::from_secs(24 * 60 * 60)).map(|_| Msg::UpdateCheck));
        }
        if !self.typing.is_empty() || (self.notice.is_some() && self.signed_in) || self.copied.is_some() {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Msg::Tick));
        }
        // Frame ticks exist only while the highlight is moving. At rest nothing wakes the UI.
        if self.hl.running() || self.jumping || self.panel.running() {
            subs.push(iced::time::every(Duration::from_millis(16)).map(|_| Msg::Tick));
        }
        // listen_with sees every event, including Escape pressed while a text input has focus (which captures it).
        subs.push(iced::event::listen_with(|ev, _status, _window| match ev {
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                POINTER[0].store(position.x.to_bits(), std::sync::atomic::Ordering::Relaxed);
                POINTER[1].store(position.y.to_bits(), std::sync::atomic::Ordering::Relaxed);
                None
            }
            iced::Event::Window(iced::window::Event::Focused) => Some(Msg::Focus(true)),
            iced::Event::Window(iced::window::Event::Unfocused) => Some(Msg::Focus(false)),
            iced::Event::Window(iced::window::Event::FileDropped(path)) => Some(Msg::Picture(path)),
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), .. }) => Some(Msg::Escape),
            // Ctrl+K search, Ctrl+N new chat, Ctrl+, settings, Alt+Up / Alt+Down previous and next chat.
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                use iced::keyboard::{key::Named, Key};
                match key.as_ref() {
                    Key::Character("k") if modifiers.command() => Some(Msg::OpenDialog(Dialog::Search)),
                    Key::Character("n") if modifiers.command() => Some(Msg::OpenDialog(Dialog::NewChat)),
                    Key::Character(",") if modifiers.command() => Some(Msg::OpenDialog(Dialog::Settings)),
                    Key::Named(Named::Tab) => Some(Msg::MentionTab),
                    Key::Named(Named::ArrowUp) if modifiers.alt() => Some(Msg::CycleChat(-1)),
                    Key::Named(Named::ArrowDown) if modifiers.alt() => Some(Msg::CycleChat(1)),
                    _ => None,
                }
            }
            _ => None,
        }));
        Subscription::batch(subs)
    }
}

/// Last pointer position, written by the event filter so tracking it never wakes the UI.
static POINTER: [std::sync::atomic::AtomicU32; 2] = [std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0)];

fn pointer() -> Point {
    use std::sync::atomic::Ordering::Relaxed;
    Point::new(f32::from_bits(POINTER[0].load(Relaxed)), f32::from_bits(POINTER[1].load(Relaxed)))
}

/// Forwards core events into iced. A lagging receiver only means a burst; the UI re-reads the cache.
fn core_events(key: &CoreKey) -> impl iced::futures::Stream<Item = Event> {
    let mut rx = key.0.subscribe();
    // The core may have connected before this subscription started; a missed Connected would leave the offline marker up.
    let already_online = key.0.is_online();
    iced::stream::channel(64, async move |mut out: iced::futures::channel::mpsc::Sender<Event>| {
        use iced::futures::SinkExt;
        if already_online {
            let _ = out.send(Event::Connected).await;
        }
        loop {
            match rx.recv().await {
                Ok(e) => {
                    if out.send(e).await.is_err() {
                        return;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    let _ = out.send(Event::MessagesChanged { chat_id: 0 }).await;
                    let _ = out.send(Event::StateChanged).await;
                }
                Err(_) => return,
            }
        }
    })
}

// ---------------------------------------------------------------- views

fn flat(c: Color) -> Option<Background> {
    Some(Background::Color(c))
}

fn fill(c: Color) -> container::Style {
    container::Style { background: flat(c), ..Default::default() }
}

fn lighten(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// One button look for the whole app: no border, fill on hover, radius from the tokens.
fn btn_style(p: &'static Palette, selected: bool, accent: bool, radius: f32, st: button::Status) -> button::Style {
    let hover = matches!(st, button::Status::Hovered | button::Status::Pressed);
    let (bgc, tc) = if accent {
        (Some(if hover { mix(p.accent, p.ink, 0.9) } else { p.accent }), p.on_accent)
    } else if selected || hover {
        (Some(if selected { p.highlight } else { p.surface2 }), p.ink)
    } else {
        (None, p.ink2)
    };
    button::Style { background: bgc.map(Background::Color), text_color: tc, border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() }
}

fn field_style(p: &'static Palette, st: text_input::Status) -> text_input::Style {
    let focused = matches!(st, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(p.surface2),
        border: Border { radius: r_md().into(), width: if focused { 2.0 } else { 0.0 }, color: p.accent },
        icon: p.ink2,
        placeholder: p.ink3,
        value: p.ink,
        selection: lighten(p.accent, 0.35),
    }
}

fn bare_field_style(p: &'static Palette, _st: text_input::Status) -> text_input::Style {
    text_input::Style { background: Background::Color(Color::TRANSPARENT), border: Border { radius: r_md().into(), width: 0.0, color: Color::TRANSPARENT }, icon: p.ink2, placeholder: p.ink3, value: p.ink, selection: lighten(p.accent, 0.35) }
}

impl App {
    /// Icon-only button with a tooltip that doubles as its label.
    fn ibtn<'a>(&self, glyph: &'static [u8], tip: &'static str, on: Option<Msg>) -> Element<'a, Msg> {
        self.ibtn_at(glyph, tip, on, tooltip::Position::Bottom)
    }

    fn ibtn_at<'a>(&self, glyph: &'static [u8], tip: &'static str, on: Option<Msg>, pos: tooltip::Position) -> Element<'a, Msg> {
        let p = self.pal();
        let side = if self.touch() { SIZE_TOUCH } else { 32.0 };
        let b = button(container(icon(glyph, SIZE_ICON, p.ink2)).center(Fill)).on_press_maybe(on).width(side).height(side).padding(0).style(move |_, s| btn_style(p, false, false, r_md(), s));
        self.tip_at(b.into(), tip, pos)
    }

    fn pbtn<'a>(&self, glyph: &'static [u8], tip: &'static str, on: Option<Msg>) -> Element<'a, Msg> {
        let p = self.pal();
        let side = if self.touch() { SIZE_TOUCH } else { 36.0 };
        let b = button(container(icon(glyph, SIZE_ICON, p.on_accent)).center(Fill)).on_press_maybe(on).width(side).height(side).padding(0).style(move |_, s| btn_style(p, false, true, r_md(), s));
        self.tip(b.into(), tip)
    }

    fn tip<'a>(&self, content: Element<'a, Msg>, tip: impl ToString) -> Element<'a, Msg> {
        self.tip_at(content, tip, tooltip::Position::Bottom)
    }

    /// Tooltip in the theme's own colors.
    fn tip_at<'a>(&self, content: Element<'a, Msg>, tip: impl ToString, pos: tooltip::Position) -> Element<'a, Msg> {
        // A dialog covers the control a tooltip names, so a label left over from a hover would float over the dialog
        // pointing at something nobody can reach. Nothing gets a tooltip while a dialog is up.
        if self.dialog.is_some() {
            return content;
        }
        let p = self.pal();
        tooltip(content, text(tip.to_string()).size(TEXT_SM).color(p.ink), pos)
            .gap(6)
            .padding(6)
            .style(move |_| container::Style {
                background: flat(p.surface2),
                border: Border { radius: r_sm().into(), width: 1.0, color: p.line },
                shadow: iced::Shadow { color: Color { a: 0.35, ..Color::BLACK }, offset: iced::Vector::new(0.0, 2.0), blur_radius: 8.0 },
                ..Default::default()
            })
            .into()
    }

    fn view(&self) -> Element<'_, Msg> {
        let p = self.pal();
        // A saved session whose state has not loaded yet. Showing the sign-in form here would be wrong.
        if self.signed_in && self.state.is_none() {
            let splash = column![text("kokogram").size(TEXT_XL).color(p.ink), text("restoring your session").size(TEXT_SM).color(p.ink3)].spacing(SPACE_2).align_x(iced::Center);
            return container(splash).width(Fill).height(Fill).align_x(iced::Center).align_y(iced::alignment::Vertical::Center).style(move |_| fill(p.bg)).into();
        }
        if !self.signed_in || self.state.is_none() {
            return container(self.view_login()).width(Fill).height(Fill).style(move |_| fill(p.bg)).into();
        }
        let base: Element<Msg> = if self.phrase_pending {
            container(self.view_phrase()).width(Fill).height(Fill).style(move |_| fill(p.bg)).into()
        } else {
            container(self.view_main()).width(Fill).height(Fill).style(move |_| fill(p.bg)).into()
        };
        let mut layers: Vec<Element<Msg>> = vec![base];
        let mut notice_layer: Option<Element<Msg>> = None;
        if let Some(n) = &self.notice {
            let toast = container(
                row![icon(ALERT, SIZE_ICON, p.bg), text(n.clone()).size(TEXT_BASE).color(p.bg), button(icon(CLOSE, SIZE_ICON, p.bg)).on_press(Msg::DismissNotice).padding(4).style(move |_, st| button::Style { background: matches!(st, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(Color { a: 0.18, ..p.bg })), border: Border { radius: r_sm().into(), ..Default::default() }, ..Default::default() })]
                    .spacing(SPACE_3)
                    .align_y(iced::Center),
            )
            .padding([SPACE_2, SPACE_3])
            .style(move |_| container::Style { background: flat(p.danger), border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() });
            let lift = if self.composer_shown() { COMPOSER_CLEAR } else { 0.0 };
            // A card covers the middle of the window, so a notice drawn behind it is a notice half read. With a dialog
            // open the notice goes into the strip beside the card and is capped to the width of that strip, so the
            // sentence wraps instead of running under the card.
            let open = self.dialog.is_some();
            let (ax, ay) = if open {
                (iced::alignment::Horizontal::Left, iced::alignment::Vertical::Top)
            } else {
                (iced::alignment::Horizontal::Center, iced::alignment::Vertical::Bottom)
            };
            let toast: Element<Msg> = if open { container(toast).max_width(300.0).into() } else { toast.into() };
            // Drawn last, so a card cannot cover it at all: the same overlay already sits over the whole window without
            // taking clicks away from what is under it.
            notice_layer = Some(container(toast).width(Fill).height(Fill).align_x(ax).align_y(ay).padding(iced::Padding { top: SPACE_4, right: SPACE_4, bottom: SPACE_4 + lift, left: SPACE_4 }).into());
        }
        if let Some((what, _)) = &self.copied {
            let toast = container(
                row![icon(CHECK, SIZE_ICON, p.bg), text(what.clone()).size(TEXT_BASE).color(p.bg), button(icon(CLOSE, SIZE_ICON, p.bg)).on_press(Msg::DismissCopied).padding(4).style(move |_, st| button::Style { background: matches!(st, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(Color { a: 0.18, ..p.bg })), border: Border { radius: r_sm().into(), ..Default::default() }, ..Default::default() })]
                    .spacing(SPACE_3)
                    .align_y(iced::Center),
            )
            .padding([SPACE_2, SPACE_3])
            .style(move |_| container::Style { background: flat(p.ink), border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() });
            layers.push(container(toast).width(Fill).height(Fill).align_x(iced::alignment::Horizontal::Left).align_y(iced::alignment::Vertical::Top).padding(SPACE_4).into());
        }
        if let Some(id) = self.msg_menu {
            layers.push(self.view_msg_menu(id));
        }
        if let Some(d) = &self.dialog {
            layers.push(self.view_dialog(d));
        }
        if let Some(l) = notice_layer {
            layers.push(l);
        }
        stack(layers).into()
    }

    fn view_login(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let field = |ph: &'static str, v: &str, f: fn(String) -> Msg| text_input(ph, v).on_input(f).on_submit(Msg::Submit).padding(12).size(TEXT_MD).style(move |_, s| field_style(p, s));
        let label = if self.recovering { "recover account" } else if self.registering { "create account" } else { "sign in" };
        let mut form = column![
            row![icon(DM, 24.0, p.accent), text("kokogram").size(TEXT_XL).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center),
            text("from \"coucou\", a friendly French hello").size(TEXT_SM).color(p.ink2),
            text(label).size(TEXT_BASE).color(p.ink2),
            field("server address", &self.server_in, Msg::ServerIn),
            field("username", &self.user_in, Msg::UserIn),
        ]
        .spacing(SPACE_3)
        .max_width(360);
        if self.recovering {
            form = form.push(field("recovery phrase, 12 words", &self.phrase_in, Msg::PhraseIn));
        }
        form = form.push(
            text_input(if self.recovering { "new password" } else { "password" }, &self.pass_in).on_input(Msg::PassIn).on_submit(Msg::Submit).secure(true).padding(12).size(TEXT_MD).style(move |_, s| field_style(p, s)),
        );
        if self.registering || self.recovering {
            form = form.push(text(format!("{}-{} characters: a-z 0-9 _ . -   password {}+", kokogram_core::USERNAME_MIN, kokogram_core::USERNAME_MAX, kokogram_core::PASSWORD_MIN)).size(TEXT_XS).color(p.ink2));
        }
        if let Some(n) = &self.notice {
            form = form.push(text(n.clone()).size(TEXT_SM).color(p.danger));
        }
        let go = if self.busy { "please wait" } else { label };
        let primary = button(container(row![icon(JOIN, SIZE_ICON, p.on_accent), text(go).size(TEXT_MD)].spacing(SPACE_2).align_y(iced::Center)).center(Fill))
            .on_press_maybe((!self.busy).then_some(Msg::Submit))
            .padding([0.0, SPACE_4])
            .height(SIZE_TOUCH)
            .width(Fill)
            .style(move |_, s| btn_style(p, false, true, r_md(), s));
        let (q, act) = if self.registering || self.recovering { ("have an account?", "sign in") } else { ("new here?", "create an account") };
        let toggle = button(container(row![text(q).size(TEXT_SM).color(p.ink2), text(act).size(TEXT_SM).color(p.accent)].spacing(SPACE_1)).center_x(Fill))
            .on_press(if self.recovering { Msg::ToggleRecover } else { Msg::ToggleRegister })
            .width(Fill)
            .padding([SPACE_2, 0.0])
            .style(move |_, st| btn_style(p, false, false, r_md(), st));
        form = form.push(primary).push(toggle);
        if !self.registering {
            let (q, act) = if self.recovering { ("remembered it?", "sign in") } else { ("forgot your password?", "use your recovery phrase") };
            form = form.push(
                button(container(row![text(q).size(TEXT_SM).color(p.ink2), text(act).size(TEXT_SM).color(p.accent)].spacing(SPACE_1)).center_x(Fill))
                    .on_press(Msg::ToggleRecover)
                    .width(Fill)
                    .padding([SPACE_2, 0.0])
                    .style(move |_, st| btn_style(p, false, false, r_md(), st)),
            );
        }
        container(form).center(Fill).padding(SPACE_4).into()
    }

    /// The recovery phrase right after signup: numbered words, a copy button, and a saved-it gate before the app opens.
    fn view_phrase(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phrase = self.phrase.clone().unwrap_or_default();
        let words: Vec<String> = phrase.split_whitespace().map(str::to_string).collect();
        let mut grid = Column::new().spacing(SPACE_2);
        for (ri, chunk) in words.chunks(3).enumerate() {
            let mut r = Row::new().spacing(SPACE_2);
            for (ci, w) in chunk.iter().enumerate() {
                let n = ri * 3 + ci + 1;
                r = r.push(container(text(format!("{n}. {w}")).size(TEXT_BASE).color(p.ink)).padding([SPACE_2, SPACE_3]).width(Fill).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() }));
            }
            grid = grid.push(r);
        }
        let copy = button(row![icon(COPY, SIZE_ICON, p.ink), text("copy").size(TEXT_BASE).color(p.ink)].spacing(SPACE_2).align_y(iced::Center))
            .on_press(Msg::Copy(phrase, "Recovery phrase copied"))
            .padding([8.0, 12.0])
            .style(move |_, s| btn_style(p, false, false, r_md(), s));
        let saved = checkbox(self.phrase_saved).label("I saved my recovery phrase").on_toggle(Msg::PhraseSaved).text_size(TEXT_BASE);
        let go = button(container(text("continue").size(TEXT_MD).color(if self.phrase_saved { p.on_accent } else { p.ink3 })).center_x(Fill))
            .on_press_maybe((self.phrase_saved && !words.is_empty()).then_some(Msg::PhraseContinue))
            .padding([0.0, SPACE_4])
            .height(SIZE_TOUCH)
            .width(Fill)
            .style(move |_, s| btn_style(p, false, self.phrase_saved, r_md(), s));
        let form = column![
            row![icon(LOCK, 24.0, p.accent), text("save your recovery phrase").size(TEXT_LG).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center),
            text("If you forget your password, these 12 words get you back into your account. Nobody else can do that, and the server cannot show them to you again. Keep them somewhere safe and private.").size(TEXT_SM).color(p.ink2),
            grid,
            row![copy, space().width(Fill)].align_y(iced::Center),
            text("It restores access only. Your messages and keys stay on your devices, so a phone you lose takes its history with it.").size(TEXT_XS).color(p.ink3),
            saved,
            go,
        ]
        .spacing(SPACE_3)
        .max_width(460);
        container(form).center(Fill).padding(SPACE_4).into()
    }

    /// A small dot: green when they are here, a warning when it is this app that has no socket. Nothing is drawn in the
    /// case where nothing is known - see `presence`.
    fn presence_dot<'a>(&self, presence: Presence) -> Element<'a, Msg> {
        let p = self.pal();
        let col = match presence {
            Presence::Here => p.ok,
            Presence::YouOffline => p.warn,
        };
        container(space()).width(8).height(8).style(move |_| container::Style { background: flat(col), border: Border { radius: 4.0.into(), ..Default::default() }, ..Default::default() }).into()
    }

    /// The chat list: note to self first, then dms. Selection highlight slides behind the rows.
    fn chat_list(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phone = self.touch();
        let h = self.row_h();
        let me = self.me();
        let mut head = row![container(text("chats").size(TEXT_MD).font(MEDIUM).color(p.ink)).padding([SPACE_1, SPACE_3]).width(Fill)].align_y(iced::Center);
        head = head.push(self.ibtn(PLUS, "new chat", Some(Msg::OpenDialog(Dialog::NewChat))));
        let mut rows = Column::new().spacing(0);
        for c in self.visible_chats() {
            let sel = self.current == Some(c.id);
            let unread = self.core.unread(c.id);
            let tint = if sel || unread > 0 { p.ink } else { p.ink2 };
            let label = if c.kind == ChatKind::SelfChat {
                format!("{} (you)", c.peer)
            } else if c.kind == ChatKind::Dm {
                self.display(&c.peer)
            } else {
                c.peer.clone()
            };
            let glyph = match c.kind {
                ChatKind::SelfChat => LOCK,
                ChatKind::Group => MEMBERS,
                ChatKind::Dm => DM,
            };
            let last = self.core.cached(c.id, None, 1).into_iter().next();
            let preview = last
                .as_ref()
                .map(|m| {
                    if m.deleted {
                        // The list and the row have to say the same thing. A delete still in the outbox has not reached
                        // the other devices, and a preview that says the message is gone claims more than the row does.
                        if self.core.pending_deletes(c.id).iter().any(|p| p == &m.client_id) { "message deleted, still going out".to_string() } else { "message deleted".to_string() }
                    } else {
                        m.content.lines().next().unwrap_or_default().chars().take(64).collect()
                    }
                })
                .unwrap_or_default();
            // A picture says more in a 32 pixel square than the word for it does, so the row shows the picture itself.
            let thumb = last.as_ref().filter(|m| !m.deleted).and_then(|m| self.picture_of(m.id));
            let mut copy = column![text(label).size(TEXT_BASE).color(tint).font(if unread > 0 { MEDIUM } else { FAMILY }).wrapping(text::Wrapping::None)].spacing(1);
            // The picture is right there; the word for it adds nothing. A caption still shows.
            let preview = if thumb.is_some() && preview == "[image]" { String::new() } else { preview };
            if !preview.is_empty() {
                copy = copy.push(text(preview).size(TEXT_XS).color(p.ink3).wrapping(text::Wrapping::None));
            }
            // The row leads with the person's picture when there is one, and with the chat-type icon when there is
            // not - and for a group the icon stays, because it is the only thing in the row that says it is a group.
            // A person's face is content, and the browser has drawn it this way all along.
            let face = if c.kind == ChatKind::Dm { self.avatar_of(&c.peer) } else { None };
            let lead: Element<Msg> = match face {
                Some(h) => iced::widget::image(h).width(AVATAR_PX).height(AVATAR_PX).border_radius(AVATAR_PX / 2.0).content_fit(iced::ContentFit::Cover).into(),
                None => icon(glyph, SIZE_ICON, tint).into(),
            };
            let mut r = row![lead, copy.width(Fill)].spacing(SPACE_2).height(Fill).align_y(iced::Center);
            // A picture in the last message keeps its 32 pixel square, now at the end of the row where the browser
            // puts it, so the face and the picture it sent do not compete for the same corner.
            if let Some(h) = thumb {
                r = r.push(iced::widget::image(h).width(32).height(32).content_fit(iced::ContentFit::Cover).border_radius(6.0));
            }
            if c.kind == ChatKind::Dm {
                if let Some(pd) = presence(self.online, true, self.core.user_online(&c.peer)) {
                    r = r.push(self.presence_dot(pd));
                }
            }
            if c.pinned {
                r = r.push(icon(PIN, 14.0, p.ink3));
            }
            if c.muted {
                r = r.push(icon(MUTE, 14.0, p.ink3));
            }
            if let Some((count, quiet)) = unread_badge(unread, c.muted) {
                let (badge_bg, badge_ink) = if quiet { (p.surface2, p.ink2) } else { (p.mention, p.bg) };
                r = r.push(container(text(count).size(TEXT_XS).color(badge_ink)).padding([0.0, 5.0]).style(move |_| container::Style { background: flat(badge_bg), border: Border { radius: 9.0.into(), ..Default::default() }, ..Default::default() }));
            }
            rows = rows.push(button(r).on_press(Msg::Open(c.id)).width(Fill).height(h).padding([0.0, SPACE_3]).style(move |_, s| {
                let mut st = btn_style(p, false, false, r_row(), s);
                if sel {
                    st.background = None;
                }
                st
            }));
        }
        if self.state.as_ref().is_some_and(|st| st.chats.iter().any(|c| c.archived)) {
            let label = if self.show_archived { "hide archived" } else { "show archived" };
            rows = rows.push(space().height(SPACE_2)).push(button(row![icon(BACK, SIZE_ICON, p.ink2), text(label).size(TEXT_BASE).color(p.ink2)].spacing(SPACE_2).height(Fill).align_y(iced::Center)).on_press(Msg::ShowArchived(!self.show_archived)).width(Fill).height(h).padding([0.0, SPACE_3]).style(move |_, s| btn_style(p, false, false, r_row(), s)));
        }
        let list: Element<Msg> = match self.hl_index() {
            // The rows are the base layer: a stack takes its size from its first child, so a highlight base would clip every row below it.
            Some(_) => stack![rows, column![space().height(self.hl.value()), container(space()).width(Fill).height(h).style(move |_| container::Style { background: flat(Color { a: 0.45, ..p.highlight }), border: Border { radius: r_row().into(), ..Default::default() }, ..Default::default() })]].into(),
            None => rows.into(),
        };
        let mut profile = row![].spacing(SPACE_2).align_y(iced::Center);
        if let Some(a) = self.avatar_chip(&me) {
            profile = profile.push(a);
        }
        profile = profile.push(text(me.clone()).size(TEXT_SM).color(user_color(p, &me)).wrapping(text::Wrapping::None));
        let foot = row![profile.width(Fill), self.conn_pill(), self.ibtn_at(SETTINGS, "settings", Some(Msg::OpenDialog(Dialog::Settings)), tooltip::Position::Top), self.ibtn_at(LOGOUT, "sign out", Some(Msg::SignOut), tooltip::Position::Top)].align_y(iced::Center).padding([SPACE_2, SPACE_3]);
        let w: Length = if phone { Fill } else { self.panel_w().into() };
        let mut pane = column![container(head).padding([SPACE_1, SPACE_2])];
        if let Some(line) = self.device_notice {
            pane = pane.push(self.device_notice_row(line, Msg::DismissDeviceNotice));
        }
        if let Some(line) = self.queue_notice {
            pane = pane.push(self.device_notice_row(line, Msg::DismissQueueNotice));
        }
        pane = pane.push(scrollable(container(list).padding([0.0, SPACE_2])).height(Fill)).push(foot);
        container(pane).width(w).height(Fill).style(move |_| fill(p.surface)).into()
    }

    /// The new-device line and the unsealed-queue line: said once above the chats, and dismissible. Each carries the
    /// message that closes it, so closing one never closes the other.
    fn device_notice_row(&self, line: &'static str, dismiss: Msg) -> Element<'_, Msg> {
        let p = self.pal();
        container(
            row![
                text(line).size(TEXT_XS).color(p.ink).width(Fill),
                button(icon(CLOSE, SIZE_ICON, p.ink3))
                    .on_press(dismiss)
                    .padding(4)
                    .style(move |_, st| button::Style {
                        background: matches!(st, button::Status::Hovered | button::Status::Pressed)
                            .then(|| Background::Color(Color { a: 0.12, ..p.ink })),
                        border: Border { radius: r_sm().into(), ..Default::default() },
                        ..Default::default()
                    }),
            ]
            .spacing(SPACE_2)
            .align_y(iced::Center),
        )
        .padding([SPACE_2, SPACE_3])
        .style(move |_| container::Style {
            background: flat(p.surface2),
            border: Border { radius: r_md().into(), ..Default::default() },
            ..Default::default()
        })
        .into()
    }

    fn conn_pill(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let tint = if self.online { p.ok } else { p.warn };
        let c = container(iced::widget::Space::new()).width(10).height(10).style(move |_| container::Style { background: flat(tint), border: Border { radius: 5.0.into(), ..Default::default() }, ..Default::default() });
        let c = container(c).padding(SPACE_2);
        self.tip_at(c.into(), if self.online { "online" } else { "offline, messages send when you are back" }, tooltip::Position::Top)
    }

    /// True for the newest message of mine that the other person has read: that row carries the marker.
    fn read_here(&self, id: i64) -> bool {
        let Some(up) = self.peer_read else { return false };
        let me = self.me();
        self.msgs.iter().filter(|m| m.author == me && m.id <= up).map(|m| m.id).max() == Some(id)
    }

    fn message_row<'a>(&'a self, m: &'a Message) -> Element<'a, Msg> {
        let p = self.pal();
        let me = self.me();
        let mine = m.author == me;
        let phone = self.touch();
        let ucol = user_color(p, &m.author);
        let body_text: Element<Msg> = if m.deleted {
            // The other devices still show the message until the delete reaches them, so a delete still in the
            // outbox says so. Same words as the web client.
            let mut t = row![text("message deleted").size(TEXT_BASE).color(p.ink3)];
            if self.pending_deletes.iter().any(|c| c == &m.client_id) {
                t = t.push(text("still going out").size(TEXT_XS).color(p.ink2));
            }
            t.spacing(SPACE_2).align_y(iced::Center).into()
        } else {
            let picture = self.picture_of(m.id);
            let mut t = row![];
            if !(picture.is_some() && m.content == "[image]") {
                let mention = self.current.and_then(|id| self.chat(id)).filter(|c| c.kind == ChatKind::Group).map(|_| me.as_str());
                t = t.push(self.message_body(&m.content, mention));
            }
            if m.edited.is_some() {
                t = t.push(container(text("edited").size(TEXT_XS).color(p.ink2)).padding([0.0, 6.0]).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }));
            }
            if self.read_here(m.id) {
                t = t.push(container(text("read").size(TEXT_XS).color(p.ink2)).padding([0.0, 6.0]).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }));
            }
            let t: Element<Msg> = t.spacing(SPACE_2).align_y(iced::Center).width(Fill).into();
            match picture {
                Some(h) => {
                    let image = button(iced::widget::image(h).width(Length::Shrink).height(Length::Shrink).content_fit(iced::ContentFit::ScaleDown).border_radius(r_sm()))
                        .on_press(Msg::OpenImage(m.id))
                        .padding(0)
                        .style(move |_, st| btn_style(p, false, false, r_sm(), st));
                    column![t, image].spacing(SPACE_1).into()
                }
                None => t,
            }
        };
        let gutter_time = text(hhmm(m.created)).size(TEXT_XS).color(p.ink3);
        let who = row![].spacing(SPACE_1).align_y(iced::Center);
        let who = who.push(text(m.author.clone()).size(TEXT_BASE).font(MEDIUM).color(ucol).wrapping(text::Wrapping::None));
        let gutter_user: Element<Msg> = container(who).clip(true).align_x(iced::alignment::Horizontal::Right).width(Fill).into();
        let line: Element<Msg> = if phone {
            let mut c = Column::new().spacing(0);
            let head = row![].spacing(SPACE_1).align_y(iced::Center);
            c = c.push(row![head.push(text(m.author.clone()).size(TEXT_BASE).font(MEDIUM).color(ucol)), gutter_time].spacing(SPACE_2).align_y(iced::Center));
            c.push(body_text).into()
        } else {
            row![container(gutter_time).width(TIME_W), container(gutter_user).width(self.who_w()), body_text].spacing(SPACE_2).align_y(iced::Top).into()
        };
        let mut body = Column::new().spacing(2);
        // A tombstone is bare: what the deleted message was answering is a fact about the message somebody asked to
        // stop existing. The web has always drawn it that way; the other three now do too.
        if !m.deleted {
            if let Some(r) = m.reply_to.and_then(|id| self.msgs.iter().find(|x| x.id == id)) {
                let one: String = r.content.lines().next().unwrap_or("").to_string();
                let snip: String = if one.chars().count() > 70 { format!("{}…", one.chars().take(70).collect::<String>()) } else { one };
                let ac = user_color(p, &r.author);
                let q = row![text(r.author.clone()).size(TEXT_SM).color(ac), text(snip).size(TEXT_SM).color(p.ink2)].spacing(SPACE_2).align_y(iced::Center).height(18);
                let chip = button(q).on_press(Msg::JumpTo(r.id)).padding([0.0, SPACE_2]).style(move |_, st| button::Style {
                    background: Some(if matches!(st, button::Status::Hovered) { lighten(p.surface2, 0.6) } else { p.surface2 }.into()),
                    text_color: p.ink,
                    border: iced::Border { radius: r_sm().into(), ..Default::default() },
                    ..Default::default()
                });
                body = body.push(container(chip).padding(iced::Padding { top: 4.0, right: 0.0, bottom: 2.0, left: if phone { 0.0 } else { self.gutter() } }));
            }
        }
        if self.selected_msg == Some(m.id) && !m.deleted {
            // One compact row: the actions sit at the right end of the message line, not on a line of their own.
            let small = |glyph: &'static [u8], tip: &'static str, on: Msg| -> Element<'a, Msg> {
                let b = button(container(icon(glyph, 15.0, p.ink2)).center(Fill)).on_press(on).width(24).height(24).padding(0).style(move |_, st| btn_style(p, false, false, r_sm(), st));
                self.tip_at(b.into(), tip, tooltip::Position::Left)
            };
            let mut a = row![small(REPLY, "reply", Msg::Reply(m.id))].spacing(2).align_y(iced::Center);
            if mine {
                a = a.push(small(EDIT, "edit", Msg::Edit(m.id)));
                a = a.push(small(TRASH, "delete", Msg::Delete(m.id)));
            }
            if phone {
                body = body.push(line).push(a);
            } else {
                body = body.push(row![line, a].spacing(SPACE_2).align_y(iced::Center));
            }
        } else {
            body = body.push(line);
        }
        let sel = self.selected_msg == Some(m.id);
        let tint = if sel { Some(p.surface2) } else { None };
        let b = button(body).on_press(Msg::Select(m.id)).width(Fill).padding([2.0, SPACE_3]).style(move |_, s| {
            let hover = matches!(s, button::Status::Hovered);
            button::Style { background: tint.or(if hover { Some(lighten(p.surface2, 0.6)) } else { None }).map(Background::Color), text_color: p.ink, border: Border { radius: r_row().into(), ..Default::default() }, ..Default::default() }
        });
        container(mouse_area(b).on_right_press(Msg::BubbleMenu(Some(m.id)))).id(msg_id(m.id)).into()
    }

    fn picture_of(&self, id: i64) -> Option<iced::widget::image::Handle> {
        self.pics.borrow_mut().entry(id).or_insert_with(|| self.core.picture(id).map(|p| iced::widget::image::Handle::from_bytes(p.bytes))).clone()
    }

    fn avatar_of(&self, name: &str) -> Option<iced::widget::image::Handle> {
        self.avatars.borrow_mut().entry(name.to_string()).or_insert_with(|| self.core.avatar(name).map(|p| iced::widget::image::Handle::from_bytes(p.bytes))).clone()
    }

    /// A round profile picture, or nothing at all when the person has not sent one.
    fn avatar_chip(&self, name: &str) -> Option<Element<'_, Msg>> {
        self.avatar_of(name).map(|h| iced::widget::image(h).width(AVATAR_PX).height(AVATAR_PX).border_radius(AVATAR_PX / 2.0).content_fit(iced::ContentFit::Cover).into())
    }

    fn message_body<'a>(&'a self, content: &'a str, mention: Option<&str>) -> Element<'a, Msg> {
        use kokogram_client_core::markdown::{self, BlockKind};
        let p = self.pal();
        let mut spans: Vec<iced::widget::text::Span<'a, String>> = Vec::new();
        let styled = |t: String, s: &markdown::Span, quote: bool| {
            let mut sp = iced::widget::span(t).color(if quote { p.ink2 } else { p.ink });
            if s.bold {
                sp = sp.font(MEDIUM);
            }
            if s.italic {
                sp = sp.font(Font { style: iced::font::Style::Italic, ..if s.bold { MEDIUM } else { FAMILY } }).color(p.ink2);
            }
            if s.strike {
                sp = sp.strikethrough(true);
            }
            if s.code {
                sp = sp.background(Background::Color(p.surface2)).padding(iced::Padding::from([0.0, 3.0]));
            }
            if s.spoiler {
                sp = sp.background(Background::Color(p.surface2)).color(p.ink3);
            }
            sp
        };
        for (n, block) in markdown::parse(content).into_iter().enumerate() {
            if n > 0 {
                spans.push(iced::widget::span("\n"));
            }
            let quote = block.kind == BlockKind::Quote;
            if quote {
                spans.push(iced::widget::span("\u{258e} ").color(p.ink3));
            }
            for s in &block.spans {
                if let Some(url) = &s.link {
                    spans.push(styled(s.text.clone(), s, false).color(p.accent).underline(true).link(url.clone()));
                } else if let Some(name) = mention {
                    for (part, hit) in mention_parts(&s.text, name) {
                        let mut span = styled(part, s, quote);
                        if hit {
                            span = span.background(Background::Color(p.mention));
                        }
                        spans.push(span);
                    }
                } else {
                    spans.push(styled(s.text.clone(), s, quote));
                }
            }
        }
        let t = iced::widget::rich_text(spans).size(TEXT_BASE).on_link_click(|n: String| Msg::Link(n));
        // Right-to-left messages sit against the right edge: the text shrinks to its content and a spacer takes the rest.
        if markdown::is_rtl(content) { row![space().width(Fill), t].width(Fill).into() } else { t.width(Fill).into() }
    }

    fn messages_pane(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phone = self.touch();
        let Some(ch) = self.current else {
            return container(icon(DM, 28.0, p.ink3)).center(Fill).style(move |_| fill(p.bg)).into();
        };
        let mut head = row![].spacing(SPACE_1).align_y(iced::Center).padding([SPACE_1, SPACE_3]);
        if phone {
            head = head.push(self.ibtn(BACK, "back", Some(Msg::Pane(Pane::Chats))));
        }
        if !phone {
            head = head.push(self.ibtn(MENU, if self.chan_open { "hide chats" } else { "show chats" }, Some(Msg::ToggleChats)));
        }
        let info = self.chat(ch);
        let self_chat = info.map(|c| c.kind == ChatKind::SelfChat).unwrap_or(false);
        let peer = info.map(|c| c.peer.clone()).unwrap_or_default();
        let group = info.map(|c| c.kind == ChatKind::Group).unwrap_or(false);
        let online = self.core.user_online(&peer);
        let shown = if group { peer.clone() } else { self.display(&peer) };
        let title = if self_chat { format!("{peer} (you)") } else { shown.clone() };
        let mut t = row![].spacing(SPACE_2).align_y(iced::Center);
        if !group {
            if let Some(a) = self.avatar_chip(&peer) { t = t.push(a); }
        }
        t = t.push(icon(if self_chat { LOCK } else if group { MEMBERS } else { DM }, SIZE_ICON, p.ink2)).push(text(title).size(TEXT_MD).font(MEDIUM).color(p.ink));
        if !self_chat && !group && shown != peer {
            // The username stays visible beside the name: the name is decoration, the username is the identity.
            t = t.push(text(peer.clone()).size(TEXT_XS).color(p.ink3));
        }
        if !self_chat && !group {
            match presence(self.online, true, online) {
                Some(Presence::Here) => {
                    t = t.push(container(text("online").size(TEXT_XS).color(p.ok)).padding([1.0, 6.0]).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }));
                }
                Some(Presence::YouOffline) => {
                    t = t.push(container(text("you are offline").size(TEXT_XS).color(p.warn)).padding([1.0, 6.0]).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }));
                }
                None => {}
            }
        }
        head = head.push(t.width(Fill));
        if group {
            head = head.push(self.ibtn(MEMBERS, "members", Some(Msg::OpenDialog(Dialog::Members))));
        }
        head = head.push(self.ibtn(SEARCH, "search", Some(Msg::OpenDialog(Dialog::Search))));
        if !self_chat && !group {
            head = head.push(self.ibtn(SHIELD, "safety numbers", Some(Msg::OpenDialog(Dialog::Safety))));
            // Blocking belongs beside the other things you can do to a conversation, not buried in settings.
            let blocked = self.blocked.iter().any(|b| b == &peer);
            if !blocked {
                let name = peer.clone();
                head = head.push(button(container(text("block").size(TEXT_XS).color(p.ink2)).center_x(Fill)).on_press(Msg::Block(name)).width(74.0).padding([2.0, 0.0]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
            }
        }
        let flags = info.map(|c| (c.pinned, c.muted, c.archived)).unwrap_or((false, false, false));
        // A fixed width on each of these: their labels change length as they toggle ("pin" to "unpin"), and a
        // button that grows moves every control after it, so the thing under the pointer is not the thing you
        // reached for. One width for the longest of them keeps every control where it was.
        const HEAD_BTN: f32 = 74.0;
        for (which, label, on) in [(0u8, if flags.0 { "unpin" } else { "pin" }, flags.0), (1, if flags.1 { "unmute" } else { "mute" }, flags.1), (2, if flags.2 { "unarchive" } else { "archive" }, flags.2)] {
            let b = button(container(text(label).size(TEXT_XS).color(if on { p.accent } else { p.ink2 })).center_x(Fill))
                .on_press(Msg::Flag(which))
                .width(HEAD_BTN)
                .padding([2.0, 0.0])
                .style(move |_, st| btn_style(p, false, false, r_sm(), st));
            head = head.push(b);
        }
        let start = self.msgs.len().saturating_sub(self.window);
        let mut list = Column::new().spacing(0).padding([0.0, SPACE_2]);
        for m in &self.msgs[start..] {
            list = list.push(self.message_row(m));
        }
        let waiting: std::collections::HashMap<String, String> = self.core.outbox_waiting(Some(ch)).into_iter().collect();
        for o in self.core.outbox(Some(ch)) {
            // A row that has not been acked yet says so: dim words alone look like a message that went. The status is a
            // line of its own under the message, never inside it - on one baseline the message, the reason and the button
            // read as a single sentence that happens to contain the words "not sent". A row the server refused carries the
            // "try again" button because a refused message is the one thing here the person can do something about.
            let pad = [2.0, SPACE_3 + if phone { 0.0 } else { self.gutter() }];
            let body = text(o.content.clone()).size(TEXT_BASE).color(p.ink2);
            let waiting = waiting.get(&o.client_id).cloned();
            let mut status = row![text(outbox_state(o.failed, waiting.is_some(), self.online)).size(TEXT_XS).color(if o.failed { p.danger } else { p.ink2 })]
                .spacing(SPACE_2)
                .align_y(iced::Center);
            if o.failed {
                let retry = o.client_id.clone();
                status = status.push(
                    button(text("try again").size(TEXT_XS).color(p.accent))
                        .on_press(Msg::RetrySend(retry))
                        .padding([1.0, SPACE_2])
                        .style(move |_, st| btn_style(p, false, false, r_sm(), st)),
                );
            }
            // The reason the row is waiting, in the quiet colour and in a person's words: it names who the message is
            // waiting for and what will make it go, and it is not a failure sentence because nothing has failed.
            if let Some(why) = &waiting {
                status = status.push(text(why.clone()).size(TEXT_XS).color(p.ink3));
            }
            // A message that is waiting for someone who may never install the app can neither go nor be retried, so it
            // has to be removable: a message that can neither send nor be deleted is worse than one that failed.
            if o.failed || waiting.is_some() {
                let gone = o.client_id.clone();
                status = status.push(
                    // In the accent colour like "try again": the one thing this row must let a person do is get rid of the
                    // message, and a control drawn in the same grey as the sentence around it reads as part of the sentence.
                    button(text("delete").size(TEXT_XS).color(p.accent))
                        .on_press(Msg::DiscardSend(gone))
                        .padding([1.0, SPACE_2])
                        .style(move |_, st| btn_style(p, false, false, r_sm(), st)),
                );
            }
            list = list.push(container(column![body, status].spacing(2.0)).padding(pad));
        }
        let scroll = scrollable(list).id(MSG_LIST).anchor_bottom().on_scroll(|v| Msg::Scrolled(v.absolute_offset().y)).height(Fill);
        let typing = self.typing.iter().any(|(c, u, _)| *c == ch && *u != self.me());
        let hint = if typing { format!("{peer} is typing") } else { String::new() };
        // The block is a state that outlives the toast that announced it, so the chat says it for as long as it is true.
        // Until now the only sign was the "block" button disappearing from the header, which says nothing to someone who
        // did not know it had been there. Same words as the web client, so the two clients do not drift apart.
        let mut col: Column<Msg> = Column::new();
        col = col.push(head);
        if let Some((_, which, why)) = self.flag_error.clone().filter(|(c, _, _)| *c == ch) {
            // Said where the control is, with the same control offered again: the setting the person asked for is still
            // theirs to make.
            col = col.push(
                container(
                    row![
                        text(why).size(TEXT_SM).color(p.danger),
                        button(text("try again").size(TEXT_SM).color(p.accent))
                            .on_press(Msg::Flag(which))
                            .padding([2.0, SPACE_2])
                            .style(move |_, st| btn_style(p, false, false, r_sm(), st)),
                    ]
                    .spacing(SPACE_2)
                    .align_y(iced::Center),
                )
                .padding([SPACE_1, SPACE_3]),
            );
        }
        if let Some((_, on, why)) = self.block_error.clone().filter(|(w, _, _)| w == &peer) {
            // Said where the person did it, and with a control that tries again: the decision they made is still theirs
            // to carry out, and the sentence is useless without the way back to it.
            let name = peer.clone();
            col = col.push(
                container(
                    row![
                        text(why).size(TEXT_SM).color(p.danger),
                        button(text(if on { "try again" } else { "unblock again" }).size(TEXT_SM).color(p.accent))
                            .on_press(if on { Msg::Block(name) } else { Msg::Unblock(name) })
                            .padding([2.0, SPACE_2])
                            .style(move |_, st| btn_style(p, false, false, r_sm(), st)),
                    ]
                    .spacing(SPACE_2)
                    .align_y(iced::Center),
                )
                .padding([SPACE_1, SPACE_3]),
            );
        }
        if self.blocked.iter().any(|b| b == &peer) {
            let who = shown.clone();
            let name = peer.clone();
            col = col.push(
                container(
                    row![
                        text(format!("You blocked {who}. Their messages are refused.")).size(TEXT_SM).color(p.ink2),
                        button(text("unblock").size(TEXT_SM).color(p.accent)).on_press(Msg::Unblock(name)).padding([2.0, SPACE_2]).style(move |_, st| btn_style(p, false, false, r_sm(), st)),
                    ]
                    .spacing(SPACE_2)
                    .align_y(iced::Center),
                )
                .padding([SPACE_1, SPACE_3]),
            );
        }
        col = col.push(scroll);
        col = col.push(container(text(hint).size(TEXT_XS).color(p.ink2)).padding([0.0, SPACE_4]).height(18));
        let strip = |glyph: &'static [u8], label: String| -> Element<'_, Msg> {
            container(row![icon(glyph, 16.0, p.ink2), text(label).size(TEXT_SM).color(p.ink2).width(Fill), self.ibtn(CLOSE, "cancel", Some(Msg::CancelCompose))].spacing(SPACE_2).align_y(iced::Center))
                .padding(iced::Padding { top: 0.0, right: SPACE_2, bottom: 0.0, left: SPACE_3 })
                .style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: iced::border::Radius { top_left: r_md(), top_right: r_md(), bottom_left: 0.0, bottom_right: 0.0 }, ..Default::default() }, ..Default::default() })
                .into()
        };
        let mut above = false;
        if let Some(r) = self.reply.and_then(|rid| self.msgs.iter().find(|m| m.id == rid)) {
            col = col.push(container(strip(REPLY, r.author.clone())).padding([0.0, SPACE_3]));
            above = true;
        }
        if self.editing.is_some() {
            col = col.push(container(strip(EDIT, "editing".into())).padding([0.0, SPACE_3]));
            above = true;
        }
        if let Some(id) = self.held_delete {
            let undo = button(text("undo").size(TEXT_SM).color(p.accent)).on_press(Msg::UndoDelete).padding(0).style(move |_, st| btn_style(p, false, false, r_sm(), st));
            col = col.push(container(row![text("deleting that message").size(TEXT_SM).color(p.ink2), undo].spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_3]));
            above = true;
            let _ = id;
        }
        if !self.mention_hits.is_empty() {
            // The people you can call out, right where you are typing their name.
            let mut picks = Row::new().spacing(SPACE_2).align_y(iced::Center);
            picks = picks.push(text("mention").size(TEXT_XS).color(p.ink3));
            for name in &self.mention_hits {
                let chip = button(text(format!("@{name}")).size(TEXT_SM).color(p.ink))
                    .padding([4.0, 8.0])
                    .style(move |_, s| btn_style(p, false, false, r_sm(), s))
                    .on_press(Msg::MentionPick(name.clone()));
                picks = picks.push(chip);
            }
            col = col.push(container(picks).padding([SPACE_1, SPACE_3]));
            above = true;
        }
        let radius = if above { iced::border::Radius { top_left: 0.0, top_right: 0.0, bottom_left: r_md(), bottom_right: r_md() } } else { r_md().into() };
        let send: Element<'_, Msg> = if self.editing.is_some() { self.ibtn_at(CHECK, "save", Some(Msg::Send), tooltip::Position::Top) } else if self.input.trim().is_empty() { space().into() } else { self.ibtn_at(SEND, "send", Some(Msg::Send), tooltip::Position::Top) };
        let attach: Element<'_, Msg> = if self.editing.is_some() { space().into() } else { self.ibtn_at(IMAGE, "send a picture, or drop one here", Some(Msg::Attach), tooltip::Position::Top) };
        // A blocked conversation gets no field to type in. The web client disables the box in the same case, and a live
        // field that cannot send promises something the server will refuse - the same shape as a notice that never draws.
        let blocked_here = !self_chat && !group && self.blocked.iter().any(|b| b == &peer);
        let comp = if blocked_here {
            let words = format!("you cannot message {} while they are blocked", shown);
            container(row![text(words).size(TEXT_BASE).color(p.ink3)].spacing(SPACE_1).align_y(iced::Center).padding([7.0, 8.0]))
                .padding([2.0, SPACE_1])
                .style(move |_| container::Style { background: flat(p.surface), border: Border { radius, width: 1.0, color: p.line }, ..Default::default() })
        } else {
            container(row![attach, text_input(&format!("message {}", self.peer_of(ch)), &self.input).id("composer").on_input(Msg::Input).on_submit(Msg::Send).padding([7.0, 8.0]).size(TEXT_BASE).width(Fill).style(move |_, s| bare_field_style(p, s)), send].spacing(SPACE_1).align_y(iced::Center))
                .padding([2.0, SPACE_1])
                .style(move |_| container::Style { background: flat(p.surface), border: Border { radius, width: 1.0, color: p.line }, ..Default::default() })
        };
        if let Some(why) = &self.send_error {
            col = col.push(container(text(why.clone()).size(TEXT_SM).color(p.danger)).padding(iced::Padding { top: SPACE_1, right: SPACE_3, bottom: 0.0, left: SPACE_3 }));
        }
        container(col.push(container(comp).padding(iced::Padding { top: SPACE_1, right: SPACE_3, bottom: SPACE_3, left: SPACE_3 })).width(Fill).height(Fill)).style(move |_| fill(p.bg)).into()
    }

    /// A click on empty space dismisses the open message action row. Buttons capture their own clicks first.
    fn view_main(&self) -> Element<'_, Msg> {
        let inner: Element<Msg> = match self.layout() {
            Layout::Phone => match self.pane {
                Pane::Chats => self.chat_list(),
                Pane::Messages => self.messages_pane(),
            },
            _ => {
                let p = self.pal();
                let cw = self.panel_w();
                let mut r = row![];
                if cw > 0.0 {
                    r = r.push(self.chat_list()).push(self.grip(p));
                }
                r = r.push(self.messages_pane());
                let ma = mouse_area(r);
                if self.drag { ma.on_move(Msg::GripMove).on_release(Msg::GripUp).into() } else { ma.into() }
            }
        };
        if self.selected_msg.is_some() { mouse_area(inner).on_press(Msg::ClearSelect).into() } else { inner }
    }

    /// Drag handle beside the chat list. Double-click collapses it.
    fn grip(&self, p: &'static Palette) -> Element<'_, Msg> {
        let live = self.drag;
        let line = container(space().width(if live { 2.0 } else { 1.0 }).height(Fill)).style(move |_| fill(if live { p.accent } else { p.line }));
        mouse_area(container(line).width(GRIP_W).height(Fill).align_x(iced::Center).style(move |_| fill(p.surface)))
            .interaction(iced::mouse::Interaction::ResizingHorizontally)
            .on_press(Msg::GripDown)
            .on_double_click(Msg::GripCollapse)
            .into()
    }

    /// Right-click menu for one message: reply, edit (own), copy text, copy and download (pictures), delete (own).
    fn view_msg_menu(&self, id: i64) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(m) = self.msgs.iter().find(|m| m.id == id) else { return space().into() };
        let mine = m.author == self.me();
        let h = if self.touch() { SIZE_TOUCH } else { CMENU_ROW };
        let entry = move |glyph: &'static [u8], label: &'static str, danger: bool, on: Msg| -> Element<'static, Msg> {
            let tint = if danger { p.danger } else { p.ink };
            button(container(row![icon(glyph, SIZE_ICON, tint), text(label).size(TEXT_SM).color(tint)].spacing(SPACE_2).align_y(iced::Center)).height(Fill).align_y(iced::Center)).on_press(on).width(Fill).height(h).padding([0.0, SPACE_2]).style(move |_, st| {
                let mut b = btn_style(p, false, false, r_row(), st);
                b.text_color = tint;
                b
            }).into()
        };
        let rows = msg_menu_entries(mine, self.core.picture(id).is_some(), m.deleted);
        let mut c = Column::new().spacing(0).padding(SPACE_1);
        if rows.is_empty() {
            c = c.push(text("message deleted").size(TEXT_SM).color(p.ink3));
        } else {
            for r in &rows {
                c = c.push(match r {
                    MenuEntry::Reply => entry(REPLY, "reply", false, Msg::Reply(id)),
                    MenuEntry::Edit => entry(EDIT, "edit", false, Msg::Edit(id)),
                    MenuEntry::CopyText => entry(COPY, "copy text", false, Msg::CopyText(m.content.clone())),
                    MenuEntry::CopyImage => entry(COPY, "copy image", false, Msg::CopyImage(id)),
                    MenuEntry::SaveImage => entry(IMAGE, "download image", false, Msg::SaveImage(id)),
                    MenuEntry::Delete => entry(TRASH, "delete", true, Msg::Delete(id)),
                });
            }
        }
        let card = container(c).width(180).style(move |_| container::Style {
            background: flat(p.surface2),
            border: Border { radius: r_md().into(), width: 1.0, color: p.line },
            shadow: iced::Shadow { color: Color { a: 0.3, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
            ..Default::default()
        });
        // A popup beside the pointer, kept inside the window. The layer under it is invisible and only catches the outside click.
        let at = self.menu_at;
        let (mw, mh) = (180.0 + 2.0, menu_height(rows.len().max(1)));
        let x = at.x.min(self.width - mw - SPACE_2).max(SPACE_2);
        let y = if at.y + mh + SPACE_2 > self.height { (at.y - mh).max(SPACE_2) } else { at.y };
        let place = container(mouse_area(card).on_press(Msg::Keep)).padding(iced::Padding { top: y, left: x, right: 0.0, bottom: 0.0 });
        mouse_area(container(place).width(Fill).height(Fill)).on_press(Msg::BubbleMenu(None)).on_right_press(Msg::BubbleMenu(None)).on_middle_press(Msg::BubbleMenu(None)).into()
    }

    fn view_settings(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let seg = move |label: String, on: bool, m: Msg| -> Element<'_, Msg> {
            button(text(label).size(TEXT_SM).color(if on { p.on_accent } else { p.ink }))
                .on_press(m)
                .padding([6.0, 12.0])
                .style(move |_, s| {
                    let hover = matches!(s, button::Status::Hovered | button::Status::Pressed);
                    button::Style { background: flat(if on { p.accent } else if hover { p.highlight } else { p.surface2 }), text_color: p.ink, border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() }
                })
                .into()
        };
        let field = |name: &'static str, body: Element<'static, Msg>| -> Element<'static, Msg> { column![text(name).size(TEXT_SM).font(MEDIUM).color(p.ink2), body].spacing(SPACE_2).into() };
        let themes = [(DTheme::Light, "light"), (DTheme::Dark, "dark"), (DTheme::Amoled, "amoled"), (DTheme::Contrast, "contrast")];
        let mut tr = Row::new().spacing(SPACE_2);
        for (t, n) in themes {
            tr = tr.push(seg(n.into(), self.ap.theme == t, Msg::SetTheme(t)));
        }
        let mut sr = Row::new().spacing(SPACE_2);
        for sh in Shape::ALL {
            sr = sr.push(seg(sh.name().into(), self.ap.shape == sh, Msg::SetShape(sh)));
        }
        let mut mr = Row::new().spacing(SPACE_2);
        mr = mr.push(seg("full".into(), !self.reduce_motion, Msg::SetReduceMotion(false)));
        mr = mr.push(seg("reduced".into(), self.reduce_motion, Msg::SetReduceMotion(true)));
        let onoff = |on: bool, msg: fn(bool) -> Msg| -> Element<'static, Msg> {
            row![seg("on".into(), on, msg(true)), seg("off".into(), !on, msg(false))].spacing(SPACE_2).into()
        };
        let onoff3 = |on: bool, which: u8| -> Element<'static, Msg> {
            row![seg("on".into(), on, Msg::SetPrivacy(which, true)), seg("off".into(), !on, Msg::SetPrivacy(which, false))].spacing(SPACE_2).into()
        };
        let swatch = move |c: Option<[u8; 3]>, label: &'static str| -> Element<'_, Msg> {
            let on = self.ap.accent == c;
            let col = c.map(|c| Color::from_rgb8(c[0], c[1], c[2])).unwrap_or(design::palette(self.ap.theme).accent);
            let b = button(space()).on_press(Msg::SetAccent(c)).width(28).height(28).padding(0).style(move |_, _| button::Style {
                background: flat(col),
                border: Border { radius: r_md().into(), width: if on { 2.0 } else { 0.0 }, color: p.ink },
                ..Default::default()
            });
            self.tip_at(b.into(), label, tooltip::Position::Top)
        };
        let mut ar = Row::new().spacing(SPACE_2).align_y(iced::Center).push(swatch(None, "theme default"));
        for (n, c) in PRESETS {
            ar = ar.push(swatch(Some(c), n));
        }
        let bad = !self.accent_in.is_empty() && parse_hex(&self.accent_in).is_none();
        let hexin = text_input("#rrggbb", &self.accent_in).on_input(Msg::AccentIn).width(110).padding(8).size(TEXT_SM).style(move |_, s| {
            let mut st = field_style(p, s);
            if bad {
                st.border = Border { radius: r_md().into(), width: 2.0, color: p.danger };
            }
            st
        });
        // A heading per group, with a thin rule above all but the first.
        let group = move |title: &'static str, rule: bool| -> Element<'_, Msg> {
            let mut c = Column::new().spacing(SPACE_3);
            if rule {
                c = c.push(container(space()).width(Fill).height(1).style(move |_| fill(p.line)));
            }
            c.push(text(title).size(TEXT_MD).font(MEDIUM).color(p.ink)).into()
        };
        let danger = |label: &'static str, d: Dialog| -> Element<'static, Msg> {
            button(text(label).size(TEXT_SM).color(p.danger)).on_press(Msg::OpenDialog(d)).padding([6.0, 12.0]).style(move |_, s| {
                let hover = matches!(s, button::Status::Hovered | button::Status::Pressed);
                button::Style { background: flat(if hover { p.highlight } else { p.surface2 }), text_color: p.danger, border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() }
            }).into()
        };
        let me = self.core.session_info().map(|s| s.username).unwrap_or_default();
        let mut picture_row = Row::new().spacing(SPACE_2).align_y(iced::Center);
        if let Some(a) = self.avatar_chip(&me) {
            picture_row = picture_row.push(a);
        }
        let picture_row: Element<'_, Msg> = picture_row.push(seg("choose a picture".into(), false, Msg::PickAvatar)).push(seg("remove".into(), false, Msg::SetAvatar(None))).into();
        // The chooser needs a portal; a path always works, and the card above says so when the chooser comes back
        // with nothing.
        let picture_path = row![
            text_input("or a path to a picture", &self.dialog_text).id("avatar-path").on_input(Msg::DialogIn).on_submit(Msg::SetAvatarPath).padding(9).size(TEXT_SM).style(move |_, s| field_style(p, s)),
            seg("set".into(), false, Msg::SetAvatarPath),
        ]
        .spacing(SPACE_2)
        .align_y(iced::Center);
        let head = row![icon(SETTINGS, SIZE_ICON, p.ink2), text("settings").size(TEXT_MD).font(MEDIUM).color(p.ink), space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].spacing(SPACE_2).align_y(iced::Center);
        // The picture row and its reason together: a failure belongs under the thing that failed, not at the end of the
        // card where the person has to go looking for it.
        let mut picture_section = column![text("Shown beside your name").size(TEXT_SM).font(MEDIUM).color(p.ink2), picture_row, picture_path].spacing(SPACE_2);
        if let Some(why) = &self.avatar_error {
            picture_section = picture_section.push(text(why.clone()).size(TEXT_SM).color(p.danger));
        }
        let mut card = Column::new()
            .spacing(SPACE_4)
            .width(420.0 - 2.0 * SPACE_4)
            .push(group("Display name", false))
            .push(column![text_input("your name", &self.name_in).on_input(Msg::NameIn).on_submit(Msg::SaveName).padding(10).size(TEXT_BASE).style(move |_, s| field_style(p, s)), row![seg("save".into(), false, Msg::SaveName), space().width(Fill)].spacing(SPACE_2)].spacing(SPACE_2))
            .push(text(self.name_note.clone().unwrap_or_else(|| "Shown to the people you chat with, and your other devices. Up to 32 characters. Leave it empty and they see your username.".into())).size(TEXT_XS).color(if self.name_note.is_some() { p.ink2 } else { p.ink3 }))
            .push(group("Profile picture", false))
            .push(picture_section)
            .push(text("Your chats get it, and your other devices. The middle square of the picture is used, at 128 pixels.").size(TEXT_XS).color(p.ink3))
            .push(group("Appearance", true))
            .push(field("Theme", tr.into()))
            .push(field("Accent color", column![ar, row![hexin, text(if bad { "use six hex digits" } else { "custom color" }).size(TEXT_XS).color(if bad { p.danger } else { p.ink3 })].spacing(SPACE_2).align_y(iced::Center)].spacing(SPACE_2).into()))
            .push(field("Button and panel shape", sr.into()))
            .push(field("Motion (this device only)", mr.into()))
            .push(text("Theme, accent and shape are saved on your account so your other devices follow, never messages. Motion stays on this device.").size(TEXT_XS).color(p.ink3))
            .push(group("Privacy", true));
        match privacy_line(self.privacy_known, self.privacy_ask_error.as_deref()) {
            PrivacyLine::Failed(why) => {
                // The switches below show what this device does. That is not what the account says, and the sentence has
                // to be here or the two get read as the same thing.
                card = card.push(text(why).size(TEXT_SM).color(p.danger).width(Fill));
                card = card.push(button(text("try again").size(TEXT_SM).color(p.accent)).on_press(Msg::PrivacyRetry).padding([2.0, SPACE_2]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
            }
            PrivacyLine::Asking => {
                card = card.push(text("asking the server which settings this account has").size(TEXT_SM).color(p.ink3));
            }
            PrivacyLine::Known => {}
        }
        card = card
            .push(field("Show when I am online", onoff3(self.privacy.0, 0)))
            .push(field("Send read receipts", onoff3(self.privacy.1, 1)))
            .push(field("Send typing indicators", onoff3(self.privacy.2, 2)))
            .push(text("These sync across your devices. Turning them off hides you; you still see people who share theirs.").size(TEXT_XS).color(p.ink3));
        if let Some(why) = &self.appearance_error {
            card = card.push(text(why.clone()).size(TEXT_SM).color(p.danger));
        }
        if let Some(why) = &self.privacy_error {
            card = card.push(text(why.clone()).size(TEXT_SM).color(p.danger));
        }
        // Blocked users.
        {
            let mut bc = Column::new().spacing(SPACE_1);
            // A block that did not happen has no row here, so the list says so where the row would have been.
            if let Some((_, _, why)) = &self.block_error {
                bc = bc.push(text(why.clone()).size(TEXT_SM).color(p.danger));
            }
            // The list below is the last one that arrived, if any. Saying "nobody blocked" over a failed ask would be the
            // app answering a question it never got an answer to.
            match blocked_line(self.blocked_known, self.blocked_ask_error.as_deref(), &self.blocked) {
                BlockedLine::Failed(why) => {
                    // The sentence gets the whole width and the action sits under it: on one row the reason pushed
                    // "try again" past the card's edge, so the way to recover was the part that was cut off.
                    bc = bc.push(text(why).size(TEXT_SM).color(p.danger).width(Fill));
                    bc = bc.push(button(text("try again").size(TEXT_SM).color(p.accent)).on_press(Msg::BlockedRetry).padding([2.0, SPACE_2]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
                }
                BlockedLine::Asking => bc = bc.push(text("asking the server who is blocked").size(TEXT_SM).color(p.ink3)),
                BlockedLine::Empty => bc = bc.push(text("nobody blocked").size(TEXT_SM).color(p.ink3)),
                BlockedLine::Listed => {}
            }
            for n in &self.blocked {
                bc = bc.push(row![text(n.clone()).size(TEXT_BASE).color(user_color(p, n)).width(Fill), button(text("unblock").size(TEXT_SM).color(p.accent)).on_press(Msg::Unblock(n.clone())).padding([2.0, SPACE_2]).style(move |_, st| btn_style(p, false, false, r_sm(), st))].align_y(iced::Center));
            }
            card = card.push(group("Blocked", true)).push(bc);
        }
        // Devices.
        {
            let mut dc = Column::new().spacing(SPACE_1);
            for d in &self.devices {
                let name = if d.current { format!("{} (this device)", d.name) } else { d.name.clone() };
                let mut r = row![text(name).size(TEXT_BASE).color(p.ink).width(Fill), text(format!("last active {}", ymd(d.last_active))).size(TEXT_XS).color(p.ink3)].spacing(SPACE_2).align_y(iced::Center);
                if !d.current {
                    r = r.push(button(text("revoke").size(TEXT_SM).color(p.danger)).on_press(Msg::RevokeDevice(d.id)).padding([2.0, SPACE_2]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
                }
                dc = dc.push(r);
            }
            if let Some(why) = &self.device_action_error {
                dc = dc.push(text(why.clone()).size(TEXT_SM).color(p.danger).width(Fill));
            }
            match devices_line(self.devices_known, self.devices_ask_error.as_deref(), self.devices.len()) {
                DevicesLine::Failed(why) => {
                    // The list below is the last one that arrived, if any. An empty card is not "no devices are
                    // linked": that is a claim about the account, and this ask did not get an answer.
                    dc = dc.push(text(why).size(TEXT_SM).color(p.danger).width(Fill));
                    dc = dc.push(button(text("try again").size(TEXT_SM).color(p.accent)).on_press(Msg::DevicesRetry).padding([2.0, SPACE_2]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
                }
                DevicesLine::Asking => {
                    dc = dc.push(text("asking the server which devices are linked").size(TEXT_SM).color(p.ink3));
                }
                DevicesLine::Known(_) => {}
            }
            if self.devices.iter().filter(|d| !d.current).count() > 0 {
                dc = dc.push(button(text("revoke all other devices").size(TEXT_SM).color(p.danger)).on_press(Msg::RevokeOthers).padding([4.0, 0.0]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
            }
            card = card.push(group("Linked devices", true)).push(dc);
        }
        card = card
            .push(group("Notifications", true))
            .push(field("Notify me about new messages", onoff(self.notify, Msg::SetNotify)))
            .push(field("Hide the text and sender", onoff(self.hide_text, Msg::SetHideText)))
            .push(text("Notifications show the sender and the message by default, and only for chats you are not looking at. With hiding on they say \"New message\" and nothing else.").size(TEXT_XS).color(p.ink3))
            .push(group("System", true))
            .push(field("Start with the computer", onoff(self.autostart, Msg::SetAutostart)));
        let card = if update::current().is_none() {
            card
        } else {
            let (line, act): (String, Option<Element<'static, Msg>>) = match &self.upd {
                _ if !self.updates => ("Checking is off.".into(), None),
                Upd::Idle | Upd::Checking => ("Checking...".into(), None),
                Upd::Current => ("kokogram is up to date.".into(), None),
                Upd::Failed(e) => (format!("Could not check: {e}"), None),
                Upd::Downloading => ("Downloading...".into(), None),
                Upd::Staged(v) => (format!("{v} is downloaded and installs the next time kokogram starts."), None),
                Upd::Available(f) if f.file.is_some() => (format!("{} is available.", f.version), Some(button(text("download, install on next start").size(TEXT_BASE)).on_press(Msg::UpdateGet).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st)).into())),
                Upd::Available(f) => (format!("{} is available. This install updates through its package manager or the download page.", f.version), Some(button(text("open the release page").size(TEXT_BASE)).on_press(Msg::Link(f.page.clone())).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st)).into())),
            };
            let mut card = card.push(group("Updates", true)).push(field("Check for updates", onoff(self.updates, Msg::SetUpdates))).push(text(line).size(TEXT_BASE).color(p.ink));
            if let Some(a) = act {
                card = card.push(a);
            }
            card.push(text("Releases are not code-signed. kokogram checks each download against the SHA256SUMS published with the release before it installs anything. Checks run when kokogram starts and once a day.").size(TEXT_XS).color(p.ink3))
        };
        let card = card
            .push(group("Recovery phrase", true))
            .push(text("These 12 words get you back into your account if you forget your password. They stay on the device that made them; the server cannot show them.").size(TEXT_XS).color(p.ink3));
        let card = match &self.phrase {
            Some(ph) => {
                let mut c = card;
                if self.phrase_shown {
                    c = c.push(container(text(ph.clone()).size(TEXT_BASE).color(p.ink)).padding(SPACE_3).width(Fill).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() }));
                }
                c.push(row![seg((if self.phrase_shown { "hide" } else { "show" }).into(), false, Msg::PhraseShow), seg("copy".into(), false, Msg::Copy(ph.clone(), "Recovery phrase copied")), seg("make a new phrase".into(), false, Msg::OpenDialog(Dialog::NewPhrase))].spacing(SPACE_2))
            }
            None => card
                .push(text("The phrase was made on another device and never leaves it. Make a new one here with your password; the old one stops working.").size(TEXT_XS).color(p.ink3))
                .push(row![seg("make a new phrase".into(), false, Msg::OpenDialog(Dialog::NewPhrase))].spacing(SPACE_2)),
        };
        let card = card
            .push(group("Account", true))
            .push(row![danger("change password", Dialog::ChangePassword), danger("delete account", Dialog::DeleteAccount)].spacing(SPACE_2));
        // The header holds still while the sections under it scroll, so close is always reachable.
        let card = container(
            column![
                container(head).padding(iced::Padding { top: SPACE_4, right: SPACE_4, bottom: 0.0, left: SPACE_4 }).width(420),
                scrollable(container(card).padding(iced::Padding { top: 0.0, right: SPACE_4, bottom: SPACE_4, left: SPACE_4 })),
            ]
            .spacing(SPACE_4),
        )
        .max_height(660)
        .style(move |_| container::Style { background: flat(p.surface), border: Border { radius: r_lg().into(), ..Default::default() }, shadow: iced::Shadow { color: Color { a: 0.35, ..Color::BLACK }, offset: iced::Vector::new(0.0, 16.0), blur_radius: 48.0 }, ..Default::default() });
        // A dialog is modal: any click outside it only closes it, nothing behind it runs.
        mouse_area(container(mouse_area(card).on_press(Msg::Keep).on_right_press(Msg::Keep).on_middle_press(Msg::Keep)).center(Fill).style(move |_| fill(p.scrim)))
            .on_press(Msg::DialogCancel)
            .on_right_press(Msg::DialogCancel)
            .on_middle_press(Msg::DialogCancel)
            .into()
    }

    fn view_dialog<'a>(&'a self, d: &'a Dialog) -> Element<'a, Msg> {
        if *d == Dialog::Settings {
            return self.view_settings();
        }
        let p = self.pal();
        let width = if matches!(d, Dialog::Image(_)) { 800 } else { 380 };
        let mut card = Column::new().spacing(SPACE_3).padding(SPACE_4).width(width);
        match d {
            Dialog::NewChat => {
                card = card.push(row![icon(AT, SIZE_ICON, p.ink2), text("new chat").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                card = card.push(text_input("username", &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                if let Some(why) = &self.dialog_error {
                    card = card.push(text(why.clone()).size(TEXT_SM).color(p.danger));
                }
                if !self.dm_hits.is_empty() {
                    let me = self.me();
                    let mut list = Column::new().spacing(2);
                    for n in &self.dm_hits {
                        let label = if *n == me { format!("{n} (you)") } else { n.clone() };
                        list = list.push(button(text(label).size(TEXT_BASE).color(user_color(p, n))).on_press(Msg::PickChat(n.clone())).width(Fill).padding([SPACE_2, SPACE_3]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
                    }
                    card = card.push(list);
                }
                card = card.push(row![button(text("make a group").size(TEXT_SM).color(p.ink2)).on_press(Msg::OpenDialog(Dialog::NewGroup)).padding([4.0, 8.0]).style(move |_, st| btn_style(p, false, false, r_sm(), st)), space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel)), self.pbtn(CHECK, "open", Some(Msg::DialogOk))].spacing(SPACE_2).align_y(iced::Center));
            }
            Dialog::NewGroup => {
                card = card.push(row![icon(MEMBERS, SIZE_ICON, p.ink2), text("new group").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                card = card.push(text_input("group name", &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                card = card.push(text_input("members, separated by commas (up to 7)", &self.group_members).on_input(Msg::GroupMembers).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                if let Some(why) = &self.dialog_error {
                    card = card.push(text(why.clone()).size(TEXT_SM).color(p.danger));
                }
                card = card.push(row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel)), self.pbtn(CHECK, "make group", Some(Msg::DialogOk))].spacing(SPACE_2).align_y(iced::Center));
            }
            Dialog::Members => {
                let me = self.me();
                let info = self.current.and_then(|c| self.chat(c));
                let owner = info.and_then(|c| c.owner.clone()).unwrap_or_default();
                let is_owner = owner == me;
                card = card.push(row![icon(MEMBERS, SIZE_ICON, p.ink2), text(info.map(|c| c.peer.clone()).unwrap_or_default()).size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                let mut list = Column::new().spacing(2);
                for n in info.map(|c| c.members.clone()).unwrap_or_default() {
                    let tag = if n == owner { format!("{n} (owner)") } else { n.clone() };
                    let mut r = row![text(tag).size(TEXT_BASE).color(user_color(p, &n)).width(Fill)].align_y(iced::Center);
                    if n != owner && (is_owner || n == me) {
                        r = r.push(self.ibtn(KICK, if n == me { "leave" } else { "remove" }, Some(Msg::GroupRemove(n.clone()))));
                    }
                    list = list.push(container(r).padding([SPACE_1, SPACE_3]));
                }
                card = card.push(list);
                if is_owner {
                    card = card.push(text_input("add a member", &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                }
                if let Some(why) = &self.dialog_error {
                    card = card.push(text(why.clone()).size(TEXT_SM).color(p.danger));
                }
                card = card.push(row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].align_y(iced::Center));
            }
            Dialog::Search => {
                card = card.push(row![icon(SEARCH, SIZE_ICON, p.ink2), text("search").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                card = card.push(text_input("search saved messages", &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                let mut res = Column::new().spacing(2);
                for m in &self.results {
                    // Who, when, and the word that matched, marked. Two bare lines with no time leave a person
                    // reading every one of them to work out which is the one they meant.
                    let snip = around_match(&m.content, &self.dialog_text, 90);
                    let mut spans: Vec<iced::widget::text::Span<'_, String>> = Vec::new();
                    for (part, hit) in match_parts(&snip, &self.dialog_text) {
                        let sp = iced::widget::span(part).color(p.ink);
                        // The accent is the colour the person picked for selection and focus, so a search match
                        // wears it too - the same as the browser does, and not a colour of our own.
                        spans.push(if hit { sp.background(p.accent).color(p.bg) } else { sp });
                    }
                    res = res.push(
                        row![
                            text(m.author.clone()).size(TEXT_SM).font(MEDIUM).color(user_color(p, &m.author)),
                            text(hhmm(m.created)).size(TEXT_XS).color(p.ink3),
                            iced::widget::rich_text(spans).size(TEXT_SM),
                        ]
                        .spacing(SPACE_2)
                        .align_y(iced::Center),
                    );
                }
                card = card.push(scrollable(res).height(200));
                card = card.push(row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].align_y(iced::Center));
            }
            Dialog::Attach => {
                card = card.push(row![icon(IMAGE, SIZE_ICON, p.ink2), text("send a picture").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                let to = self.current.and_then(|c| self.chat(c)).map(|c| c.peer.clone()).unwrap_or_default();
                card = card.push(text(format!("To {to}. Drop a file on the window, or choose one.")).size(TEXT_SM).color(p.ink2));
                card = card.push(text_input("path to a picture", &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                if let Some(n) = &self.attach_note {
                    card = card.push(text(n.clone()).size(TEXT_XS).color(p.ink3));
                }
                card = card.push(
                    row![
                        self.ibtn(CLOSE, "close", Some(Msg::DialogCancel)),
                        space().width(Fill),
                        self.ibtn(IMAGE, "choose a file", Some(Msg::AttachPick)),
                        self.pbtn(SEND, "send", Some(Msg::DialogOk)),
                    ]
                    .spacing(SPACE_2)
                    .align_y(iced::Center),
                );
            }
            Dialog::Safety => {
                let peer = self.current.and_then(|c| self.chat(c)).map(|c| c.peer.clone()).unwrap_or_default();
                card = card.push(row![icon(SHIELD, SIZE_ICON, p.ink2), text("safety numbers").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                card = card.push(text(format!("Compare these with {peer}, in person or on a call. If they match, nobody is in between.")).size(TEXT_SM).color(p.ink2));
                let numbers = self.core.safety_numbers(&peer);
                let mut rows = Column::new().spacing(6);
                if numbers.is_empty() {
                    rows = rows.push(text("no devices known yet").size(TEXT_SM).color(p.ink3));
                }
                for (device, number) in numbers {
                    // The number comes grouped in fives already; grouping it again cuts the groups in half.
                    let shown = if number.contains(' ') { number.clone() } else { number.as_bytes().chunks(5).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ") };
                    rows = rows.push(column![text(format!("device {device}")).size(TEXT_XS).color(p.ink3), text(shown).size(TEXT_SM).color(p.ink)].spacing(2));
                }
                card = card.push(scrollable(rows).height(180));
                card = card.push(row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].align_y(iced::Center));
            }
            Dialog::SignOut => {
                let who = self.me();
                card = card.push(row![icon(LOGOUT, SIZE_ICON, p.ink2), text("sign out").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                card = card.push(text(format!("Sign out of {who}? This device forgets its keys and every message it holds. Your account and your other devices keep theirs.")).size(TEXT_BASE).color(p.ink2));
                // Words, not two glyphs: the one that forgets this device's keys must not be an arrow someone has to
                // decode. These are the web client's words, so the two clients say the same thing.
                let cancel = button(container(text("Cancel").size(TEXT_BASE).color(p.ink2)).center_x(Fill)).on_press(Msg::DialogCancel).width(120).padding([8.0, 12.0]).style(move |_, s| btn_style(p, false, false, r_md(), s));
                let forget = button(container(text("Sign out and forget").size(TEXT_BASE).color(p.on_accent)).center_x(Fill)).on_press(Msg::SignOutNow).width(200).padding([8.0, 12.0]).style(move |_, s| btn_style(p, false, true, r_md(), s));
                card = card.push(row![space().width(Fill), cancel, forget].spacing(SPACE_2).align_y(iced::Center));
            }
            Dialog::DeleteAccount => {
                card = card.push(row![icon(TRASH, SIZE_ICON, p.danger), text("delete account").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                card = card.push(text("This deletes your account, your devices and your messages for good, on every device. Type your username to confirm.").size(TEXT_BASE).color(p.ink2));
                card = card.push(text_input("your username", &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                if let Some(why) = &self.dialog_error {
                    card = card.push(text(why.clone()).size(TEXT_SM).color(p.danger));
                }
                card = card.push(row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel)), self.pbtn(TRASH, "delete for good", Some(Msg::DialogOk))].spacing(SPACE_2).align_y(iced::Center));
            }
            Dialog::ChangePassword => {
                card = card.push(row![icon(LOCK, SIZE_ICON, p.ink2), text("change password").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                card = card.push(text_input("current password", &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).secure(true).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                card = card.push(text_input("new password", &self.pw_next).on_input(Msg::PwNext).on_submit(Msg::DialogOk).secure(true).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                if let Some(why) = &self.dialog_error {
                    card = card.push(text(why.clone()).size(TEXT_SM).color(p.danger));
                }
                card = card.push(row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel)), self.pbtn(CHECK, "save", Some(Msg::DialogOk))].spacing(SPACE_2).align_y(iced::Center));
            }
            Dialog::NewPhrase => {
                card = card.push(row![icon(LOCK, SIZE_ICON, p.ink2), text("new recovery phrase").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                card = card.push(text("This makes a new 12-word phrase and stops the old one working. Type your password to confirm.").size(TEXT_BASE).color(p.ink2));
                card = card.push(text_input("current password", &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).secure(true).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
                card = card.push(row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel)), self.pbtn(CHECK, "make phrase", Some(Msg::DialogOk))].spacing(SPACE_2).align_y(iced::Center));
            }
            Dialog::Image(id) => {
                card = card.push(row![icon(IMAGE, SIZE_ICON, p.ink2), text("image").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
                if let Some(h) = self.picture_of(*id) {
                    card = card.push(iced::widget::image(h).width(Fill).height(image_viewer_height(self.height)).content_fit(iced::ContentFit::Contain));
                } else {
                    card = card.push(text("That picture is no longer available.").size(TEXT_BASE).color(p.ink2));
                }
                card = card.push(row![space().width(Fill), button(text("download").size(TEXT_BASE).color(p.accent)).on_press(Msg::SaveImage(*id)).padding([6.0, 10.0]).style(move |_, st| btn_style(p, false, false, r_sm(), st)), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].spacing(SPACE_2).align_y(iced::Center));
            }
            Dialog::Settings => unreachable!(),
        }
        let card = container(card).style(move |_| container::Style { background: flat(p.surface), border: Border { radius: r_lg().into(), ..Default::default() }, shadow: iced::Shadow { color: Color { a: 0.35, ..Color::BLACK }, offset: iced::Vector::new(0.0, 16.0), blur_radius: 48.0 }, ..Default::default() });
        // A dialog is modal: any click outside it only closes it, nothing behind it runs. A refusal holds the card, so
        // this is a request to close rather than a close.
        mouse_area(container(mouse_area(card).on_press(Msg::Keep).on_right_press(Msg::Keep).on_middle_press(Msg::Keep)).center(Fill).style(move |_| fill(p.scrim)))
            .on_press(Msg::DialogOutside)
            .on_right_press(Msg::DialogOutside)
            .on_middle_press(Msg::DialogOutside)
            .into()
    }
}

/// Splits one markdown text run around an exact @username without changing the underlying text.
fn mention_parts(text: &str, username: &str) -> Vec<(String, bool)> {
    let needle = format!("@{}", username).to_ascii_lowercase();
    if needle.len() < 2 { return vec![(text.to_string(), false)]; }
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(found) = lower[cursor..].find(&needle) {
        let start = cursor + found;
        let end = start + needle.len();
        let before_ok = start == 0 || !lower.as_bytes()[start - 1].is_ascii_alphanumeric() && !matches!(lower.as_bytes()[start - 1], b'_' | b'.' | b'-');
        let after_ok = end == lower.len() || !lower.as_bytes()[end].is_ascii_alphanumeric() && !matches!(lower.as_bytes()[end], b'_' | b'.' | b'-');
        if !before_ok || !after_ok {
            if end > cursor { out.push((text[cursor..end].to_string(), false)); cursor = end; }
            continue;
        }
        if start > cursor { out.push((text[cursor..start].to_string(), false)); }
        out.push((text[start..end].to_string(), true));
        cursor = end;
    }
    if cursor < text.len() { out.push((text[cursor..].to_string(), false)); }
    if out.is_empty() { out.push((text.to_string(), false)); }
    out
}

fn image_viewer_height(window_height: f32) -> f32 {
    (window_height - 180.0).clamp(80.0, 560.0)
}

/// One row in a message's right-click menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuEntry {
    Reply,
    Edit,
    CopyText,
    CopyImage,
    SaveImage,
    Delete,
}

/// The rows of a message's right-click menu: reply and copy text for any message,
/// edit and delete for our own, copy and download of the picture for messages with one.
fn msg_menu_entries(mine: bool, picture: bool, deleted: bool) -> Vec<MenuEntry> {
    use MenuEntry::*;
    if deleted {
        return Vec::new();
    }
    let mut rows = vec![Reply];
    if mine {
        rows.push(Edit);
    }
    rows.push(CopyText);
    if picture {
        rows.push(CopyImage);
        rows.push(SaveImage);
    }
    if mine {
        rows.push(Delete);
    }
    rows
}

/// The list order, stated once for every client, and it has two halves. Order: the note to self first because it is the
/// note to self, then pinned chats, then the most recently active, and creation order inside a group when nothing is known
/// about a chat's activity. Activity: the core moves a chat's last activity from every message it sends or receives, so
/// the list reorders from the message that moved it; the server's value is taken on load and on reconnect, and the newer
/// timestamp wins, because the message is the artifact and the field is a summary of it.
fn chat_order(a: &kokogram_client_core::ChatInfo, b: &kokogram_client_core::ChatInfo) -> std::cmp::Ordering {
    (b.kind == ChatKind::SelfChat)
        .cmp(&(a.kind == ChatKind::SelfChat))
        .then_with(|| b.pinned.cmp(&a.pinned))
        .then_with(|| b.last_activity.cmp(&a.last_activity))
        .then_with(|| a.id.cmp(&b.id))
}

/// What a chat row draws for waiting messages: the count, and whether it is drawn quietly. Muting is about sound: a
/// What a presence dot may say, or `None` for no dot at all.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Presence {
    /// This app has no socket, so it knows nothing about anyone else. A fact about this machine, not about them.
    YouOffline,
    /// The core knows they are here.
    Here,
}

/// The phone's rule (android Chat.kt, `presenceDot`), in the same order: no socket means nothing is known about anyone
/// else, so a grey dot would be a claim about them made out of our own silence; and where nothing is known nothing is
/// drawn, because a dot that means nothing is worse than no dot.
/// What the core should treat as the chat being looked at: the open one, and only while this window has focus.
///
/// The core uses it for two things, and both are wrong if it is stale: a message in the chat being looked at is marked
/// read on the person's behalf, and every other chat is the one that raises a notification. A window in the background
/// that still claims a chat is looking at it sends a read receipt for a message nobody saw, and stays silent.
fn foreground_for(focused: bool, current: Option<i64>) -> Option<i64> {
    if focused { current } else { None }
}

fn presence(connected: bool, is_dm: bool, peer_online: bool) -> Option<Presence> {
    if !connected {
        return Some(Presence::YouOffline);
    }
    (is_dm && peer_online).then_some(Presence::Here)
}

/// muted chat still says how many messages are waiting, so an unread chat never looks empty.
fn unread_badge(unread: i64, muted: bool) -> Option<(String, bool)> {
    (unread > 0).then(|| (unread.to_string(), muted))
}

/// The pixel height of a right-click menu with `rows` rows.
fn menu_height(rows: usize) -> f32 {
    2.0 * SPACE_1 + CMENU_ROW * rows as f32
}

#[cfg(test)]
mod picture_refusal_tests {
    use super::{action_refusal, blocked_line, blocked_list_refusal, devices_line, draft_taken, notice_expires, outbox_state, picture_refusal, privacy_line, privacy_settled, send_refusal, BlockedLine, DevicesLine, PrivacyLine, NOTICE_TTL};
    use kokogram_client_core::CoreError;

    #[test]
    fn a_refused_message_says_so_and_is_not_drawn_as_sending() {
        assert_eq!(outbox_state(false, false, true), "sending", "a message on its way says sending");
        assert_eq!(outbox_state(true, false, true), "not sent", "a refused message is not still on its way");
        assert_eq!(outbox_state(false, true, true), "waiting", "a message waiting for someone's device is not on its way either");
        assert_ne!(outbox_state(false, true, true), outbox_state(false, false, true), "and it does not claim to be moving");
        assert!(!outbox_state(true, false, true).contains("tap"), "the reason does not point at itself: the control is the button beside it");
        // No link: the same sentence the web, Android and iOS rows carry, and not the blocked-by-a-reason "waiting", which
        // keeps its own words because a message that waits for a device cannot go even once the link is back.
        assert_eq!(outbox_state(false, false, false), "waiting for the connection");
        assert_eq!(outbox_state(false, true, false), "waiting", "a reason outranks the link");
        assert_eq!(outbox_state(true, false, false), "not sent", "and a refusal outranks both");
    }

    #[test]
    fn the_words_leave_the_composer_only_when_the_core_took_them() {
        let refused: Result<String, CoreError> = Err(CoreError::Invalid("message is longer than 4000 bytes".into()));
        assert!(!draft_taken(&refused), "a refused send leaves the words where the person can try again");
        let taken: Result<String, CoreError> = Ok("client-1".into());
        assert!(draft_taken(&taken), "a send the core took clears the field");
    }

    #[test]
    fn a_picture_that_could_not_reach_the_server_says_so_in_plain_words() {
        let e = CoreError::Network("http://127.0.0.1:18099/api/chats/3/messages: Connection refused (os error 111)".into());
        let said = picture_refusal(&e);
        assert_eq!(said, "that picture was not sent: the server could not be reached");
        assert!(!said.contains("http"), "the sentence carries no URL: {said}");
        assert!(!said.contains("os error"), "the sentence carries no errno: {said}");
    }

    #[test]
    fn a_picture_that_was_not_a_picture_keeps_the_servers_reason_and_names_what_works() {
        let e = CoreError::Invalid("That file is not a picture.".into());
        assert_eq!(
            picture_refusal(&e),
            "that picture was not sent: That file is not a picture. png, jpeg, webp, gif, bmp or tiff work here."
        );
    }

    #[test]
    fn an_unsupported_format_names_the_formats_that_work() {
        let e = CoreError::Invalid("That picture format is not supported.".into());
        let said = picture_refusal(&e);
        assert!(said.contains("png, jpeg, webp, gif, bmp or tiff work here"), "{said}");
    }

    #[test]
    fn a_switch_that_did_not_take_goes_back_and_says_why() {
        let before = (true, true, true);
        let asked = (true, true, false);
        let (shown, why) = privacy_settled(asked, before, &Err(CoreError::Network("http://127.0.0.1:18099/api/settings: Connection refused (os error 111)".into())));
        assert_eq!(shown, before, "the switch shows what the account still has");
        assert_eq!(why.as_deref(), Some("these settings did not change: the server could not be reached"));
    }

    #[test]
    fn a_switch_that_took_keeps_its_value_and_says_nothing() {
        let before = (true, true, true);
        let asked = (true, true, false);
        let (shown, why) = privacy_settled(asked, before, &Ok(()));
        assert_eq!(shown, asked);
        assert_eq!(why, None);
    }

    #[test]
    fn a_failed_ask_does_not_say_nobody_blocked() {
        let e = CoreError::Network("http://127.0.0.1:18099/api/blocks: Connection refused (os error 111)".into());
        let why = blocked_list_refusal(&e);
        assert_eq!(why, "could not ask the server who is blocked: the server could not be reached");
        let with_a_block = vec!["alice".to_string()];
        assert_eq!(blocked_line(true, Some(&why), &with_a_block), BlockedLine::Failed(why.clone()));
        assert_eq!(blocked_line(false, Some(&why), &[]), BlockedLine::Failed(why));
    }

    #[test]
    fn an_action_that_did_not_happen_keeps_the_servers_words_and_loses_the_transport() {
        let refused = CoreError::Server("wrong password".into());
        assert_eq!(action_refusal("the password was not changed", &refused), "the password was not changed: wrong password");
        let net = CoreError::Network("http://127.0.0.1:18099/api/password: Connection refused (os error 111)".into());
        let said = action_refusal("the account was not deleted", &net);
        assert!(!said.contains("http"), "{said}");
        assert!(!said.contains("os error"), "{said}");
    }

    #[test]
    fn a_notice_that_says_something_did_not_happen_does_not_close_itself() {
        use std::time::Duration;
        // The confirmation closes; the failure waits to be dismissed.
        assert!(notice_expires(false, Some(NOTICE_TTL + Duration::from_secs(1))));
        assert!(!notice_expires(true, Some(NOTICE_TTL + Duration::from_secs(60))));
        assert!(!notice_expires(false, Some(Duration::from_secs(1))));
        assert!(!notice_expires(false, None));
    }

    #[test]
    fn a_revoke_that_did_not_happen_says_so_without_the_transport() {
        let e = CoreError::Network("http://127.0.0.1:18099/api/devices/revoke: Connection refused (os error 111)".into());
        let said = format!("that device was not revoked: {}", super::plain_reason(&e));
        assert!(said.starts_with("that device was not revoked: "));
        assert!(!said.contains("http"), "{said}");
        let all = format!("the other devices were not revoked: {}", super::plain_reason(&e));
        assert!(all.starts_with("the other devices were not revoked: "));
        assert!(!all.contains("os error"), "{all}");
    }

    #[test]
    fn a_message_the_core_refused_says_so_without_the_transport() {
        let long = CoreError::Invalid("message is longer than 4000 bytes".into());
        assert_eq!(send_refusal(&long), "that message was not sent: message is longer than 4000 bytes");

        let net = CoreError::Network("http://127.0.0.1:18099/api/x: Connection refused (os error 111)".into());
        let said = send_refusal(&net);
        assert!(said.starts_with("that message was not sent: "));
        assert!(!said.contains("http"), "{said}");
        assert!(!said.contains("os error"), "{said}");
    }

    #[test]
    fn a_failed_privacy_ask_does_not_draw_the_switches_as_the_accounts() {
        let why = "could not ask the server which settings this account has: the server could not be reached";
        assert_eq!(privacy_line(false, Some(why)), PrivacyLine::Failed(why.to_string()));
        assert_eq!(privacy_line(true, Some(why)), PrivacyLine::Failed(why.to_string()));
        assert_eq!(privacy_line(false, None), PrivacyLine::Asking);
        assert_eq!(privacy_line(true, None), PrivacyLine::Known);
    }

    #[test]
    fn a_failed_device_ask_does_not_say_no_devices_are_linked() {
        let why = "could not ask the server which devices are linked: the server could not be reached";
        // Failed with an empty list is the shipped defect: the card was a heading with nothing under it.
        assert_eq!(devices_line(false, Some(why), 0), DevicesLine::Failed(why.to_string()));
        // Failed with an earlier list still on screen keeps the sentence above that list.
        assert_eq!(devices_line(true, Some(why), 2), DevicesLine::Failed(why.to_string()));
        // No answer yet is not "none linked" either.
        assert_eq!(devices_line(false, None, 0), DevicesLine::Asking);
        // Only an answer from the server lets the list speak for itself.
        assert_eq!(devices_line(true, None, 2), DevicesLine::Known(2));
        assert_eq!(devices_line(true, None, 0), DevicesLine::Known(0));
    }

    #[test]
    fn nobody_blocked_is_only_said_when_the_server_said_it() {
        assert_eq!(blocked_line(true, None, &[]), BlockedLine::Empty);
        assert_eq!(blocked_line(false, None, &[]), BlockedLine::Asking);
        assert_eq!(blocked_line(true, None, &["alice".to_string()]), BlockedLine::Listed);
    }

    #[test]
    fn a_reason_that_is_not_about_the_file_does_not_lecture_about_formats() {
        let e = CoreError::Network("http://127.0.0.1:18099/x: Connection refused (os error 111)".into());
        assert_eq!(picture_refusal(&e), "that picture was not sent: the server could not be reached");
    }
}

#[cfg(test)]
mod flag_refusal_tests {
    use super::flag_refusal;
    use kokogram_client_core::CoreError;

    #[test]
    fn a_mute_that_failed_says_it_is_not_muted() {
        let e = CoreError::Network("http://127.0.0.1:18099/api/chats/4/settings: Connection refused (os error 111)".into());
        let said = flag_refusal(1, true, &e);
        assert_eq!(said, "this chat is not muted: the server could not be reached");
        assert!(!said.contains("http"), "{said}");
    }

    #[test]
    fn an_unpin_that_failed_says_it_is_still_pinned() {
        let e = CoreError::Busy;
        assert_eq!(flag_refusal(0, false, &e), "this chat is still pinned: the client was busy");
    }

    #[test]
    fn each_of_the_three_has_its_own_words_both_ways() {
        let e = CoreError::Server("nope".into());
        assert_eq!(flag_refusal(0, true, &e), "this chat is not pinned: nope");
        assert_eq!(flag_refusal(1, false, &e), "this chat is still muted: nope");
        assert_eq!(flag_refusal(2, true, &e), "this chat is not archived: nope");
        assert_eq!(flag_refusal(2, false, &e), "this chat is still archived: nope");
    }
}

#[cfg(test)]
mod block_refusal_tests {
    use super::block_refusal;

    use kokogram_client_core::CoreError;

    #[test]
    fn a_refused_block_says_the_person_is_not_blocked() {
        let e = CoreError::Server("you cannot message this person".into());
        assert_eq!(block_refusal("alice", true, &e), "alice is not blocked: you cannot message this person");
    }

    #[test]
    fn a_refused_unblock_says_they_are_still_blocked() {
        let e = CoreError::Internal("db locked".into());
        assert_eq!(block_refusal("alice", false, &e), "alice is still blocked: something went wrong on this device");
    }

    #[test]
    fn a_transport_failure_does_not_put_a_url_in_front_of_the_person() {
        let e = CoreError::Network("http://127.0.0.1:18099/api/users/alice/block: Connection Failed: Connect error: Connection refused (os error 111)".into());
        let said = block_refusal("alice", true, &e);
        assert_eq!(said, "alice is not blocked: the server could not be reached");
        assert!(!said.contains("http"), "{said}");
    }
}

#[cfg(test)]
mod member_refusal_tests {
    use super::member_refusal;

    #[test]
    fn a_name_that_is_not_a_member_is_said_in_those_words() {
        assert_eq!(member_refusal(Some("alice"), "not found"), "alice is not in this group");
    }

    #[test]
    fn a_refusal_with_no_name_says_that_person_rather_than_nobody() {
        assert_eq!(member_refusal(None, "not found"), "that person is not in this group");
    }

    #[test]
    fn a_sentence_from_the_server_keeps_its_words_and_gains_the_name() {
        assert_eq!(member_refusal(Some("alice"), "only the group owner can do that"), "alice was not removed: only the group owner can do that");
        assert_eq!(member_refusal(None, "only the group owner can do that"), "only the group owner can do that");
    }
}

#[cfg(test)]
mod panel_tests {
    use super::*;

    /// The event stream is keyed by the core's identity. Keying it by anything that changes
    /// between two views rebuilds the stream, and every rebuild re-announces a connection that
    /// never dropped: 1012 of them in a 35 second drive, and a toast that could not survive a frame.
    #[test]
    fn the_event_stream_key_is_the_core_and_not_where_its_handle_sits() {
        use std::collections::hash_map::DefaultHasher;
        let dir = std::env::temp_dir().join(format!("kokogram-corekey-{}", std::process::id()));
        let path = dir.to_str().expect("a temp path");
        let core = Core::open(Some(path), false).expect("a core");
        let other = Core::open(Some(path), false).expect("a second core");
        let hash = |k: &CoreKey| {
            let mut h = DefaultHasher::new();
            k.hash(&mut h);
            h.finish()
        };
        let mut identity = DefaultHasher::new();
        core.id().hash(&mut identity);
        assert_eq!(hash(&CoreKey(core.clone())), identity.finish(), "the key is the core's identity, not the address of the value built beside it");
        assert_eq!(hash(&CoreKey(core.clone())), hash(&CoreKey(core.clone())), "two handles on one core are one subscription");
        assert_ne!(hash(&CoreKey(core)), hash(&CoreKey(other)), "two cores are two subscriptions");
    }

    #[test]
    fn image_viewer_keeps_the_controls_inside_short_windows() {
        assert_eq!(image_viewer_height(604.0), 424.0);
        assert_eq!(image_viewer_height(480.0), 300.0);
        assert_eq!(image_viewer_height(800.0), 560.0);
        assert_eq!(image_viewer_height(120.0), 80.0);
    }

    #[test]
    fn the_chat_list_order_is_self_then_pinned_then_the_most_recent() {
        let chat = |id: i64, kind: ChatKind, pinned: bool, activity: i64| kokogram_client_core::ChatInfo {
            id,
            kind,
            peer: format!("p{id}"),
            pinned,
            muted: false,
            archived: false,
            owner: None,
            members: vec![],
            last_activity: activity,
        };
        let mut list = vec![
            chat(1, ChatKind::Dm, false, 100),
            chat(2, ChatKind::SelfChat, false, 50),
            chat(3, ChatKind::Dm, false, 900),
            chat(4, ChatKind::Dm, true, 10),
            chat(5, ChatKind::Dm, false, 0),
        ];
        list.sort_by(|a, b| chat_order(a, b));
        assert_eq!(
            list.iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![2, 4, 3, 1, 5],
            "note to self, then pinned, then the most recently active, and creation order for a chat with no activity"
        );
    }

    #[test]
    fn a_window_in_the_background_is_not_looking_at_a_chat() {
        // The core marks a message read when the chat is being looked at, and stays quiet about it. A window that still
        // claims its open chat after it lost focus sends a read receipt for a message nobody saw and never notifies.
        assert_eq!(foreground_for(true, Some(7)), Some(7));
        assert_eq!(foreground_for(false, Some(7)), None);
        assert_eq!(foreground_for(true, None), None);
        assert_eq!(foreground_for(false, None), None);
    }

    #[test]
    fn a_dropped_socket_says_you_are_offline_rather_than_calling_everyone_offline() {
        // The list used to draw a grey dot for every chat, so losing the socket made every person in it look gone. What
        // is true is that this machine has no connection; a dot is drawn only for someone the core says is here.
        assert_eq!(presence(false, true, true), Some(Presence::YouOffline));
        assert_eq!(presence(false, true, false), Some(Presence::YouOffline));
        assert_eq!(presence(true, true, true), Some(Presence::Here));
        assert_eq!(presence(true, true, false), None, "nothing is known about someone the server does not list");
        assert_eq!(presence(true, false, true), None, "a group is not a person who can be around");
    }

    #[test]
    fn a_muted_chat_keeps_its_unread_count() {
        assert_eq!(unread_badge(3, true), Some(("3".to_string(), true)));
        assert_eq!(unread_badge(3, false), Some(("3".to_string(), false)));
        assert_eq!(unread_badge(0, true), None, "muting is not a reason to draw a zero");
    }

    #[test]
    fn the_message_menu_offers_picture_actions_only_for_pictures() {
        use MenuEntry::*;
        assert_eq!(msg_menu_entries(false, false, false), vec![Reply, CopyText]);
        assert_eq!(msg_menu_entries(true, false, false), vec![Reply, Edit, CopyText, Delete]);
        assert_eq!(msg_menu_entries(false, true, false), vec![Reply, CopyText, CopyImage, SaveImage]);
        assert_eq!(msg_menu_entries(true, true, false), vec![Reply, Edit, CopyText, CopyImage, SaveImage, Delete]);
        assert!(msg_menu_entries(true, true, true).is_empty());
    }

    #[test]
    fn the_message_menu_grows_with_its_rows() {
        assert_eq!(menu_height(4), 2.0 * SPACE_1 + CMENU_ROW * 4.0);
        assert!(menu_height(6) > menu_height(4));
    }

    #[test]
    fn message_times_are_read_as_seconds() {
        assert_eq!(hhmm_in(0, &chrono::Utc), "00:00");
        assert_eq!(hhmm_in(1_796_050_500, &chrono::Utc), "14:55");
        assert_eq!(hhmm_in(1_796_050_500, &chrono::FixedOffset::east_opt(3600).unwrap()), "15:55");
    }

    #[test]
    fn dates() {
        assert_eq!(ymd(0), "1970-01-01");
        assert_eq!(ymd(1_795_824_000_000), "2026-11-28");
        assert_eq!(ymd(951_782_400_000), "2000-02-29");
    }

    #[test]
    fn panels_file_is_clamped_and_defaults() {
        let d = std::env::temp_dir().join(format!("kokogram-panels-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(load_panels(&d), (SIZE_LIST, true));
        std::fs::write(d.join("panels"), "9999 0\n").unwrap();
        assert_eq!(load_panels(&d), (PANEL_MAX, false));
        let _ = std::fs::remove_dir_all(&d);
    }
}
