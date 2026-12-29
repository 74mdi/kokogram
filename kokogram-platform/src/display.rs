//! The size of the screen the window is about to open on.
//!
//! A window opened wider than the screen loses its right-hand controls, and whether it is clamped is the window
//! manager's business: with one, the window is fitted to the work area; without one (a bare X session, a kiosk, Xvfb in
//! the desktop's own drives) it is not, and the controls are simply off the edge. Nothing in the UI toolkit this client
//! uses can ask for the screen, so the platform asks the display server.
//!
//! Linux only, and only where the display server can answer: `xrandr` on X11. Under Wayland `xrandr` has nothing to
//! report and the compositor sizes the window itself, so this returns `None` and the caller keeps its default.

use std::process::Command;

/// The current size of the first connected output, in logical pixels.
pub fn usable_size() -> Option<(f32, f32)> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return None;
    }
    let out = Command::new("xrandr").arg("--current").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut connected = false;
    for line in text.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') {
            // An output line: "DP-1 connected primary 1920x1080+0+0 (normal left inverted right x axis y axis) 527mm x 296mm"
            connected = line.contains(" connected");
            if connected {
                for word in line.split_whitespace() {
                    if let Some((w, h)) = mode(word) {
                        return Some((w, h));
                    }
                }
            }
            continue;
        }
        // A mode line under a connected output: the one marked `*` is the one in use.
        if connected && line.contains('*') {
            for word in line.split_whitespace() {
                let word = word.trim_end_matches('*').trim_end_matches('+');
                if let Some((w, h)) = mode(word) {
                    return Some((w, h));
                }
            }
        }
    }
    None
}

/// "1920x1080" or "1920x1080+0+0" as a size, ignoring anything that is not a mode.
fn mode(word: &str) -> Option<(f32, f32)> {
    let head = word.split('+').next()?;
    let (w, h) = head.split_once('x')?;
    let w: f32 = w.parse().ok()?;
    let h: f32 = h.parse().ok()?;
    (w >= 320.0 && h >= 240.0).then_some((w, h))
}

#[cfg(test)]
mod tests {
    use super::mode;

    #[test]
    fn a_mode_is_a_width_and_a_height_and_nothing_else() {
        assert_eq!(mode("1920x1080"), Some((1920.0, 1080.0)));
        assert_eq!(mode("1366x768+0+0"), Some((1366.0, 768.0)));
        assert_eq!(mode("1920x1080i"), None, "an interlaced mode is not a size this reads");
        assert_eq!(mode("60.00"), None, "a refresh rate is not a size");
        assert_eq!(mode("10x10"), None, "too small to be a screen");
    }
}
