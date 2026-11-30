use crate::anim::Tween;
use crate::appearance::{self, hex, parse_hex, r_lg, r_md, r_row, r_sm, Appearance, Shape, PRESETS};
use crate::design::{self, Palette, Theme as DTheme, *};
use crate::icons::*;
use crate::identity::{mix, slot, user_color, GLYPHS};
use crate::tokens::{layout_for, Layout};
use kokogram_client_core::{Core, CoreError, Event, Message, Role, ServerIcon, ServerInfo, State, ICON_FONTS};
use kokogram_client_core::update;
use iced::font::Weight;
use iced::widget::{button, column, container, mouse_area, row, scrollable, Row, space, stack, text, text_input, tooltip, Column};
use iced::{Background, Border, Color, Element, Fill, Font, Length, Point, Size, Subscription, Task, Theme};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const FONT_REGULAR: &[u8] = include_bytes!("../assets/PaperMono-Regular.subset.ttf");
const FONT_MEDIUM: &[u8] = include_bytes!("../assets/PaperMono-Medium.subset.ttf");
const FAMILY: Font = Font::with_name("Paper Mono");
const MEDIUM: Font = Font { weight: Weight::Medium, ..Font::with_name("Paper Mono") };
/// Rows rendered at once. Scrolling to the top grows the window and pages older history in.
const WINDOW_STEP: usize = 60;
/// Error toasts close themselves after this long.
const NOTICE_TTL: Duration = Duration::from_secs(8);
const TYPING_TTL: Duration = Duration::from_secs(5);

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
    let dir = base.join("kokogram");
    // Rename migration: the old config dir (login, drafts, cache) moves over once.
    match kokogram_core::migrate_legacy_path(&base.join("cord"), &dir) {
        Ok(true) => eprintln!("kokogram: moved {}/cord to {}", base.display(), dir.display()),
        Ok(false) => {}
        Err(e) => eprintln!("kokogram: could not move the old cord config dir: {e}"),
    }
    dir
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
            ..Default::default()
        })
        .window_size(Size::new(1100.0, 720.0))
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
    Channels,
    Messages,
    Members,
}

#[derive(Debug, Clone, PartialEq)]
enum Dialog {
    NewServer,
    JoinServer,
    NewChannel(i64),
    NewDm,
    Invite(String),
    Search,
    Appearance,
    ServerSettings(i64),
    RenameChannel(i64),
    DeleteChannel(i64),
    LeaveServer(i64),
    DeleteServer(i64),
    NewCategory(i64),
    RenameCategory(i64),
}

/// Lets iced restart the event subscription only when the core instance changes (never).
#[derive(Clone)]
struct CoreKey(Core);

impl Hash for CoreKey {
    fn hash<H: Hasher>(&self, h: &mut H) {
        0u8.hash(h);
    }
}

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
    // sign-in form
    server_in: String,
    user_in: String,
    pass_in: String,
    registering: bool,
    busy: bool,
    // view of the core
    state: Option<State>,
    online: bool,
    sel_server: Option<i64>,
    current: Option<i64>,
    msgs: Vec<Message>,
    window: usize,
    loading_older: bool,
    typing: Vec<(i64, String, Instant)>,
    selected_msg: Option<i64>,
    // composer
    input: String,
    reply: Option<i64>,
    editing: Option<i64>,
    // chrome
    pane: Pane,
    members_open: bool,
    chan_open: bool,
    chan_w: f32,
    mem_w: f32,
    drag: Option<Grip>,
    member_info: Option<Result<kokogram_client_core::MemberInfo, String>>,
    width: f32,
    height: f32,
    /// Where the context menu opens: the pointer position when the message was right-clicked.
    menu_at: Point,
    /// Server whose settings a sub-dialog (rename, delete, new category) was opened from; closing it returns there.
    back_to: Option<i64>,
    /// Channel whose category picker is open in server settings.
    cat_menu: Option<i64>,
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
    member_menu: Option<String>,
    msg_menu: Option<i64>,
    hl: Tween,
    /// Smooth scroll to a quoted message: eased distance from the bottom, and the last offset the list reported.
    jump: Tween,
    jumping: bool,
    scroll_off: f32,
    dialog: Option<Dialog>,
    dialog_text: String,
    dm_hits: Vec<String>,
    set_name: String,
    set_letter: String,
    set_font: &'static str,
    set_fg: String,
    set_bg: String,
    results: Vec<Message>,
    notice: Option<String>,
    notice_since: Option<Instant>,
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
    Submit,
    Authed(Result<(), CoreError>),
    SignOut,
    SelServer(Option<i64>),
    Open(i64),
    CycleChannel(i32),
    Opened(Result<Vec<Message>, CoreError>),
    Older(Result<Vec<Message>, CoreError>),
    Pane(Pane),
    ToggleMembers,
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
    Select(i64),
    JumpTo(i64),
    JumpAt(Option<f32>),
    Reply(i64),
    Edit(i64),
    Delete(i64),
    CancelCompose,
    Scrolled(f32),
    OpenDialog(Dialog),
    DialogIn(String),
    DialogOk,
    DialogCancel,
    NewInvite(i64),
    Done(Result<(), CoreError>),
    Dm(Result<i64, CoreError>),
    Invite(Result<String, CoreError>),
    Admin(i64, String, bool),
    Kick(i64, String),
    DeleteCategory(i64),
    Cmd(Result<String, String>),
    JoinCode(String),
    /// Opens or closes the category picker for one channel in server settings.
    CategoryMenu(Option<i64>),
    SetCategory(i64, Option<i64>),
    Tick,
    MemberMenu(Option<String>),
    /// A clicked link in a message: an http(s) address opens in the browser, anything else is a member name.
    Link(String),
    ToggleChannels,
    GripDown(Grip),
    GripMove(iced::Point),
    GripUp,
    GripCollapse(Grip),
    Info(Result<kokogram_client_core::MemberInfo, CoreError>),
    CopyName(String),
    MessageUser(String),
    DismissNotice,
    ClearSelect,
    DmHits(String, Vec<String>),
    OpenSettings(i64),
    PickMention(String),
    OpenDialogPrefill(Dialog, String),
    SetName(String),
    SetLetter(String),
    SetFont(&'static str),
    SetFg(String),
    SetBg(String),
    SaveSettings(i64),
    ClearIcon(i64),
    PickDm(String),
    MsgMenu(Option<i64>),
    CopyText(String),
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Grip {
    Channels,
    Members,
}

const PANEL_MIN: f32 = 140.0;
const PANEL_MAX: f32 = 360.0;
const MSG_MIN: f32 = 320.0;
const GRIP_W: f32 = 6.0;
const TIME_W: f32 = 38.0;

/// Panel sizes and open state, kept in the data dir: `channels_w members_w channels_open members_open`.
fn load_panels(dir: &std::path::Path) -> (f32, f32, bool, bool) {
    let t = std::fs::read_to_string(dir.join("panels")).unwrap_or_default();
    let v: Vec<&str> = t.split_whitespace().collect();
    let f = |i: usize, d: f32| v.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(d).clamp(PANEL_MIN, PANEL_MAX);
    let b = |i: usize| v.get(i).map(|x| *x != "0").unwrap_or(true);
    (f(0, SIZE_LIST), f(1, SIZE_MEMBERS), b(2), b(3))
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn ymd(ms: i64) -> String {
    let (y, m, d) = civil(ms.div_euclid(86_400_000));
    format!("{y}-{m:02}-{d:02}")
}

fn hhmm(ms: i64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60)
}

/// The 12-hex code from a "... with invite code <code>" message.
fn invite_code(content: &str) -> Option<String> {
    let rest = content.split(" with invite code ").nth(1)?;
    let code: String = rest.chars().take(12).collect();
    (code.len() == 12 && code.chars().all(|c| c.is_ascii_hexdigit())).then_some(code)
}

fn err(e: CoreError) -> String {
    e.to_string()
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
        let app = App {
            tray_on: false,
            signed_in: info.is_some(),
            server_in: info.map(|i| i.server).unwrap_or_else(|| "http://127.0.0.1:8080".into()),
            state: core.state(),
            online: false,
            core,
            user_in: String::new(),
            pass_in: String::new(),
            registering: false,
            busy: false,
            sel_server: None,
            current: None,
            msgs: vec![],
            window: WINDOW_STEP,
            loading_older: false,
            typing: vec![],
            selected_msg: None,
            input: String::new(),
            reply: None,
            editing: None,
            pane: Pane::Channels,
            members_open: panels.3,
            chan_open: panels.2,
            chan_w: panels.0,
            mem_w: panels.1,
            drag: None,
            member_info: None,
            width: 1100.0,
            height: 720.0,
            menu_at: Point::ORIGIN,
            back_to: None,
            cat_menu: None,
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
            member_menu: None,
            msg_menu: None,
            jump: Tween::new(0.0, MS_UI, EASE_OUT),
            jumping: false,
            scroll_off: 0.0,
            hl: Tween::new(0.0, if kokogram_core::env_var_os("KOKOGRAM_REDUCED_MOTION").is_some() { 0 } else { MS_UI }, EASE_IN_OUT),
            dialog: None,
            dialog_text: String::new(),
            dm_hits: Vec::new(),
            set_name: String::new(),
            set_letter: String::new(),
            set_font: "sans",
            set_fg: "#ffffff".into(),
            set_bg: "#3a4a6a".into(),
            results: vec![],
            notice: None,
            notice_since: None,
        };
        let mut app = app;
        let mut t = Task::batch([app.first_channel(), app.sync_pull(), Task::done(Msg::TrayInit)]);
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
        Task::perform(async move { core.appearance_set(ap.theme.name(), ap.shape.name(), &accent).await }, |_| Msg::Tick)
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

    fn save_panels(&self) {
        let _ = std::fs::write(data_dir().join("panels"), format!("{} {} {} {}\n", self.chan_w, self.mem_w, u8::from(self.chan_open), u8::from(self.members_open)));
    }

    /// Effective (channels, members) widths: clamped so the message column keeps at least MSG_MIN.
    fn panel_w(&self) -> (f32, f32) {
        let desktop = self.layout() == Layout::Desktop;
        let avail = (self.width - SIZE_RAIL - MSG_MIN).max(2.0 * PANEL_MIN);
        let mut mem = if desktop && self.members_open && self.sel_server.is_some() { self.mem_w.clamp(PANEL_MIN, PANEL_MAX) } else { 0.0 };
        let mut chan = if self.chan_open { self.chan_w.clamp(PANEL_MIN, PANEL_MAX) } else { 0.0 };
        if chan + mem > avail {
            if chan > 0.0 {
                chan = (avail - mem).max(PANEL_MIN);
            }
            if chan + mem > avail {
                mem = (avail - chan).max(PANEL_MIN);
            }
        }
        (chan, mem)
    }

    /// Width of the author column: the longest author in the open channel, capped at 16 characters.
    fn who_w(&self) -> f32 {
        let n = self.msgs.iter().filter(|m| !m.deleted).map(|m| m.author.chars().count()).max().unwrap_or(4).clamp(3, 16);
        (n as f32 * 8.2 + 4.0).ceil()
    }

    fn gutter(&self) -> f32 {
        if self.touch() { 0.0 } else { TIME_W + self.who_w() + 2.0 * SPACE_2 }
    }

    fn layout(&self) -> Layout {
        layout_for(self.width)
    }

    fn server(&self) -> Option<&ServerInfo> {
        let id = self.sel_server?;
        self.state.as_ref()?.servers.iter().find(|s| s.id == id)
    }

    fn server_of_channel(&self, cid: i64) -> Option<&ServerInfo> {
        self.state.as_ref()?.servers.iter().find(|s| s.channels.iter().any(|c| c.id == cid))
    }

    fn channel_name(&self, id: i64) -> String {
        let Some(st) = &self.state else { return String::new() };
        for s in &st.servers {
            if let Some(c) = s.channels.iter().find(|c| c.id == id) {
                return c.name.clone();
            }
        }
        st.dms.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default()
    }

    /// Picks the first channel when nothing is open yet.
    fn first_channel(&mut self) -> Task<Msg> {
        if self.current.is_some() {
            return Task::none();
        }
        if self.sel_server.is_none() {
            self.sel_server = self.state.as_ref().and_then(|s| s.servers.first()).map(|s| s.id);
        }
        let ch = self.server().and_then(|s| s.channels.first()).map(|c| c.id);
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
        self.core.set_foreground(Some(ch));
        if self.layout() == Layout::Phone {
            self.pane = Pane::Messages;
        }
        let core = self.core.clone();
        Task::perform(async move { core.page(ch, None, WINDOW_STEP).await }, Msg::Opened)
    }

    fn refresh_msgs(&mut self) {
        if let Some(ch) = self.current {
            self.msgs = self.core.cached(ch, None, self.window);
        }
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        let closes_menu = matches!(msg, Msg::Reply(_) | Msg::Edit(_) | Msg::Delete(_));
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
            Msg::ToggleRegister => self.registering = !self.registering,
            Msg::Submit => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.notice = None;
                let (core, s, u, p, r) = (self.core.clone(), self.server_in.trim().to_string(), self.user_in.clone(), self.pass_in.clone(), self.registering);
                return Task::perform(async move { core.sign_in(s, u, p, r).await }, Msg::Authed);
            }
            Msg::Authed(r) => {
                self.busy = false;
                match r {
                    Ok(()) => {
                        self.signed_in = true;
                        self.pass_in.clear();
                        self.state = self.core.state();
                        return Task::batch([self.first_channel(), self.sync_pull()]);
                    }
                    Err(e) => self.notice = Some(err(e)),
                }
            }
            Msg::SignOut => {
                let core = self.core.clone();
                return Task::perform(async move { core.sign_out().await }, Msg::Done);
            }
            Msg::SelServer(s) => {
                self.sel_server = s;
                if self.layout() == Layout::Phone {
                    self.pane = Pane::Channels;
                    return Task::none();
                }
                let first = match s {
                    Some(_) => self.server().and_then(|x| x.channels.first()).map(|c| c.id),
                    None => self.state.as_ref().and_then(|st| st.dms.first()).map(|c| c.id),
                };
                match first {
                    Some(ch) => return self.open(ch),
                    None => {
                        // Nothing to show in this list: do not keep the previous list's chat open.
                        self.current = None;
                        self.msgs.clear();
                        self.selected_msg = None;
                        self.reply = None;
                        self.editing = None;
                        self.core.set_foreground(None);
                    }
                }
            }
            Msg::Open(ch) => return self.open(ch),
            Msg::CycleChannel(step) => {
                let ids: Vec<i64> = self.server().map(|s| s.channels.iter().map(|c| c.id).collect()).unwrap_or_default();
                if !ids.is_empty() && self.dialog.is_none() {
                    let at = self.current.and_then(|c| ids.iter().position(|i| *i == c));
                    let next = match at {
                        Some(i) => (i as i32 + step).rem_euclid(ids.len() as i32) as usize,
                        None => 0,
                    };
                    return self.open(ids[next]);
                }
            }
            Msg::Opened(r) => match r {
                Ok(_) => self.refresh_msgs(),
                Err(e) => self.notice = Some(err(e)),
            },
            Msg::Older(r) => {
                self.loading_older = false;
                match r {
                    Ok(list) => {
                        self.window += list.len().max(1);
                        self.refresh_msgs();
                    }
                    Err(e) => self.notice = Some(err(e)),
                }
            }
            Msg::Pane(p) => self.pane = p,
            Msg::ToggleMembers => {
                self.members_open = !self.members_open;
                self.save_panels();
            }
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
                Err(e) => self.notice = Some(format!("Could not change start with computer: {e}")),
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
                self.input = v;
                self.selected_msg = None;
                // The @ popup changes the layout above the composer; keep typing in the composer.
                if self.mention_token().is_some() {
                    return iced::widget::operation::focus("composer");
                }
            }
            Msg::PickMention(name) => {
                self.complete_mention(&name);
                return iced::widget::operation::focus("composer");
            }
            Msg::Send => {
                // With the @ popup open, Enter completes the first match instead of sending.
                if self.editing.is_none() {
                    if let Some(first) = self.mention_candidates().into_iter().next() {
                        self.complete_mention(&first);
                        return iced::widget::operation::focus("composer");
                    }
                }
                let (Some(ch), content) = (self.current, self.input.trim().to_string()) else { return Task::none() };
                if content.is_empty() {
                    return Task::none();
                }
                if content.starts_with('/') && self.editing.is_none() {
                    self.input.clear();
                    return self.slash(&content, ch);
                }
                let res = match self.editing.take() {
                    Some(id) => self.core.edit(id, &content),
                    None => self.core.send(ch, &content, self.reply.take()).map(|_| ()),
                };
                match res {
                    Ok(()) => {
                        self.input.clear();
                        self.reply = None;
                    }
                    Err(e) => self.notice = Some(err(e)),
                }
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
            Msg::Delete(id) => {
                self.selected_msg = None;
                if let Err(e) = self.core.delete(id) {
                    self.notice = Some(err(e));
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
                if y <= 2.0 && !self.loading_older {
                    if let (Some(ch), Some(first)) = (self.current, self.msgs.first().map(|m| m.id)) {
                        if self.msgs.len() >= self.window {
                            self.loading_older = true;
                            let core = self.core.clone();
                            return Task::perform(async move { core.page(ch, Some(first), WINDOW_STEP).await }, Msg::Older);
                        }
                    }
                }
            }
            Msg::OpenDialog(d) => {
                self.dialog_text.clear();
                self.results.clear();
                self.dm_hits.clear();
                let focus = d != Dialog::Appearance && !matches!(d, Dialog::Invite(_));
                self.back_to = self.settings_origin();
                self.dialog = Some(d);
                if focus {
                    return iced::widget::operation::focus("dialog-input");
                }
            }
            Msg::DialogIn(v) => {
                if self.dialog == Some(Dialog::Search) {
                    self.results = self.core.search(&v, None, self.sel_server, 30);
                }
                let ask = self.dialog == Some(Dialog::NewDm) && !v.trim().trim_start_matches('@').is_empty();
                self.dialog_text = v.clone();
                if ask {
                    let core = self.core.clone();
                    return Task::perform(async move { let h = core.search_users(&v).await; (v, h) }, |(q, h)| Msg::DmHits(q, h));
                }
                self.dm_hits.clear();
            }
            Msg::DmHits(q, h) => {
                if q == self.dialog_text {
                    self.dm_hits = h;
                }
            }
            Msg::OpenDialogPrefill(d, text) => {
                self.dialog_text = text;
                self.back_to = self.settings_origin();
                self.dialog = Some(d);
                return iced::widget::operation::focus("dialog-input");
            }
            Msg::OpenSettings(sid) => {
                if let Some(s) = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == sid)) {
                    self.set_name = s.name.clone();
                    match &s.icon {
                        Some(i) => {
                            self.set_letter = i.letter.clone();
                            self.set_font = ICON_FONTS.iter().copied().find(|f| *f == i.font).unwrap_or("sans");
                            self.set_fg = i.fg.clone();
                            self.set_bg = i.bg.clone();
                        }
                        None => {
                            self.set_letter = s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                            self.set_font = "sans";
                            self.set_fg = "#ffffff".into();
                            self.set_bg = "#3a4a6a".into();
                        }
                    }
                    self.back_to = None;
                    self.dialog = Some(Dialog::ServerSettings(sid));
                }
            }
            Msg::SetName(v) => self.set_name = v,
            Msg::SetLetter(v) => self.set_letter = v.chars().last().map(|c| c.to_string()).unwrap_or_default(),
            Msg::SetFont(f) => self.set_font = f,
            Msg::SetFg(v) => self.set_fg = v,
            Msg::SetBg(v) => self.set_bg = v,
            Msg::ClearIcon(sid) => {
                let core = self.core.clone();
                return Task::perform(async move { core.update_server(sid, None, Some(None)).await }, Msg::Done);
            }
            Msg::SaveSettings(sid) => {
                let icon = ServerIcon { letter: self.set_letter.clone(), font: self.set_font.into(), fg: self.set_fg.trim().to_lowercase(), bg: self.set_bg.trim().to_lowercase() };
                let name = self.set_name.trim().to_string();
                let core = self.core.clone();
                self.dialog = None;
                return Task::perform(async move { core.update_server(sid, Some(name), Some(Some(icon))).await }, Msg::Done);
            }
            Msg::PickDm(name) => {
                self.dialog = None;
                let core = self.core.clone();
                return Task::perform(async move { core.open_dm(&name).await }, Msg::Dm);
            }
            Msg::DialogCancel => self.close_dialog(),
            Msg::MsgMenu(m) => {
                self.msg_menu = m;
                self.menu_at = pointer();
            }
            Msg::CopyText(t) => {
                self.msg_menu = None;
                return iced::clipboard::write(t);
            }
            Msg::ClearSelect => self.selected_msg = None,
            Msg::DismissNotice => {
                self.notice = None;
                self.notice_since = None;
            }
            // Answered at the top of this function.
            Msg::TrayInit | Msg::Tray(_) | Msg::CloseRequested(_) => {}
            // Esc closes the topmost layer: member card, then dialog, then the error toast.
            Msg::Escape => {
                if self.cat_menu.is_some() {
                    self.cat_menu = None;
                } else if self.msg_menu.is_some() {
                    self.msg_menu = None;
                } else if self.member_menu.is_some() {
                    self.member_menu = None;
                } else if self.dialog.is_some() {
                    self.close_dialog();
                } else if self.notice.is_some() {
                    self.notice = None;
                    self.notice_since = None;
                } else if self.selected_msg.is_some() {
                    self.selected_msg = None;
                }
            }
            Msg::NewInvite(sid) => {
                let core = self.core.clone();
                return Task::perform(async move { core.create_invite(sid).await }, Msg::Invite);
            }
            Msg::Invite(r) => match r {
                Ok(code) => self.dialog = Some(Dialog::Invite(code)),
                Err(e) => self.notice = Some(err(e)),
            },
            Msg::DialogOk => {
                if let Some(Dialog::DeleteChannel(cid)) = self.dialog {
                    self.close_dialog();
                    let core = self.core.clone();
                    return Task::perform(async move { core.delete_channel(cid).await }, Msg::Done);
                }
                if let Some(Dialog::LeaveServer(sid)) = self.dialog {
                    self.dialog = None;
                    self.back_to = None;
                    let core = self.core.clone();
                    return Task::perform(async move { core.leave_server(sid).await }, Msg::Done);
                }
                if let Some(Dialog::DeleteServer(sid)) = self.dialog {
                    let name = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == sid)).map(|s| s.name.clone()).unwrap_or_default();
                    if self.dialog_text != name {
                        return Task::none();
                    }
                    self.dialog = None;
                    self.back_to = None;
                    let core = self.core.clone();
                    return Task::perform(async move { core.delete_server(sid, &name).await }, Msg::Done);
                }
                let v = self.dialog_text.trim().to_string();
                if v.is_empty() {
                    return Task::none();
                }
                let v = if matches!(self.dialog, Some(Dialog::NewDm)) { v.trim_start_matches('@').to_string() } else { v };
                let core = self.core.clone();
                let back = self.back_to.take();
                let task = match self.dialog.take() {
                    Some(Dialog::NewServer) => Task::perform(async move { core.create_server(&v).await.map(|_| ()) }, Msg::Done),
                    Some(Dialog::JoinServer) => Task::perform(async move { core.join_server(&v).await.map(|_| ()) }, Msg::Done),
                    Some(Dialog::NewChannel(sid)) => Task::perform(async move { core.create_channel(sid, &v).await.map(|_| ()) }, Msg::Done),
                    Some(Dialog::NewCategory(sid)) => Task::perform(async move { core.create_category(sid, &v).await }, Msg::Done),
                    Some(Dialog::RenameCategory(id)) => Task::perform(async move { core.rename_category(id, &v).await }, Msg::Done),
                    Some(Dialog::RenameChannel(cid)) => Task::perform(async move { core.rename_channel(cid, &v).await }, Msg::Done),
                    Some(Dialog::NewDm) => Task::perform(async move { core.open_dm(&v).await }, Msg::Dm),
                    other => {
                        self.dialog = other;
                        self.back_to = back;
                        return Task::none();
                    }
                };
                self.dialog = back.map(Dialog::ServerSettings);
                return task;
            }
            Msg::Cmd(r) => self.notice = Some(r.unwrap_or_else(|e| e)),
            Msg::JoinCode(code) => {
                let core = self.core.clone();
                return Task::perform(async move { core.join_server(&code).await.map(|_| ()) }, Msg::Done);
            }
            Msg::Done(r) => {
                if let Err(e) = r {
                    self.notice = Some(err(e));
                }
            }
            Msg::Dm(r) => match r {
                Ok(ch) => {
                    self.sel_server = None;
                    self.state = self.core.state();
                    return self.open(ch);
                }
                Err(e) => self.notice = Some(err(e)),
            },
            Msg::Admin(sid, name, admin) => {
                let core = self.core.clone();
                return Task::perform(async move { core.set_admin(sid, &name, admin).await }, Msg::Done);
            }
            Msg::DeleteCategory(id) => {
                let core = self.core.clone();
                return Task::perform(async move { core.delete_category(id).await }, Msg::Done);
            }
            Msg::CategoryMenu(c) => {
                self.cat_menu = c;
                self.menu_at = pointer();
            }
            Msg::SetCategory(cid, cat) => {
                self.cat_menu = None;
                let core = self.core.clone();
                return Task::perform(async move { core.set_channel_category(cid, cat).await }, Msg::Done);
            }
            Msg::Kick(sid, name) => {
                let core = self.core.clone();
                return Task::perform(async move { core.kick(sid, &name).await }, Msg::Done);
            }
            Msg::Tick => {
                if self.notice_since.is_some_and(|t| t.elapsed() > NOTICE_TTL) && self.signed_in {
                    self.notice = None;
                    self.notice_since = None;
                }
                self.typing.retain(|(_, _, t)| t.elapsed() < TYPING_TTL);
                self.hl.settle();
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
                    return Task::none();
                }
                return self.update_inner(Msg::MemberMenu(Some(l)));
            }
            Msg::MemberMenu(m) => {
                self.member_info = None;
                let ask = m.clone().zip(self.sel_server);
                self.member_menu = m;
                if let Some((name, sid)) = ask {
                    let core = self.core.clone();
                    return Task::perform(async move { core.member_info(sid, &name).await }, Msg::Info);
                }
            }
            Msg::Info(r) => {
                let want = self.member_menu.clone();
                match r {
                    Ok(i) if want.as_deref() == Some(i.username.as_str()) => self.member_info = Some(Ok(i)),
                    Ok(_) => {}
                    Err(e) => self.member_info = Some(Err(err(e))),
                }
            }
            Msg::CopyName(n) => return iced::clipboard::write(n),
            Msg::ToggleChannels => {
                self.chan_open = !self.chan_open;
                self.save_panels();
            }
            Msg::GripDown(g) => self.drag = Some(g),
            Msg::GripMove(pt) => match self.drag {
                Some(Grip::Channels) => self.chan_w = (pt.x - SIZE_RAIL - GRIP_W / 2.0).clamp(PANEL_MIN, PANEL_MAX),
                Some(Grip::Members) => self.mem_w = (self.width - pt.x - GRIP_W / 2.0).clamp(PANEL_MIN, PANEL_MAX),
                None => {}
            },
            Msg::GripUp => {
                if self.drag.take().is_some() {
                    self.save_panels();
                }
            }
            Msg::GripCollapse(g) => {
                self.drag = None;
                match g {
                    Grip::Channels => self.chan_open = false,
                    Grip::Members => self.members_open = false,
                }
                self.save_panels();
            }
            Msg::MessageUser(name) => {
                self.member_menu = None;
                let core = self.core.clone();
                return Task::perform(async move { core.open_dm(&name).await }, Msg::Dm);
            }
        }
        Task::none()
    }

    fn on_event(&mut self, ev: Event) -> Task<Msg> {
        match ev {
            Event::Connected => {
                self.online = true;
                self.notice = None;
            }
            Event::Disconnected => self.online = false,
            Event::SignedOut { reason } => {
                self.signed_in = false;
                self.state = None;
                self.current = None;
                self.sel_server = None;
                self.msgs.clear();
                self.pane = Pane::Channels;
                self.notice = Some(reason);
            }
            Event::StateChanged => {
                self.state = self.core.state();
                // A channel deleted elsewhere closes here too.
                if let (Some(cur), Some(st)) = (self.current, &self.state) {
                    let known = st.servers.iter().flat_map(|s| s.channels.iter()).chain(st.dms.iter()).any(|c| c.id == cur);
                    if !known {
                        self.current = None;
                        self.msgs.clear();
                        self.reply = None;
                        self.editing = None;
                    }
                }
                return Task::batch([self.first_channel(), self.sync_pull()]);
            }
            Event::MessagesChanged { channel_id } => {
                if channel_id == 0 || Some(channel_id) == self.current {
                    self.refresh_msgs();
                }
            }
            Event::Notify { author, content, .. } => {
                if self.notify {
                    let (title, body) = kokogram_platform::notify::text(&author, &content, self.hide_text);
                    kokogram_platform::notify::show(&title, &body);
                }
            }
            Event::OutboxChanged { .. } | Event::ChannelRead { .. } => {}
            Event::Typing { channel_id, username } => {
                self.typing.retain(|(c, u, _)| !(*c == channel_id && *u == username));
                self.typing.push((channel_id, username, Instant::now()));
            }
            // The views read `Core::user_online` on every draw, so the event only has to trigger one.
            Event::PresenceChanged => {}
            Event::SendFailed { message, .. } => self.notice = Some(format!("Message not sent: {message}")),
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
        if !self.typing.is_empty() || (self.notice.is_some() && self.signed_in) {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Msg::Tick));
        }
        // Frame ticks exist only while the highlight is moving. At rest nothing wakes the UI.
        if self.hl.running() || self.jumping {
            subs.push(iced::time::every(Duration::from_millis(16)).map(|_| Msg::Tick));
        }
        // listen_with sees every event, including Escape pressed while a text input has focus (which captures it).
        subs.push(iced::event::listen_with(|ev, _status, _window| match ev {
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                POINTER[0].store(position.x.to_bits(), std::sync::atomic::Ordering::Relaxed);
                POINTER[1].store(position.y.to_bits(), std::sync::atomic::Ordering::Relaxed);
                None
            }
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), .. }) => Some(Msg::Escape),
            // Ctrl+K search, Ctrl+, appearance, Alt+Up / Alt+Down previous and next channel.
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                use iced::keyboard::{key::Named, Key};
                match key.as_ref() {
                    Key::Character("k") if modifiers.command() => Some(Msg::OpenDialog(Dialog::Search)),
                    Key::Character(",") if modifiers.command() => Some(Msg::OpenDialog(Dialog::Appearance)),
                    Key::Named(Named::ArrowUp) if modifiers.alt() => Some(Msg::CycleChannel(-1)),
                    Key::Named(Named::ArrowDown) if modifiers.alt() => Some(Msg::CycleChannel(1)),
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
                    let _ = out.send(Event::MessagesChanged { channel_id: 0 }).await;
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
    let pressed = matches!(st, button::Status::Pressed);
    let (bgc, tc) = if accent {
        (Some(if hover { mix(p.accent, p.ink, 0.9) } else { p.accent }), p.on_accent)
    } else if selected || hover {
        (Some(if selected { p.highlight } else { p.surface2 }), p.ink)
    } else {
        (None, p.ink2)
    };
    let _ = pressed;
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
    /// The server whose settings are open right now, so a dialog launched from there can return to it.
    fn settings_origin(&self) -> Option<i64> {
        match self.dialog {
            Some(Dialog::ServerSettings(sid)) => Some(sid),
            _ => None,
        }
    }

    /// Closes the dialog, going back to server settings when it was opened from there.
    fn close_dialog(&mut self) {
        self.dialog = self.back_to.take().map(Dialog::ServerSettings);
    }

    fn touch(&self) -> bool {
        self.layout() == Layout::Phone
    }

    fn row_h(&self) -> f32 {
        if self.touch() { SIZE_TOUCH } else { 30.0 }
    }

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

    /// Tooltip in the theme's own colors. Callers near a window edge pick the side that keeps the label and
    /// the control it describes visible: Top for the footer and composer, Right for the server rail.
    fn tip_at<'a>(&self, content: Element<'a, Msg>, tip: impl ToString, pos: tooltip::Position) -> Element<'a, Msg> {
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
        let mut layers: Vec<Element<Msg>> = vec![container(self.view_main()).width(Fill).height(Fill).style(move |_| fill(p.bg)).into()];
        if let Some(n) = &self.notice {
            let toast = container(
                row![icon(ALERT, SIZE_ICON, p.bg), text(n.clone()).size(TEXT_BASE).color(p.bg), button(icon(CLOSE, SIZE_ICON, p.bg)).on_press(Msg::DismissNotice).padding(4).style(move |_, st| button::Style { background: matches!(st, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(Color { a: 0.18, ..p.bg })), border: Border { radius: r_sm().into(), ..Default::default() }, ..Default::default() })]
                    .spacing(SPACE_3)
                    .align_y(iced::Center),
            )
            .padding([SPACE_2, SPACE_3])
            .style(move |_| container::Style { background: flat(p.danger), border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() });
            layers.push(container(toast).width(Fill).height(Fill).align_x(iced::Center).align_y(iced::alignment::Vertical::Bottom).padding(SPACE_4).into());
        }
        if let Some(name) = &self.member_menu {
            layers.push(self.view_member_menu(name));
        }
        if let Some(id) = self.msg_menu {
            layers.push(self.view_msg_menu(id));
        }
        if let Some(d) = &self.dialog {
            layers.push(self.view_dialog(d));
        }
        if let Some(cid) = self.cat_menu {
            layers.push(self.view_category_menu(cid));
        }
        stack(layers).into()
    }

    fn view_login(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let field = |ph: &'static str, v: &str, f: fn(String) -> Msg| text_input(ph, v).on_input(f).on_submit(Msg::Submit).padding(12).size(TEXT_MD).style(move |_, s| field_style(p, s));
        let label = if self.registering { "create account" } else { "sign in" };
        let mut form = column![
            row![icon(HASH, 24.0, p.accent), text("kokogram").size(TEXT_XL).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center),
            text("from \"coucou\", a friendly French hello").size(TEXT_SM).color(p.ink2),
            text(label).size(TEXT_BASE).color(p.ink2),
            field("server address", &self.server_in, Msg::ServerIn),
            field("username", &self.user_in, Msg::UserIn),
            text_input("password", &self.pass_in).on_input(Msg::PassIn).on_submit(Msg::Submit).secure(true).padding(12).size(TEXT_MD).style(move |_, s| field_style(p, s)),
        ]
        .spacing(SPACE_3)
        .max_width(360);
        if self.registering {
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
        let (q, act) = if self.registering { ("have an account?", "sign in") } else { ("new here?", "create an account") };
        let toggle = button(container(row![text(q).size(TEXT_SM).color(p.ink2), text(act).size(TEXT_SM).color(p.accent)].spacing(SPACE_1)).center_x(Fill))
            .on_press(Msg::ToggleRegister)
            .width(Fill)
            .padding([SPACE_2, 0.0])
            .style(move |_, st| btn_style(p, false, false, r_md(), st));
        form = form.push(primary).push(toggle);
        container(form).center(Fill).padding(SPACE_4).into()
    }

    /// A list row. The selection highlight is drawn once, behind the list, and slides (see `hl`).
    fn item<'a>(&self, glyph: &'static [u8], label: String, selected: bool, unread: i64, mention: bool, on: Msg) -> Element<'a, Msg> {
        self.item_with(glyph, label, selected, unread, mention, None, on)
    }

    /// A small dot: green when the user has a live socket, grey when not.
    fn presence_dot<'a>(&self, online: bool) -> Element<'a, Msg> {
        let p = self.pal();
        let col = if online { p.ok } else { p.ink3 };
        container(space()).width(8).height(8).style(move |_| container::Style { background: flat(col), border: Border { radius: 4.0.into(), ..Default::default() }, ..Default::default() }).into()
    }

    #[allow(clippy::too_many_arguments)]
    fn item_with<'a>(&self, glyph: &'static [u8], label: String, selected: bool, unread: i64, mention: bool, presence: Option<bool>, on: Msg) -> Element<'a, Msg> {
        let p = self.pal();
        let h = self.row_h();
        let tint = if selected || unread > 0 { p.ink } else { p.ink2 };
        let mut r = row![icon(glyph, SIZE_ICON, tint), text(label).size(TEXT_BASE).color(tint).font(if unread > 0 { MEDIUM } else { FAMILY }).width(Fill).wrapping(text::Wrapping::None)].spacing(SPACE_2).height(Fill).align_y(iced::Center);
        if let Some(on) = presence {
            r = r.push(self.presence_dot(on));
        }
        if unread > 0 && mention {
            r = r.push(container(text(unread.to_string()).size(TEXT_XS).color(p.bg)).padding([0.0, 5.0]).style(move |_| container::Style { background: flat(p.mention), border: Border { radius: 9.0.into(), ..Default::default() }, ..Default::default() }));
        } else if unread > 0 {
            r = r.push(container(space()).width(6).height(6).style(move |_| container::Style { background: flat(p.ink), border: Border { radius: 3.0.into(), ..Default::default() }, ..Default::default() }));
        }
        button(r).on_press(on).width(Fill).height(h).padding([0.0, SPACE_3]).style(move |_, s| {
            let mut st = btn_style(p, false, false, r_row(), s);
            if selected {
                st.background = None;
            }
            st
        }).into()
    }

    fn rail(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let tile = move |glyph: &'static [u8], tint: Color, tip: String, sel: bool, dot: bool, on: Msg| -> Element<'_, Msg> {
            let b = button(container(icon(glyph, 22.0, tint)).center(Fill))
                .on_press(on)
                .width(40)
                .height(40)
                .padding(0)
                .style(move |_, s| {
                    let hover = matches!(s, button::Status::Hovered | button::Status::Pressed);
                    let radius = if sel { r_lg().min(20.0) } else if hover { r_lg() } else { r_md() };
                    button::Style { background: flat(mix(tint, p.surface2, if sel { 0.3 } else { 0.18 })), border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() }
                });
            let t: Element<Msg> = if dot { stack![b, container(container(space()).width(8).height(8).style(move |_| container::Style { background: flat(p.mention), border: Border { radius: 4.0.into(), ..Default::default() }, ..Default::default() })).width(40).height(40).align_x(iced::alignment::Horizontal::Right).align_y(iced::alignment::Vertical::Top)].into() } else { b.into() };
            self.tip_at(t, tip, tooltip::Position::Right)
        };
        let mut c = Column::new().spacing(SPACE_2).padding([SPACE_3, 8.0]).align_x(iced::Center);
        let dm_unread: i64 = self.state.as_ref().map(|s| s.dms.iter().map(|d| d.unread).sum()).unwrap_or(0);
        c = c.push(tile(DM, p.ink2, "direct messages".into(), self.sel_server.is_none(), dm_unread > 0, Msg::SelServer(None)));
        if let Some(st) = &self.state {
            for s in &st.servers {
                let unread: i64 = s.channels.iter().map(|c| c.unread).sum();
                let (g, u) = slot(&s.name);
                if let Some(ic) = &s.icon {
                    let sel = self.sel_server == Some(s.id);
                    let t = button(server_tile(ic, 40.0, p)).on_press(Msg::SelServer(Some(s.id))).padding(0).style(move |_, st| {
                        let hover = matches!(st, button::Status::Hovered | button::Status::Pressed);
                        button::Style { background: None, border: Border { radius: r_md().into(), width: if sel || hover { 2.0 } else { 0.0 }, color: if sel { p.accent } else { p.line } }, ..Default::default() }
                    });
                    c = c.push(self.tip_at(t.into(), s.name.clone(), tooltip::Position::Right));
                } else {
                    c = c.push(tile(GLYPHS[g], p.users[u], s.name.clone(), self.sel_server == Some(s.id), unread > 0, Msg::SelServer(Some(s.id))));
                }
            }
        }
        c = c.push(tile(PLUS, p.ink2, "create a server".into(), false, false, Msg::OpenDialog(Dialog::NewServer)));
        c = c.push(tile(JOIN, p.ink2, "join with a code".into(), false, false, Msg::OpenDialog(Dialog::JoinServer)));
        let theme_btn = self.ibtn_at(SETTINGS, "settings", Some(Msg::OpenDialog(Dialog::Appearance)), tooltip::Position::Top);
        container(column![scrollable(c).height(Fill), container(theme_btn).padding(SPACE_2)].align_x(iced::Center)).width(SIZE_RAIL).height(Fill).style(move |_| fill(p.surface)).into()
    }

    /// Row index of the open channel inside the visible channel or DM list, if any.
    fn hl_index(&self) -> Option<usize> {
        let cur = self.current?;
        match (self.sel_server, self.server()) {
            (Some(_), Some(s)) => {
                // Rows are listed uncategorised first, then each category's header followed by its channels, all one row high.
                let known = |k: Option<i64>| k.is_some_and(|k| s.categories.iter().any(|x| x.id == k));
                let mut at = 0;
                for c in s.channels.iter().filter(|c| !known(c.category)) {
                    if c.id == cur {
                        return Some(at);
                    }
                    at += 1;
                }
                for cat in s.categories.iter().rev() {
                    at += 1;
                    for c in s.channels.iter().filter(|c| c.category == Some(cat.id)) {
                        if c.id == cur {
                            return Some(at);
                        }
                        at += 1;
                    }
                }
                None
            }
            _ => self.state.as_ref()?.dms.iter().position(|c| c.id == cur),
        }
    }

    fn channel_list(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phone = self.touch();
        let h = self.row_h();
        let mut head = Column::new().spacing(SPACE_1).padding([SPACE_3, SPACE_2]);
        if phone {
            // The rail is hidden on phones, so servers become a scrolling row of tiles.
            let mut tiles = row![].spacing(SPACE_2);
            let mk = |glyph: &'static [u8], tint: Color, sel: bool, on: Msg| -> Element<'_, Msg> {
                button(container(icon(glyph, 22.0, tint)).center(Fill)).on_press(on).width(SIZE_TOUCH).height(SIZE_TOUCH).padding(0).style(move |_, _| button::Style { background: flat(mix(tint, p.surface2, if sel { 0.3 } else { 0.18 })), border: Border { radius: (if sel { SIZE_TOUCH / 2.0 } else { r_md() }).into(), ..Default::default() }, ..Default::default() }).into()
            };
            tiles = tiles.push(mk(DM, p.ink2, self.sel_server.is_none(), Msg::SelServer(None)));
            if let Some(st) = &self.state {
                for s in &st.servers {
                    let (g, u) = slot(&s.name);
                    tiles = tiles.push(mk(GLYPHS[g], p.users[u], self.sel_server == Some(s.id), Msg::SelServer(Some(s.id))));
                }
            }
            tiles = tiles.push(mk(PLUS, p.ink2, false, Msg::OpenDialog(Dialog::NewServer))).push(mk(JOIN, p.ink2, false, Msg::OpenDialog(Dialog::JoinServer)));
            head = head.push(scrollable(tiles).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0)))).push(space().height(SPACE_2));
        }
        let mut rows = Column::new();
        match (self.sel_server, self.server()) {
            (Some(_), Some(s)) => {
                head = head.push(container(text(s.name.clone()).size(TEXT_MD).font(MEDIUM).color(p.ink)).padding([SPACE_1, SPACE_3]));
                let known = |k: Option<i64>| k.is_some_and(|k| s.categories.iter().any(|x| x.id == k));
                for ch in s.channels.iter().filter(|c| !known(c.category)) {
                    rows = rows.push(self.item(HASH, ch.name.clone(), self.current == Some(ch.id), ch.unread, false, Msg::Open(ch.id)));
                }
                for cat in s.categories.iter().rev() {
                    rows = rows.push(container(text(cat.name.to_uppercase()).size(TEXT_SM).color(p.ink3)).height(h).padding([0.0, SPACE_3]).align_y(iced::Center));
                    for ch in s.channels.iter().filter(|c| c.category == Some(cat.id)) {
                        rows = rows.push(self.item(HASH, ch.name.clone(), self.current == Some(ch.id), ch.unread, false, Msg::Open(ch.id)));
                    }
                }
                if s.role != Role::Member {
                    rows = rows.push(space().height(SPACE_2)).push(self.item(PLUS, "new channel".into(), false, 0, false, Msg::OpenDialog(Dialog::NewChannel(s.id)))).push(self.item(INVITE, "invite".into(), false, 0, false, Msg::NewInvite(s.id))).push(self.item(SETTINGS, "server settings".into(), false, 0, false, Msg::OpenSettings(s.id)));
                }
            }
            _ => {
                head = head.push(container(text("messages").size(TEXT_MD).font(MEDIUM).color(p.ink)).padding([SPACE_1, SPACE_3]));
                if let Some(st) = &self.state {
                    for d in &st.dms {
                        rows = rows.push(self.item_with(DM, d.name.clone(), self.current == Some(d.id), d.unread, d.unread > 0, Some(self.core.user_online(&d.name)), Msg::Open(d.id)));
                    }
                }
                rows = rows.push(space().height(SPACE_2)).push(self.item(PLUS, "new message".into(), false, 0, false, Msg::OpenDialog(Dialog::NewDm)));
            }
        }
        // The highlight sits behind the rows and moves by tweening its offset; rows have a fixed height so the offset is exact.
        let list: Element<Msg> = match self.hl_index() {
            // The rows are the base layer: a stack takes its size from its first child, so a highlight base would clip every row below it.
            Some(_) => stack![rows, column![space().height(self.hl.value()), container(space()).width(Fill).height(h).style(move |_| container::Style { background: flat(Color { a: 0.45, ..p.highlight }), border: Border { radius: r_row().into(), ..Default::default() }, ..Default::default() })]].into(),
            None => rows.into(),
        };
        let me = self.me();
        let foot = row![text(me.clone()).size(TEXT_SM).color(user_color(p, &me)).width(Fill).wrapping(text::Wrapping::None), self.conn_pill(), self.ibtn_at(LOGOUT, "sign out", Some(Msg::SignOut), tooltip::Position::Top)].align_y(iced::Center).padding([SPACE_2, SPACE_3]);
        let w: Length = if phone { Fill } else { self.panel_w().0.into() };
        container(column![scrollable(column![head, container(list).padding([0.0, SPACE_2])]).height(Fill), foot]).width(w).height(Fill).style(move |_| fill(p.surface)).into()
    }

    fn message_row<'a>(&'a self, m: &'a Message) -> Element<'a, Msg> {
        let p = self.pal();
        let me = self.me();
        let mine = m.author == me;
        let mention = !mine && kokogram_client_core::mentions(&m.content, &me);
        let phone = self.touch();
        let ucol = user_color(p, &m.author);
        let body_text: Element<Msg> = if m.deleted {
            text("message deleted").size(TEXT_BASE).color(p.ink3).into()
        } else {
            let mut t = row![self.message_body(&m.content, &m.author)];
            if let Some(code) = invite_code(&m.content).filter(|_| !mine) {
                t = t.push(button(text("join server").size(TEXT_SM).color(p.on_accent)).on_press(Msg::JoinCode(code)).padding([4.0, 10.0]).style(move |_, st| btn_style(p, false, true, r_sm(), st)));
            }
            if m.edited.is_some() {
                t = t.push(container(text("edited").size(TEXT_XS).color(p.ink2)).padding([0.0, 6.0]).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }));
            }
            t.spacing(SPACE_2).align_y(iced::Center).width(Fill).into()
        };
        let gutter_time = text(hhmm(m.created)).size(TEXT_XS).color(p.ink3);
        let gutter_user: Element<Msg> = container(text(m.author.clone()).size(TEXT_BASE).font(MEDIUM).color(ucol).wrapping(text::Wrapping::None)).clip(true).align_x(iced::alignment::Horizontal::Right).width(Fill).into();
        let line: Element<Msg> = if phone {
            let mut c = Column::new().spacing(0);
            c = c.push(row![text(m.author.clone()).size(TEXT_BASE).font(MEDIUM).color(ucol), gutter_time].spacing(SPACE_2).align_y(iced::Center));
            c.push(body_text).into()
        } else {
            row![container(gutter_time).width(TIME_W), container(gutter_user).width(self.who_w()), body_text].spacing(SPACE_2).align_y(iced::Top).into()
        };
        let mut body = Column::new().spacing(2);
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
        if self.selected_msg == Some(m.id) && !m.deleted {
            // One compact row: the actions sit at the right end of the message line, not on a line of their own.
            let admin = self.server().map(|s| s.role != Role::Member).unwrap_or(false);
            let small = |glyph: &'static [u8], tip: &'static str, on: Msg| -> Element<'a, Msg> {
                let b = button(container(icon(glyph, 15.0, p.ink2)).center(Fill)).on_press(on).width(24).height(24).padding(0).style(move |_, st| btn_style(p, false, false, r_sm(), st));
                self.tip_at(b.into(), tip, tooltip::Position::Left)
            };
            let mut a = row![small(REPLY, "reply", Msg::Reply(m.id))].spacing(2).align_y(iced::Center);
            if mine {
                a = a.push(small(EDIT, "edit", Msg::Edit(m.id)));
            }
            if mine || admin {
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
        let tint = if mention { Some(lighten(p.mention, 0.08)) } else if sel { Some(p.surface2) } else { None };
        let b = button(body).on_press(Msg::Select(m.id)).width(Fill).padding([2.0, SPACE_3]).style(move |_, s| {
            let hover = matches!(s, button::Status::Hovered);
            button::Style { background: tint.or(if hover { Some(lighten(p.surface2, 0.6)) } else { None }).map(Background::Color), text_color: p.ink, border: Border { radius: r_row().into(), ..Default::default() }, ..Default::default() }
        });
        container(mouse_area(b).on_right_press(Msg::MsgMenu(Some(m.id)))).id(msg_id(m.id)).into()
    }

    fn conn_pill(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let (g, tint, label) = if self.online { (WIFI, p.ok, None) } else { (WIFI_OFF, p.warn, Some("offline, sending later")) };
        // Icon only: the sidebar footer is narrow. The tooltip carries the words.
        let _ = label;
        let _ = g;
        let c = container(iced::widget::Space::new()).width(10).height(10).style(move |_| container::Style { background: flat(tint), border: Border { radius: 5.0.into(), ..Default::default() }, ..Default::default() });
        let c = container(c).padding(SPACE_2);
        self.tip_at(c.into(), if self.online { "online" } else { "offline, messages send when you are back" }, tooltip::Position::Top)
    }

    fn messages_pane(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phone = self.touch();
        let Some(ch) = self.current else {
            return container(icon(if self.sel_server.is_some() { HASH } else { DM }, 28.0, p.ink3)).center(Fill).style(move |_| fill(p.bg)).into();
        };
        let mut head = row![].spacing(SPACE_1).align_y(iced::Center).padding([SPACE_1, SPACE_3]);
        if phone {
            head = head.push(self.ibtn(BACK, "back", Some(Msg::Pane(Pane::Channels))));
        }
        if !phone {
            head = head.push(self.ibtn(MENU, if self.chan_open { "hide channels" } else { "show channels" }, Some(Msg::ToggleChannels)));
        }
        let name = self.channel_name(ch);
        head = head.push(row![icon(if self.sel_server.is_some() { HASH } else { DM }, SIZE_ICON, p.ink2), text(name.clone()).size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center).width(Fill));
        head = head.push(self.ibtn(SEARCH, "search", Some(Msg::OpenDialog(Dialog::Search))));
        if self.sel_server.is_some() {
            head = head.push(self.ibtn(MEMBERS, "members", Some(if phone { Msg::Pane(Pane::Members) } else { Msg::ToggleMembers })));
        }
        let start = self.msgs.len().saturating_sub(self.window);
        let mut list = Column::new().spacing(0).padding([0.0, SPACE_2]);
        for m in &self.msgs[start..] {
            list = list.push(self.message_row(m));
        }
        for o in self.core.outbox(Some(ch)) {
            list = list.push(container(text(o.content).size(TEXT_BASE).color(p.ink2)).padding([2.0, SPACE_3 + if phone { 0.0 } else { self.gutter() }]));
        }
        let scroll = scrollable(list).id(MSG_LIST).anchor_bottom().on_scroll(|v| Msg::Scrolled(v.absolute_offset().y)).height(Fill);
        let typing: Vec<&str> = self.typing.iter().filter(|(c, u, _)| *c == ch && *u != self.me()).map(|(_, u, _)| u.as_str()).collect();
        let hint = match typing.len() {
            0 => String::new(),
            1 => format!("{} is typing", typing[0]),
            _ => format!("{} are typing", typing.join(", ")),
        };
        let mut col = column![head, scroll, container(text(hint).size(TEXT_XS).color(p.ink2)).padding([0.0, SPACE_4]).height(18)];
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
        let radius = if above { iced::border::Radius { top_left: 0.0, top_right: 0.0, bottom_left: r_md(), bottom_right: r_md() } } else { r_md().into() };
        let send: Element<'_, Msg> = if self.editing.is_some() { self.ibtn_at(CHECK, "save", Some(Msg::Send), tooltip::Position::Top) } else if self.input.trim().is_empty() { space().into() } else { self.ibtn_at(SEND, "send", Some(Msg::Send), tooltip::Position::Top) };
        let comp = container(row![text_input(&format!("message {name}"), &self.input).id("composer").on_input(Msg::Input).on_submit(Msg::Send).padding([7.0, 8.0]).size(TEXT_BASE).width(Fill).style(move |_, s| bare_field_style(p, s)), send].spacing(SPACE_1).align_y(iced::Center))
            .padding([2.0, SPACE_1])
            .style(move |_| container::Style { background: flat(p.surface), border: Border { radius, width: 1.0, color: p.line }, ..Default::default() });
        let cands = self.mention_candidates();
        if !cands.is_empty() {
            let mut list = Column::new().spacing(2);
            for n in cands {
                let shown = if n == "everyone" { "@everyone".to_string() } else { format!("@{n}") };
                let colr = if n == "everyone" { p.accent } else { user_color(p, &n) };
                list = list.push(button(text(shown).size(TEXT_BASE).color(colr)).on_press(Msg::PickMention(n)).width(Fill).padding([SPACE_1, SPACE_3]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
            }
            let pop = container(list).padding(SPACE_1).width(260).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: r_md().into(), width: 1.0, color: p.line }, ..Default::default() });
            col = col.push(container(pop).padding(iced::Padding { top: 0.0, right: SPACE_3, bottom: 0.0, left: SPACE_3 }));
        } else {
            // Same slot either way: widget state is positional, and a shifted composer would lose its focus.
            col = col.push(space().height(0));
        }
        container(col.push(container(comp).padding(iced::Padding { top: SPACE_1, right: SPACE_3, bottom: SPACE_3, left: SPACE_3 })).width(Fill).height(Fill)).style(move |_| fill(p.bg)).into()
    }

    fn members_pane(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phone = self.touch();
        let mut c = Column::new().spacing(0).padding(SPACE_2);
        let mut head = row![].align_y(iced::Center).spacing(SPACE_2);
        if phone {
            head = head.push(self.ibtn(BACK, "back", Some(Msg::Pane(Pane::Messages))));
        }
        if let Some(s) = self.server() {
            head = head.push(row![icon(MEMBERS, SIZE_ICON, p.ink2), text(s.members.len().to_string()).size(TEXT_SM).color(p.ink2)].spacing(SPACE_2).align_y(iced::Center));
            c = c.push(container(head).padding([SPACE_1, SPACE_2]));
            let me = self.me();
            for (name, role) in &s.members {
                let col = user_color(p, name);
                let here = *name == me && self.online || self.core.user_online(name);
                let mut r = row![self.presence_dot(here), text(name.clone()).size(TEXT_BASE).color(col).width(Fill).wrapping(text::Wrapping::None)].height(Fill).align_y(iced::Center).spacing(SPACE_2);
                if *role != Role::Member {
                    r = r.push(icon(SHIELD, 16.0, p.ink2));
                }
                let can = *role != Role::Owner && *name != me && (s.role == Role::Owner || (s.role == Role::Admin && *role == Role::Member));
                let b = button(r).on_press(Msg::MemberMenu(Some(name.clone()))).width(Fill).height(self.row_h()).padding([0.0, SPACE_3]).style(move |_, st| btn_style(p, false, false, r_row(), st));
                let _ = can;
                c = c.push(mouse_area(b).on_right_press(Msg::MemberMenu(Some(name.clone()))));
            }
        }
        let w: Length = if phone { Fill } else { self.panel_w().1.into() };
        container(scrollable(c)).width(w).height(Fill).style(move |_| fill(p.surface)).into()
    }

    /// Popup beside the category tag: every category and "no category", one click to pick. No dimming.
    fn view_category_menu(&self, cid: i64) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(s) = self.server_of_channel(cid) else { return space().into() };
        let cur = s.channels.iter().find(|c| c.id == cid).and_then(|c| c.category);
        let entry = move |label: String, on: bool, pick: Option<i64>| -> Element<'static, Msg> {
            let tint = if on { p.accent } else { p.ink };
            let mark: Element<'static, Msg> = if on { icon(CHECK, SIZE_ICON, tint).into() } else { space().width(SIZE_ICON).into() };
            button(container(row![text(label).size(TEXT_SM).color(tint).width(Fill), mark].spacing(SPACE_2).align_y(iced::Center)).height(Fill).align_y(iced::Center)).on_press(Msg::SetCategory(cid, pick)).width(Fill).height(CMENU_ROW).padding([0.0, SPACE_2]).style(move |_, st| btn_style(p, false, false, r_row(), st)).into()
        };
        let known = |k: Option<i64>| k.is_some_and(|k| s.categories.iter().any(|x| x.id == k));
        let mut c = Column::new().spacing(0).padding(SPACE_1).push(entry("no category".into(), !known(cur), None));
        for k in s.categories.iter().rev() {
            c = c.push(entry(k.name.clone(), cur == Some(k.id), Some(k.id)));
        }
        let card = container(c).width(160).style(move |_| container::Style {
            background: flat(p.surface2),
            border: Border { radius: r_md().into(), width: 1.0, color: p.line },
            shadow: iced::Shadow { color: Color { a: 0.3, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
            ..Default::default()
        });
        let at = self.menu_at;
        let mh = 2.0 * SPACE_1 + CMENU_ROW * (s.categories.len() as f32 + 1.0);
        let x = at.x.min(self.width - 160.0 - SPACE_2).max(SPACE_2);
        let y = if at.y + mh + SPACE_2 > self.height { (at.y - mh).max(SPACE_2) } else { at.y };
        let place = container(mouse_area(card).on_press(Msg::Keep)).padding(iced::Padding { top: y, left: x, right: 0.0, bottom: 0.0 });
        mouse_area(container(place).width(Fill).height(Fill)).on_press(Msg::CategoryMenu(None)).on_right_press(Msg::CategoryMenu(None)).into()
    }

    /// Right-click menu for one message: reply, edit (own), copy text, delete (own, or admin).
    fn view_msg_menu(&self, id: i64) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(m) = self.msgs.iter().find(|m| m.id == id) else { return space().into() };
        let mine = m.author == self.me();
        let admin = self.server().map(|s| s.role != Role::Member).unwrap_or(false);
        let h = if self.touch() { SIZE_TOUCH } else { CMENU_ROW };
        let entry = move |glyph: &'static [u8], label: &'static str, danger: bool, on: Msg| -> Element<'static, Msg> {
            let tint = if danger { p.danger } else { p.ink };
            button(container(row![icon(glyph, SIZE_ICON, tint), text(label).size(TEXT_SM).color(tint)].spacing(SPACE_2).align_y(iced::Center)).height(Fill).align_y(iced::Center)).on_press(on).width(Fill).height(h).padding([0.0, SPACE_2]).style(move |_, st| {
                let mut b = btn_style(p, false, false, r_row(), st);
                b.text_color = tint;
                b
            }).into()
        };
        let mut c = Column::new().spacing(0).padding(SPACE_1);
        if !m.deleted {
            c = c.push(entry(REPLY, "reply", false, Msg::Reply(id)));
            if mine {
                c = c.push(entry(EDIT, "edit", false, Msg::Edit(id)));
            }
            c = c.push(entry(COPY, "copy text", false, Msg::CopyText(m.content.clone())));
            if mine || admin {
                c = c.push(entry(TRASH, "delete", true, Msg::Delete(id)));
            }
        } else {
            c = c.push(text("message deleted").size(TEXT_SM).color(p.ink3));
        }
        let card = container(c).width(180).style(move |_| container::Style {
            background: flat(p.surface2),
            border: Border { radius: r_md().into(), width: 1.0, color: p.line },
            shadow: iced::Shadow { color: Color { a: 0.3, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
            ..Default::default()
        });
        // A popup beside the pointer, kept inside the window. The layer under it is invisible and only catches the outside click.
        let at = self.menu_at;
        let (mw, mh) = (180.0 + 2.0, 2.0 * SPACE_1 + CMENU_ROW * 4.0);
        let x = at.x.min(self.width - mw - SPACE_2).max(SPACE_2);
        let y = if at.y + mh + SPACE_2 > self.height { (at.y - mh).max(SPACE_2) } else { at.y };
        let place = container(mouse_area(card).on_press(Msg::Keep)).padding(iced::Padding { top: y, left: x, right: 0.0, bottom: 0.0 });
        mouse_area(container(place).width(Fill).height(Fill)).on_press(Msg::MsgMenu(None)).on_right_press(Msg::MsgMenu(None)).into()
    }

    /// Context menu on desktop and tablet, bottom sheet on phones. Moderation lives here, not inline in the list.
    fn view_member_menu(&self, name: &str) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(s) = self.server() else { return space().into() };
        let role = s.members.iter().find(|(n, _)| n == name).map(|(_, r)| r.clone()).unwrap_or(Role::Member);
        let me = self.me();
        let sid = s.id;
        let h = self.row_h().max(if self.touch() { SIZE_TOUCH } else { 36.0 });
        let entry = move |glyph: &'static [u8], label: &'static str, danger: bool, on: Msg| -> Element<'static, Msg> {
            let tint = if danger { p.danger } else { p.ink };
            button(container(row![icon(glyph, SIZE_ICON, tint), text(label).size(TEXT_SM).color(tint)].spacing(SPACE_2).align_y(iced::Center)).height(Fill).align_y(iced::Center)).on_press(on).width(Fill).height(h).padding([0.0, SPACE_2]).style(move |_, st| {
                let mut b = btn_style(p, false, false, r_row(), st);
                b.text_color = tint;
                b
            }).into()
        };
        let mut m = Column::new().spacing(0).padding(SPACE_1).push(container(text(name.to_string()).size(TEXT_MD).font(MEDIUM).color(user_color(p, name))).padding([SPACE_2, SPACE_3]));
        let fact = move |k: &'static str, v: String| -> Element<'static, Msg> { row![text(k).size(TEXT_SM).color(p.ink2).width(120), text(v).size(TEXT_SM).color(p.ink)].spacing(SPACE_2).into() };
        let mut facts = Column::new().spacing(SPACE_1).padding([0.0, SPACE_3]);
        match &self.member_info {
            Some(Ok(i)) => {
                facts = facts.push(fact("status", if i.online { "online".into() } else { "offline".into() })).push(fact("role", i.role.clone())).push(fact("joined server", ymd(i.joined))).push(fact("account created", ymd(i.account_created))).push(fact("messages here", i.messages.to_string()));
            }
            Some(Err(e)) => facts = facts.push(text(format!("could not load: {e}")).size(TEXT_SM).color(p.danger)),
            None => facts = facts.push(text("loading").size(TEXT_SM).color(p.ink3)),
        }
        m = m.push(facts).push(space().height(SPACE_1));
        m = m.push(entry(COPY, "copy username", false, Msg::CopyName(name.to_string())));
        if name != me {
            m = m.push(entry(DM, "message", false, Msg::MessageUser(name.to_string())));
        }
        if role != Role::Owner && name != me && s.role == Role::Owner {
            m = m.push(entry(SHIELD, if role == Role::Admin { "remove admin" } else { "make admin" }, false, Msg::Admin(sid, name.to_string(), role != Role::Admin)));
        }
        if role != Role::Owner && name != me && (s.role == Role::Owner || (s.role == Role::Admin && role == Role::Member)) {
            m = m.push(entry(KICK, "remove from server", true, Msg::Kick(sid, name.to_string())));
        }
        let card = container(m).width(if self.touch() { Length::Fill } else { Length::Fixed(300.0) }).style(move |_| container::Style {
            background: flat(p.surface2),
            border: Border { radius: (if self.touch() { iced::border::Radius { top_left: r_lg(), top_right: r_lg(), bottom_left: 0.0, bottom_right: 0.0 } } else { r_md().into() }), ..Default::default() },
            shadow: iced::Shadow { color: Color { a: 0.3, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
            ..Default::default()
        });
        let place = if self.touch() { container(card).width(Fill).height(Fill).align_y(iced::alignment::Vertical::Bottom) } else { container(card).width(Fill).height(Fill).center(Fill) };
        mouse_area(container(place).width(Fill).height(Fill).style(move |_| fill(p.scrim))).on_press(Msg::MemberMenu(None)).into()
    }

    /// A click on empty space dismisses the open message action row. Buttons capture their own clicks first.
    fn view_main(&self) -> Element<'_, Msg> {
        let inner = self.view_main_inner();
        if self.selected_msg.is_some() { mouse_area(inner).on_press(Msg::ClearSelect).into() } else { inner }
    }

    fn view_main_inner(&self) -> Element<'_, Msg> {
        match self.layout() {
            Layout::Phone => match self.pane {
                Pane::Channels => self.channel_list(),
                Pane::Messages => self.messages_pane(),
                Pane::Members => self.members_pane(),
            },
            lay => {
                let p = self.pal();
                let (cw, mw) = self.panel_w();
                let mut r = row![self.rail()];
                if cw > 0.0 {
                    r = r.push(self.channel_list()).push(self.grip(Grip::Channels, p));
                }
                r = r.push(self.messages_pane());
                if lay == Layout::Desktop && mw > 0.0 {
                    r = r.push(self.grip(Grip::Members, p)).push(self.members_pane());
                }
                let ma = mouse_area(r);
                if self.drag.is_some() { ma.on_move(Msg::GripMove).on_release(Msg::GripUp).into() } else { ma.into() }
            }
        }
    }

    /// Drag handle between panels. Double-click collapses the panel.
    fn grip(&self, g: Grip, p: &'static Palette) -> Element<'_, Msg> {
        let live = self.drag == Some(g);
        let line = container(space().width(if live { 2.0 } else { 1.0 }).height(Fill)).style(move |_| fill(if live { p.accent } else { p.line }));
        mouse_area(container(line).width(GRIP_W).height(Fill).align_x(iced::Center).style(move |_| fill(p.surface)))
            .interaction(iced::mouse::Interaction::ResizingHorizontally)
            .on_press(Msg::GripDown(g))
            .on_double_click(Msg::GripCollapse(g))
            .into()
    }

    fn view_appearance(&self) -> Element<'_, Msg> {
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
        let card = Column::new()
            .spacing(SPACE_4)
            .padding(SPACE_4)
            .width(420)
            .push(row![icon(SETTINGS, SIZE_ICON, p.ink2), text("settings").size(TEXT_MD).font(MEDIUM).color(p.ink), space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].spacing(SPACE_2).align_y(iced::Center))
            .push(group("Appearance", false))
            .push(field("Theme", tr.into()))
            .push(field("Accent color", column![ar, row![hexin, text(if bad { "use six hex digits" } else { "custom color" }).size(TEXT_XS).color(if bad { p.danger } else { p.ink3 })].spacing(SPACE_2).align_y(iced::Center)].spacing(SPACE_2).into()))
            .push(field("Button and panel shape", sr.into()))
            .push(field("Motion (this device only)", mr.into()))
            .push(text("Theme, accent and shape are saved on your account so your other devices follow, never messages. Motion stays on this device.").size(TEXT_XS).color(p.ink3))
            .push(group("Notifications", true))
            .push(field("Notify me about new messages", onoff(self.notify, Msg::SetNotify)))
            .push(field("Hide the text and sender", onoff(self.hide_text, Msg::SetHideText)))
            .push(text("Notifications show the sender and the message by default, and only for channels you are not looking at. With hiding on they say \"New message\" and nothing else.").size(TEXT_XS).color(p.ink3))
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
        let card = container(scrollable(card)).max_height(660).style(move |_| container::Style { background: flat(p.surface), border: Border { radius: r_lg().into(), ..Default::default() }, shadow: iced::Shadow { color: Color { a: 0.35, ..Color::BLACK }, offset: iced::Vector::new(0.0, 16.0), blur_radius: 48.0 }, ..Default::default() });
        mouse_area(container(mouse_area(card).on_press(Msg::Keep)).center(Fill).style(move |_| fill(p.scrim))).on_press(Msg::DialogCancel).into()
    }

    /// The `@word` being typed at the end of the composer, without the `@`.
    fn mention_token(&self) -> Option<&str> {
        let w = self.input.rsplit(char::is_whitespace).next()?;
        let t = w.strip_prefix('@')?;
        t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')).then_some(t)
    }

    /// Names the @ popup offers: members of this server matching what is typed, and `everyone` for admins.
    fn mention_candidates(&self) -> Vec<String> {
        let Some(tok) = self.mention_token() else { return vec![] };
        let Some(s) = self.server() else { return vec![] };
        let tok = tok.to_lowercase();
        let mut out: Vec<String> = Vec::new();
        if s.role != Role::Member && "everyone".starts_with(&tok) {
            out.push("everyone".into());
        }
        out.extend(s.members.iter().map(|(n, _)| n.clone()).filter(|n| n.to_lowercase().starts_with(&tok)));
        out.truncate(6);
        // Typed in full already: nothing left to offer.
        if out.len() == 1 && out[0].to_lowercase() == tok {
            return vec![];
        }
        out
    }

    /// /kick name, /invite [name], /webhook name. Runs against the server the current channel belongs to.
    fn slash(&mut self, line: &str, ch: i64) -> Task<Msg> {
        let mut it = line.split_whitespace();
        let cmd = it.next().unwrap_or("");
        let arg = it.next().unwrap_or("").trim_start_matches('@').to_string();
        let Some((sid, sname)) = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.channels.iter().any(|c| c.id == ch))).map(|s| (s.id, s.name.clone())) else {
            self.notice = Some("slash commands work inside a server".into());
            return Task::none();
        };
        let core = self.core.clone();
        match cmd {
            "/kick" if arg.is_empty() => {
                self.notice = Some("usage: /kick username".into());
                Task::none()
            }
            "/kick" => Task::perform(async move { core.kick(sid, &arg).await.map(|_| format!("removed {arg} from {sname}")).map_err(err) }, Msg::Cmd),
            "/invite" => Task::perform(
                async move {
                    let code = core.create_invite(sid).await.map_err(err)?;
                    if arg.is_empty() {
                        return Ok(format!("invite code for {sname}: {code}"));
                    }
                    let dm = core.open_dm(&arg).await.map_err(err)?;
                    core.send(dm, &format!("Join {sname} with invite code {code}"), None).map_err(err)?;
                    Ok(format!("sent an invite to {arg}"))
                },
                Msg::Cmd,
            ),
            "/webhook" if arg.is_empty() => {
                self.notice = Some("usage: /webhook name".into());
                Task::none()
            }
            "/webhook" => Task::perform(async move { core.create_webhook(ch, &arg).await.map(|url| format!("webhook url, shown once: {url}")).map_err(err) }, Msg::Cmd),
            other => {
                self.notice = Some(format!("unknown command {other}, try /kick, /invite or /webhook"));
                Task::none()
            }
        }
    }

    fn complete_mention(&mut self, name: &str) {
        if let Some(i) = self.input.rfind('@') {
            self.input.truncate(i);
            self.input.push('@');
            self.input.push_str(name);
            self.input.push(' ');
        }
    }

    /// Message text with `@name` of a known member (or `@everyone` from an admin) drawn in the accent color. Names open the member card.
    /// The message as styled runs from kokogram-client-core's markdown. @mentions still turn into links in the plain parts.
    fn message_body<'a>(&'a self, content: &'a str, author: &str) -> Element<'a, Msg> {
        use kokogram_client_core::markdown::{self, BlockKind};
        let p = self.pal();
        let known: Vec<String> = self.server().map(|s| s.members.iter().map(|(n, _)| n.to_lowercase()).collect()).unwrap_or_default();
        let author_admin = self.server().map(|s| s.members.iter().any(|(n, r)| n == author && *r != Role::Member)).unwrap_or(false);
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
                    continue;
                }
                if s.code {
                    spans.push(styled(s.text.clone(), s, quote));
                    continue;
                }
                // @mentions in the plain parts.
                let mut plain = String::new();
                let chars: Vec<(usize, char)> = s.text.char_indices().collect();
                let mut i = 0;
                while i < chars.len() {
                    let (at, c) = chars[i];
                    let word_start = i == 0 || chars[i - 1].1.is_whitespace();
                    if c == '@' && word_start {
                        let mut j = i + 1;
                        while j < chars.len() && (chars[j].1.is_ascii_alphanumeric() || matches!(chars[j].1, '_' | '.' | '-')) {
                            j += 1;
                        }
                        let end = chars.get(j).map(|x| x.0).unwrap_or(s.text.len());
                        let name = &s.text[at + 1..end];
                        let lc = name.to_lowercase();
                        if !name.is_empty() && (known.contains(&lc) || (lc == "everyone" && author_admin)) {
                            if !plain.is_empty() {
                                spans.push(styled(std::mem::take(&mut plain), s, quote));
                            }
                            let mut sp = iced::widget::span(format!("@{name}")).color(p.accent);
                            if lc != "everyone" {
                                sp = sp.link(lc);
                            }
                            spans.push(sp);
                            i = j;
                            continue;
                        }
                    }
                    plain.push(c);
                    i += 1;
                }
                if !plain.is_empty() {
                    spans.push(styled(plain, s, quote));
                }
            }
        }
        let t = iced::widget::rich_text(spans).size(TEXT_BASE).on_link_click(|n: String| Msg::Link(n));
        // Right-to-left messages sit against the right edge: the text shrinks to its content and a spacer takes the rest.
        if markdown::is_rtl(content) { row![space().width(Fill), t].width(Fill).into() } else { t.width(Fill).into() }
    }

    fn view_server_settings(&self, sid: i64) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(s) = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == sid)) else { return space().into() };
        let field = |ph: &'static str, v: &str, f: fn(String) -> Msg| text_input(ph, v).on_input(f).on_submit(Msg::SaveSettings(sid)).padding(9).size(TEXT_BASE).style(move |_, st| field_style(p, st));
        let label = |t: &'static str| text(t).size(TEXT_SM).color(p.ink2);
        let icon_now = ServerIcon { letter: self.set_letter.clone(), font: self.set_font.into(), fg: self.set_fg.clone(), bg: self.set_bg.clone() };
        let preview = server_tile(&icon_now, 44.0, p);
        let mut fonts = row![].spacing(SPACE_1);
        for f in ICON_FONTS {
            let on = self.set_font == f;
            fonts = fonts.push(button(text(f).size(TEXT_SM).color(if on { p.on_accent } else { p.ink })).on_press(Msg::SetFont(f)).padding([5.0, 10.0]).style(move |_, st| btn_style(p, false, on, r_sm(), st)));
        }
        let mut cats = Column::new().spacing(2);
        for k in s.categories.iter().rev() {
            cats = cats.push(row![text(k.name.clone()).size(TEXT_BASE).color(p.ink).width(Fill), self.ibtn(EDIT, "rename", Some(Msg::OpenDialogPrefill(Dialog::RenameCategory(k.id), k.name.clone()))), self.ibtn(TRASH, "delete category (channels are kept)", Some(Msg::DeleteCategory(k.id)))].spacing(SPACE_2).align_y(iced::Center));
        }
        let mut chans = Column::new().spacing(2);
        for ch in &s.channels {
            let catname = ch.category.and_then(|k| s.categories.iter().find(|c| c.id == k)).map(|c| c.name.clone()).unwrap_or_else(|| "no category".into());
            chans = chans.push(row![icon(HASH, SIZE_ICON, p.ink3), text(ch.name.clone()).size(TEXT_BASE).color(p.ink).width(Fill), button(text(catname).size(TEXT_SM).color(p.ink2)).on_press(Msg::CategoryMenu(Some(ch.id))).padding([3.0, 8.0]).style(move |_, st| btn_style(p, false, false, r_sm(), st)), self.ibtn(EDIT, "rename", Some(Msg::OpenDialogPrefill(Dialog::RenameChannel(ch.id), ch.name.clone()))), self.ibtn(TRASH, "delete", Some(Msg::OpenDialog(Dialog::DeleteChannel(ch.id))))].spacing(SPACE_2).align_y(iced::Center));
        }
        let mut members = Column::new().spacing(2);
        for (name, role) in &s.members {
            let mut r = row![text(name.clone()).size(TEXT_BASE).color(user_color(p, name)).width(Fill), text(format!("{role:?}").to_lowercase()).size(TEXT_SM).color(p.ink3)].spacing(SPACE_2).align_y(iced::Center);
            if *role == Role::Member && s.role != Role::Member {
                r = r.push(self.ibtn(KICK, "remove from server", Some(Msg::Kick(sid, name.clone()))));
            }
            members = members.push(r);
        }
        let card = Column::new()
            .spacing(SPACE_3)
            .padding(SPACE_4)
            .width(Fill)
            .height(Fill)
            .push(row![icon(SETTINGS, SIZE_ICON, p.ink2), text("server settings").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center))
            .push(label("name"))
            .push(field("server name", &self.set_name, Msg::SetName))
            .push(label("icon"))
            .push(row![preview, column![row![field("letter", &self.set_letter, Msg::SetLetter).width(60), field("#text", &self.set_fg, Msg::SetFg).width(100), field("#background", &self.set_bg, Msg::SetBg).width(120)].spacing(SPACE_1), fonts].spacing(SPACE_2)].spacing(SPACE_3).align_y(iced::Center))
            .push(row![label("categories"), space().width(Fill), self.ibtn(PLUS, "new category", Some(Msg::OpenDialog(Dialog::NewCategory(sid))))].align_y(iced::Center))
            .push(scrollable(cats).height(iced::Length::FillPortion(2)))
            .push(label("channels (click the grey tag to change category)"))
            .push(scrollable(chans).height(iced::Length::FillPortion(3)))
            .push(label("members"))
            .push(scrollable(members).height(iced::Length::FillPortion(3)))
            .push(row![
                button(row![icon(INVITE, SIZE_ICON, p.ink), text("invite link").size(TEXT_BASE)].spacing(SPACE_2)).on_press(Msg::NewInvite(sid)).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st)),
                button(text("reset icon").size(TEXT_BASE)).on_press(Msg::ClearIcon(sid)).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st)),
                if s.role == Role::Owner {
                    button(text("delete server").size(TEXT_BASE).color(p.danger)).on_press(Msg::OpenDialog(Dialog::DeleteServer(sid))).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st))
                } else {
                    button(text("leave server").size(TEXT_BASE).color(p.danger)).on_press(Msg::OpenDialog(Dialog::LeaveServer(sid))).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st))
                },
                space().width(Fill),
                self.ibtn(CLOSE, "close", Some(Msg::DialogCancel)),
                self.pbtn(CHECK, "save", Some(Msg::SaveSettings(sid))),
            ].spacing(SPACE_2).align_y(iced::Center));
        let card = container(card).width(Fill).height(Fill).style(move |_| container::Style { background: flat(p.surface), border: Border { radius: r_lg().into(), ..Default::default() }, ..Default::default() });
        mouse_area(container(mouse_area(container(card).max_width(860).max_height(700)).on_press(Msg::Keep)).center(Fill).padding(SPACE_4).style(move |_| fill(p.scrim))).on_press(Msg::DialogCancel).into()
    }

    fn view_dialog<'a>(&'a self, d: &'a Dialog) -> Element<'a, Msg> {
        if *d == Dialog::Appearance {
            return self.view_appearance();
        }
        if let Dialog::ServerSettings(sid) = d {
            return self.view_server_settings(*sid);
        }
        let p = self.pal();
        let (title, hint, glyph): (&str, &str, &'static [u8]) = match d {
            Dialog::NewServer => ("create a server", "server name", PLUS),
            Dialog::JoinServer => ("join a server", "invite code", JOIN),
            Dialog::NewChannel(_) => ("new channel", "channel name", HASH),
            Dialog::ServerSettings(_) => ("server settings", "", SETTINGS),
            Dialog::RenameChannel(_) => ("rename channel", "channel name", EDIT),
            Dialog::DeleteChannel(_) => ("delete channel", "", TRASH),
            Dialog::LeaveServer(_) => ("leave server", "", KICK),
            Dialog::DeleteServer(_) => ("delete server", "type the server name", TRASH),
            Dialog::NewCategory(_) => ("new category", "category name", PLUS),
            Dialog::RenameCategory(_) => ("rename category", "category name", EDIT),
            Dialog::NewDm => ("new message", "username", AT),
            Dialog::Invite(_) => ("invite code", "", LINK),
            Dialog::Search => ("search", "search saved messages", SEARCH),
            Dialog::Appearance => ("settings", "", SETTINGS),
        };
        let mut card = Column::new().spacing(SPACE_3).padding(SPACE_4).width(380).push(row![icon(glyph, SIZE_ICON, p.ink2), text(title).size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
        match d {
            Dialog::DeleteChannel(cid) => {
                let name = self.state.as_ref().and_then(|st| st.servers.iter().flat_map(|s| s.channels.iter()).find(|c| c.id == *cid)).map(|c| c.name.clone()).unwrap_or_default();
                card = card.push(text(format!("delete #{name} and all its messages? This cannot be undone.")).size(TEXT_BASE).color(p.ink2));
            }
            Dialog::LeaveServer(sid) => {
                let name = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == *sid)).map(|s| s.name.clone()).unwrap_or_default();
                card = card.push(text(format!("leave {name}? You can rejoin with a new invite.")).size(TEXT_BASE).color(p.ink2));
            }
            Dialog::DeleteServer(sid) => {
                let name = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == *sid)).map(|s| s.name.clone()).unwrap_or_default();
                card = card.push(text(format!("delete {name} with every channel and message, for everyone? This cannot be undone. Type its name to confirm.")).size(TEXT_BASE).color(p.ink2));
                card = card.push(text_input(hint, &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, st| field_style(p, st)));
            }
            Dialog::Invite(code) => {
                card = card.push(text(code.clone()).size(TEXT_XL).font(MEDIUM).color(p.accent)).push(text("anyone with this code can join").size(TEXT_SM).color(p.ink2));
            }
            _ => {
                card = card.push(text_input(hint, &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
            }
        }
        if *d == Dialog::NewDm && !self.dm_hits.is_empty() {
            let me = self.me();
            let mut list = Column::new().spacing(2);
            for n in &self.dm_hits {
                let label = if *n == me { format!("{n} (you)") } else { n.clone() };
                list = list.push(button(text(label).size(TEXT_BASE).color(user_color(p, n))).on_press(Msg::PickDm(n.clone())).width(Fill).padding([SPACE_2, SPACE_3]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
            }
            card = card.push(list);
        }
        if *d == Dialog::Search {
            let mut res = Column::new().spacing(2);
            for m in &self.results {
                let snip: String = m.content.chars().take(90).collect();
                res = res.push(row![text(m.author.clone()).size(TEXT_SM).font(MEDIUM).color(user_color(p, &m.author)), text(snip).size(TEXT_SM).color(p.ink)].spacing(SPACE_2));
            }
            card = card.push(scrollable(res).height(200));
        }
        let mut btns = row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].spacing(SPACE_2).align_y(iced::Center);
        if !matches!(d, Dialog::Invite(_) | Dialog::Search) {
            btns = btns.push(self.pbtn(CHECK, "ok", Some(Msg::DialogOk)));
        }
        let card = container(card.push(btns)).style(move |_| container::Style { background: flat(p.surface), border: Border { radius: r_lg().into(), ..Default::default() }, shadow: iced::Shadow { color: Color { a: 0.35, ..Color::BLACK }, offset: iced::Vector::new(0.0, 16.0), blur_radius: 48.0 }, ..Default::default() });
        mouse_area(container(mouse_area(card).on_press(Msg::Keep)).center(Fill).style(move |_| fill(p.scrim))).on_press(Msg::DialogCancel).into()
    }
}

#[cfg(test)]
mod panel_tests {
    use super::*;

    #[test]
    fn invite_codes_are_found_in_dm_text() {
        assert_eq!(invite_code("Join HQ with invite code a1b2c3d4e5f6"), Some("a1b2c3d4e5f6".into()));
        assert_eq!(invite_code("Join HQ with invite code nothex"), None);
        assert_eq!(invite_code("just chatting"), None);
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
        assert_eq!(load_panels(&d), (SIZE_LIST, SIZE_MEMBERS, true, true));
        std::fs::write(d.join("panels"), "9999 20 0 1\n").unwrap();
        assert_eq!(load_panels(&d), (PANEL_MAX, PANEL_MIN, false, true));
        let _ = std::fs::remove_dir_all(&d);
    }
}

fn icon_font(name: &str) -> Font {
    use iced::font::Family;
    Font { family: match name { "serif" => Family::Serif, "mono" => Family::Monospace, "cursive" => Family::Cursive, _ => Family::SansSerif }, weight: Weight::Medium, ..Font::DEFAULT }
}

fn hex_color(s: &str, fallback: Color) -> Color {
    parse_hex(s).map(|[r, g, b]| Color::from_rgb8(r, g, b)).unwrap_or(fallback)
}

/// A server's custom icon: its letter in the chosen font and colors on a rounded square.
fn server_tile<'a>(i: &ServerIcon, side: f32, p: &Palette) -> Element<'a, Msg> {
    let fg = hex_color(&i.fg, p.ink);
    let bg = hex_color(&i.bg, p.surface2);
    container(text(i.letter.clone()).size(side * 0.5).font(icon_font(&i.font)).color(fg)).center(Fill).width(side).height(side).style(move |_| container::Style { background: flat(bg), border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() }).into()
}
