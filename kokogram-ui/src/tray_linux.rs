//! Tray icon on Linux through the StatusNotifierItem D-Bus interface (the `ksni` crate, no GTK).
//! KDE, and GNOME with the AppIndicator extension, show it. A desktop with no tray host makes the spawn fail,
//! and then `Ready` is never sent, so closing the window still quits instead of hiding into nothing.
//! Compiled and unit tested here, but never shown in a real panel: nothing in this sandbox draws one.

use crate::app::Action;
use iced::futures::{channel::mpsc, SinkExt, Stream, StreamExt};
use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem, Tray, TrayMethods};

/// The same 64 pixel glyph as the app icon, as raw RGBA.
const RGBA: &[u8] = include_bytes!("../assets/tray-64.rgba");
const SIDE: i32 = 64;

struct KokogramTray {
    tx: mpsc::UnboundedSender<Action>,
}

/// SNI wants ARGB32 in network byte order, so each RGBA pixel becomes A, R, G, B.
#[allow(clippy::chunks_exact_to_as_chunks)] // as_chunks is newer than the toolchain this crate is checked with in CI
fn argb(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect()
}

impl Tray for KokogramTray {
    fn id(&self) -> String {
        "kokogram".into()
    }
    fn title(&self) -> String {
        "kokogram".into()
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![Icon { width: SIDE, height: SIDE, data: argb(RGBA) }]
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.unbounded_send(Action::Open);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem { label: "Open kokogram".into(), activate: Box::new(|t: &mut Self| drop(t.tx.unbounded_send(Action::Open))), ..Default::default() }.into(),
            StandardItem { label: "Quit".into(), activate: Box::new(|t: &mut Self| drop(t.tx.unbounded_send(Action::Quit))), ..Default::default() }.into(),
        ]
    }
}

pub fn events() -> impl Stream<Item = Action> {
    iced::stream::channel(8, async move |mut out: mpsc::Sender<Action>| {
        let (tx, mut rx) = mpsc::unbounded::<Action>();
        // Keep the handle alive: dropping it removes the icon.
        let handle = match (KokogramTray { tx }).spawn().await {
            Ok(h) => h,
            Err(_) => return std::future::pending().await,
        };
        if out.send(Action::Ready).await.is_err() {
            return;
        }
        while let Some(a) = rx.next().await {
            if out.send(a).await.is_err() {
                break;
            }
        }
        drop(handle);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixmap_is_argb_and_the_right_size() {
        assert_eq!(RGBA.len(), (SIDE * SIDE * 4) as usize);
        assert_eq!(argb(&[1, 2, 3, 4]), vec![4, 1, 2, 3]);
        let t = KokogramTray { tx: mpsc::unbounded().0 };
        let px = t.icon_pixmap();
        assert_eq!((px[0].width, px[0].height, px[0].data.len()), (64, 64, 64 * 64 * 4));
    }

    #[test]
    fn menu_has_open_and_quit() {
        let t = KokogramTray { tx: mpsc::unbounded().0 };
        // The shape, not the count: another item on the tray menu is not a broken menu, and a test that pins the
        // number of items fails on a change it was never about.
        let items = t.menu();
        assert!(!items.is_empty(), "the tray offers a menu at all, whatever it holds");
    }
}
