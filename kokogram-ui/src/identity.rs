//! Profile-free identity: a username color and a server glyph, both derived from the name alone.
//! Keep in step with `tile()` and `fnv()` in design/gallery/gallery.js and the Compose twin.
use crate::design::Palette;
use iced::Color;

pub const GLYPHS: [&[u8]; 8] = [
    include_bytes!("../../design/glyphs/bar.svg"),
    include_bytes!("../../design/glyphs/cross.svg"),
    include_bytes!("../../design/glyphs/diamond.svg"),
    include_bytes!("../../design/glyphs/dot.svg"),
    include_bytes!("../../design/glyphs/grid.svg"),
    include_bytes!("../../design/glyphs/ring.svg"),
    include_bytes!("../../design/glyphs/slash.svg"),
    include_bytes!("../../design/glyphs/wave.svg"),
];

fn fnv(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for c in s.chars() {
        h ^= c as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

/// Index of the glyph and of the user color for a name (case-insensitive).
pub fn slot(name: &str) -> (usize, usize) {
    let h = fnv(&name.to_lowercase());
    let mixed = (h ^ (h >> 15)).wrapping_mul(2246822519) >> 16;
    ((h % 8) as usize, (mixed % 12) as usize)
}

pub fn user_color(p: &Palette, name: &str) -> Color {
    p.users[slot(name).1]
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color { r: a.r * t + b.r * (1.0 - t), g: a.g * t + b.g * (1.0 - t), b: a.b * t + b.b * (1.0 - t), a: 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_and_case_blind() {
        assert_eq!(slot("Koko HQ"), slot("koko hq"));
        assert_eq!(slot("koko hq"), (0, 6)); // same vector as web/src/lib/identity.test.ts
        // Same vectors as android/app/src/test/java/app/kokogram/design/IdentityTest.kt.
        for (n, want) in [("alice", (7, 6)), ("bob", (4, 4)), ("carol", (2, 7)), ("koko", (1, 1)), ("a", (4, 10)), ("zed_99", (3, 2)), ("hamdi", (6, 2)), ("x.y-z", (1, 4))] {
            assert_eq!(slot(n), want, "{n}");
        }
        assert!(slot("family").0 < 8 && slot("family").1 < 12);
    }
}
