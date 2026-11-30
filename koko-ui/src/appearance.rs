//! Per-device appearance: theme, accent color, control shape. Mirrors the web client's settings.
//! Stored as three `key=value` lines in the data dir. Never sent to the server.
use crate::design::{self, Palette, Theme};
use iced::Color;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Rounded,
    Sharp,
    Pill,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Rounded, Shape::Sharp, Shape::Pill];
    pub fn name(self) -> &'static str {
        match self {
            Shape::Rounded => "rounded",
            Shape::Sharp => "sharp",
            Shape::Pill => "pill",
        }
    }
    pub fn from_name(s: &str) -> Shape {
        Shape::ALL.into_iter().find(|x| x.name() == s).unwrap_or(Shape::Sharp)
    }
}

static SHAPE: AtomicU8 = AtomicU8::new(1);

pub fn set_shape(s: Shape) {
    SHAPE.store(s as u8, Ordering::Relaxed);
}

fn pick(rounded: f32, sharp: f32, pill: f32) -> f32 {
    match SHAPE.load(Ordering::Relaxed) {
        1 => sharp,
        2 => pill,
        _ => rounded,
    }
}

// Same scale as the web client's --r-* overrides.
pub fn r_sm() -> f32 { pick(8.0, 3.0, 16.0) }
pub fn r_md() -> f32 { pick(14.0, 5.0, 22.0) }
pub fn r_lg() -> f32 { pick(22.0, 10.0, 30.0) }
pub fn r_row() -> f32 { pick(10.0, 4.0, 18.0) }

pub const PRESETS: [(&str, [u8; 3]); 6] = [
    ("blue", [0x8f, 0xb4, 0xe8]),
    ("green", [0x8f, 0xd0, 0xa0]),
    ("amber", [0xe6, 0xc2, 0x74]),
    ("rose", [0xd8, 0x97, 0xb8]),
    ("violet", [0xb8, 0x97, 0xd8]),
    ("teal", [0x97, 0xd8, 0xd8]),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Appearance {
    pub theme: Theme,
    pub shape: Shape,
    pub accent: Option<[u8; 3]>,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance { theme: Theme::Dark, shape: Shape::Sharp, accent: None }
    }
}

pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn lin(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// Text color that stays readable on the accent: near-black on light accents, white on dark ones.
pub fn on_accent(c: [u8; 3]) -> Color {
    let l = 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
    if l > 0.179 { Color::from_rgb8(11, 11, 11) } else { Color::WHITE }
}

impl Appearance {
    pub fn parse(text: &str) -> Appearance {
        let mut a = Appearance::default();
        for line in text.lines() {
            match line.split_once('=') {
                Some(("theme", v)) => a.theme = Theme::from_name(v.trim()),
                Some(("shape", v)) => a.shape = Shape::from_name(v.trim()),
                Some(("accent", v)) => a.accent = parse_hex(v),
                _ => {}
            }
        }
        a
    }

    pub fn serialize(&self) -> String {
        format!("theme={}\nshape={}\naccent={}\n", self.theme.name(), self.shape.name(), self.accent.map(hex).unwrap_or_default())
    }

    /// The palette for this appearance. Without a custom accent it is the static theme palette.
    pub fn palette(&self) -> Palette {
        let b = design::palette(self.theme);
        let mut p = Palette { users: b.users, ..copy(b) };
        if let Some(c) = self.accent {
            p.accent = Color::from_rgb8(c[0], c[1], c[2]);
            p.on_accent = on_accent(c);
        }
        p
    }
}

fn copy(b: &Palette) -> Palette {
    Palette { bg: b.bg, surface: b.surface, surface2: b.surface2, highlight: b.highlight, ink: b.ink, ink2: b.ink2, ink3: b.ink3, line: b.line, accent: b.accent, on_accent: b.on_accent, ok: b.ok, warn: b.warn, danger: b.danger, mention: b.mention, scrim: b.scrim, users: b.users }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_roundtrip_and_rejects_junk() {
        assert_eq!(parse_hex("#d897b8"), Some([0xd8, 0x97, 0xb8]));
        assert_eq!(hex([1, 2, 255]), "#0102ff");
        for bad in ["", "#12345", "zzzzzz", "#1234567", "#12345é"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
    #[test]
    fn file_roundtrip_and_defaults() {
        let a = Appearance { theme: Theme::Amoled, shape: Shape::Pill, accent: Some([0xd8, 0x97, 0xb8]) };
        assert_eq!(Appearance::parse(&a.serialize()), a);
        assert_eq!(Appearance::parse("theme=nope\nshape=zzz\naccent=bad"), Appearance::default());
    }
    #[test]
    fn readable_text_on_accent() {
        assert_eq!(on_accent([0xe6, 0xc2, 0x74]), Color::from_rgb8(11, 11, 11));
        assert_eq!(on_accent([0x10, 0x20, 0x60]), Color::WHITE);
    }
    #[test]
    fn shape_scale_matches_web() {
        set_shape(Shape::Sharp);
        assert_eq!((r_sm(), r_md(), r_lg(), r_row()), (3.0, 5.0, 10.0, 4.0));
        set_shape(Shape::Rounded);
        assert_eq!((r_sm(), r_md(), r_lg(), r_row()), (8.0, 14.0, 22.0, 10.0));
    }
}
