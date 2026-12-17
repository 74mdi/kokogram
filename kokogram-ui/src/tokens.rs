//! Layout breakpoints. Colors, spacing and motion come from design/tokens.json via `design` (generated).
use crate::design::{Theme, BREAKPOINT_DESKTOP, BREAKPOINT_TABLET};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// One pane at a time: the chat list, then the open chat.
    Phone,
    /// Chat list and the open chat side by side. Group members open from the header.
    Tablet,
    /// The same two panes at the widest breakpoint.
    Desktop,
}

pub fn layout_for(width: f32) -> Layout {
    if width < BREAKPOINT_TABLET {
        Layout::Phone
    } else if width < BREAKPOINT_DESKTOP {
        Layout::Tablet
    } else {
        Layout::Desktop
    }
}

impl Theme {
    pub fn name(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::Amoled => "amoled",
            Theme::Contrast => "contrast",
        }
    }

    pub fn from_name(n: &str) -> Theme {
        match n {
            "light" => Theme::Light,
            "amoled" => Theme::Amoled,
            "contrast" => Theme::Contrast,
            _ => Theme::Dark,
        }
    }

    pub fn next(self) -> Theme {
        match self {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Amoled,
            Theme::Amoled => Theme::Contrast,
            Theme::Contrast => Theme::Dark,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn breakpoints_follow_tokens() {
        assert_eq!(layout_for(360.0), Layout::Phone);
        assert_eq!(layout_for(719.9), Layout::Phone);
        assert_eq!(layout_for(720.0), Layout::Tablet);
        assert_eq!(layout_for(1080.0), Layout::Desktop);
    }
    #[test]
    fn theme_names_round_trip() {
        let mut t = Theme::Dark;
        for _ in 0..4 {
            assert_eq!(Theme::from_name(t.name()), t);
            t = t.next();
        }
        assert_eq!(t, Theme::Dark);
    }
}
