//! Tray icon for Windows and macOS, using the `tray-icon` crate (the tauri project's, actively maintained).
//! Left click or "Open kokogram" shows the window, "Quit" exits. Linux uses tray_linux.rs, because tray-icon would
//! need GTK and libappindicator there.
//! This file only compiles on Windows and macOS, so it is checked by CI there and has not been run by hand.

use iced::futures::{channel::mpsc, SinkExt, Stream, StreamExt};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const OPEN: &str = "kokogram-open";
const QUIT: &str = "kokogram-quit";

use crate::app::Action;
use std::cell::RefCell;

thread_local! {
    /// Holds the icon alive on the main thread. Dropping it removes the icon from the tray.
    static ICON: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
}

/// The kokogram glyph, the same 64 pixel image the Linux tray and the installers use.
fn icon() -> Option<Icon> {
    Icon::from_rgba(include_bytes!("../assets/tray-64.rgba").to_vec(), 64, 64).ok()
}

/// Must run on the main thread once the event loop is going (macOS requires that).
pub fn create() -> bool {
    let build = || -> Option<TrayIcon> {
        let menu = Menu::new();
        menu.append(&MenuItem::with_id(OPEN, "Open kokogram", true, None)).ok()?;
        menu.append(&MenuItem::with_id(QUIT, "Quit", true, None)).ok()?;
        TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip("kokogram").with_icon(icon()?).build().ok()
    };
    match build() {
        Some(t) => {
            ICON.with(|i| *i.borrow_mut() = Some(t));
            true
        }
        None => false,
    }
}

pub fn events() -> impl Stream<Item = Action> {
    iced::stream::channel(8, async move |mut out: mpsc::Sender<Action>| {
        let (tx, mut rx) = mpsc::unbounded::<Action>();
        let t1 = tx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let _ = t1.unbounded_send(Action::Open);
            }
        }));
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| match e.id.0.as_str() {
            OPEN => {
                let _ = tx.unbounded_send(Action::Open);
            }
            QUIT => {
                let _ = tx.unbounded_send(Action::Quit);
            }
            _ => {}
        })));
        while let Some(a) = rx.next().await {
            if out.send(a).await.is_err() {
                return;
            }
        }
    })
}
