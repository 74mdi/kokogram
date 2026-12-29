//! Kokogram desktop UI: an iced view over `kokogram-client-core`. All chat logic lives in the core.
mod app;
#[cfg(any(windows, target_os = "macos"))]
mod tray;
#[cfg(target_os = "linux")]
#[path = "tray_linux.rs"]
mod tray;
pub mod anim;
pub mod appearance;
pub mod devices;
pub mod icons;
pub mod identity;
pub mod tokens;
#[allow(dead_code)]
#[path = "../../design/generated/tokens_iced.rs"]
pub mod design;

pub use app::run;
