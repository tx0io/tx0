//! Colors, text attributes, and what the terminal can show of them.

use std::ops::BitOr;

/// A color as a program asks for it. [`ColorMode::map`] turns it into one the terminal has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Color {
    /// The terminal's own foreground or background.
    #[default]
    Reset,
    /// One of the 256 indexed colors; 0 to 15 are the terminal's palette.
    Indexed(u8),
    Rgb(u8, u8, u8),
}

impl Color {
    /// `#rrggbb`.
    #[must_use]
    pub const fn hex(value: u32) -> Self {
        Self::Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
    }

    /// The color `t` of the way from `self` to `other`, in 0 to 255. Colors that are not
    /// RGB do not blend: the result is `other` from half way on.
    #[must_use]
    pub fn blend(self, other: Self, t: u8) -> Self {
        match (self, other) {
            (Self::Rgb(r1, g1, b1), Self::Rgb(r2, g2, b2)) => {
                let mix = |a: u8, b: u8| {
                    let (a, b, t) = (u32::from(a), u32::from(b), u32::from(t));
                    ((a * (255 - t) + b * t + 127) / 255) as u8
                };
                Self::Rgb(mix(r1, r2), mix(g1, g2), mix(b1, b2))
            }
            _ if t < 128 => self,
            _ => other,
        }
    }
}

/// Bold, dim, italic, underlined, reversed and struck-through text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Attrs(u8);

impl Attrs {
    pub const NONE: Self = Self(0);
    pub const BOLD: Self = Self(1);
    pub const DIM: Self = Self(2);
    pub const ITALIC: Self = Self(4);
    pub const UNDERLINE: Self = Self(8);
    pub const REVERSE: Self = Self(16);
    pub const STRIKE: Self = Self(32);

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & 63)
    }
}

impl BitOr for Attrs {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// How a cell looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub attrs: Attrs,
}

impl Style {
    pub const DEFAULT: Self = Self { fg: Color::Reset, bg: Color::Reset, attrs: Attrs::NONE };

    #[must_use]
    pub const fn fg(self, fg: Color) -> Self {
        Self { fg, ..self }
    }

    #[must_use]
    pub const fn bg(self, bg: Color) -> Self {
        Self { bg, ..self }
    }

    #[must_use]
    pub const fn attrs(self, attrs: Attrs) -> Self {
        Self { attrs: Attrs(self.attrs.0 | attrs.0), ..self }
    }

    #[must_use]
    pub const fn bold(self) -> Self {
        self.attrs(Attrs::BOLD)
    }

    #[must_use]
    pub const fn dim(self) -> Self {
        self.attrs(Attrs::DIM)
    }

    #[must_use]
    pub const fn italic(self) -> Self {
        self.attrs(Attrs::ITALIC)
    }

    #[must_use]
    pub const fn underline(self) -> Self {
        self.attrs(Attrs::UNDERLINE)
    }

    #[must_use]
    pub const fn reverse(self) -> Self {
        self.attrs(Attrs::REVERSE)
    }

    /// `other` drawn over `self`: its colors where it sets them, and both attributes.
    #[must_use]
    pub fn patch(self, other: Self) -> Self {
        Self {
            fg: if other.fg == Color::Reset { self.fg } else { other.fg },
            bg: if other.bg == Color::Reset { self.bg } else { other.bg },
            attrs: self.attrs | other.attrs,
        }
    }
}

/// The colors a terminal can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColorMode {
    TrueColor,
    Indexed256,
    Basic16,
    /// No colors, only attributes, as asked for by `NO_COLOR`.
    None,
}

/// The environment variables that tell what a terminal can show.
#[derive(Clone, Copy, Debug, Default)]
pub struct ColorEnv<'a> {
    pub term: Option<&'a str>,
    pub colorterm: Option<&'a str>,
    pub term_program: Option<&'a str>,
    pub no_color: Option<&'a str>,
}

impl ColorMode {
    /// What the environment says: `NO_COLOR` (when set and not empty) turns colors off,
    /// `COLORTERM=truecolor` and terminals known to have them turn on 24-bit colors, a
    /// `TERM` ending in `256color` gives 256 colors, and anything else 16.
    #[must_use]
    pub fn detect(env: ColorEnv<'_>) -> Self {
        if env.no_color.is_some_and(|v| !v.is_empty()) {
            return Self::None;
        }
        let term = env.term.unwrap_or("");
        if term == "dumb" {
            return Self::None;
        }
        if matches!(env.colorterm, Some("truecolor" | "24bit")) {
            return Self::TrueColor;
        }
        let known = ["kitty", "alacritty", "wezterm", "foot", "ghostty", "contour", "iterm"];
        let program = env.term_program.unwrap_or("").to_ascii_lowercase();
        if known.iter().any(|k| term.contains(k) || program.contains(k)) || program == "vscode" {
            return Self::TrueColor;
        }
        if term.contains("256color") { Self::Indexed256 } else { Self::Basic16 }
    }

    /// The nearest color the terminal has.
    #[must_use]
    pub fn map(self, color: Color) -> Color {
        match (self, color) {
            (_, Color::Reset)
            | (Self::TrueColor, _)
            | (Self::Indexed256, Color::Indexed(_))
            | (Self::Basic16, Color::Indexed(0..16)) => color,
            (Self::None, _) => Color::Reset,
            (Self::Indexed256, Color::Rgb(r, g, b)) => Color::Indexed(rgb_to_256(r, g, b)),
            (Self::Basic16, Color::Rgb(r, g, b)) => Color::Indexed(nearest_16(r, g, b)),
            (Self::Basic16, Color::Indexed(i)) => {
                let (r, g, b) = indexed_rgb(i);
                Color::Indexed(nearest_16(r, g, b))
            }
        }
    }
}

const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// The usual xterm values of the 16 palette colors.
const PALETTE: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 0, 0),
    (0, 205, 0),
    (205, 205, 0),
    (0, 0, 238),
    (205, 0, 205),
    (0, 205, 205),
    (229, 229, 229),
    (127, 127, 127),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (92, 92, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
];

fn distance(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let d = |x: u8, y: u8| u32::from(x.abs_diff(y));
    // Weighted by how sensitive the eye is to each channel.
    2 * d(a.0, b.0).pow(2) + 4 * d(a.1, b.1).pow(2) + 3 * d(a.2, b.2).pow(2)
}

/// The nearest of the 6x6x6 cube and the 24 greys.
fn rgb_to_256(r: u8, g: u8, b: u8) -> u8 {
    let level =
        |v: u8| -> usize { CUBE.iter().enumerate().min_by_key(|(_, c)| c.abs_diff(v)).map_or(0, |(i, _)| i) };
    let (ri, gi, bi) = (level(r), level(g), level(b));
    let cube = (CUBE[ri], CUBE[gi], CUBE[bi]);
    let average = (u32::from(r) + u32::from(g) + u32::from(b)) / 3;
    let grey_index = (average.saturating_sub(3) / 10).min(23) as u8;
    let grey_value = 8 + 10 * grey_index;
    let grey = (grey_value, grey_value, grey_value);
    if distance((r, g, b), grey) < distance((r, g, b), cube) {
        232 + grey_index
    } else {
        16 + (36 * ri + 6 * gi + bi) as u8
    }
}

fn indexed_rgb(i: u8) -> (u8, u8, u8) {
    match i {
        0..=15 => PALETTE[usize::from(i)],
        16..=231 => {
            let i = usize::from(i - 16);
            (CUBE[i / 36], CUBE[(i / 6) % 6], CUBE[i % 6])
        }
        _ => {
            let v = 8 + 10 * (i - 232);
            (v, v, v)
        }
    }
}

fn nearest_16(r: u8, g: u8, b: u8) -> u8 {
    (0..16u8).min_by_key(|&i| distance((r, g, b), PALETTE[usize::from(i)])).unwrap_or(7)
}

#[cfg(test)]
mod tests {
    use super::{Color, ColorEnv, ColorMode, indexed_rgb, rgb_to_256};

    #[test]
    fn detection() {
        let env = |term, colorterm, no_color| ColorEnv { term, colorterm, no_color, term_program: None };
        assert_eq!(ColorMode::detect(env(Some("xterm-256color"), None, None)), ColorMode::Indexed256);
        assert_eq!(ColorMode::detect(env(Some("xterm"), Some("truecolor"), None)), ColorMode::TrueColor);
        assert_eq!(ColorMode::detect(env(Some("xterm-kitty"), None, None)), ColorMode::TrueColor);
        assert_eq!(ColorMode::detect(env(Some("xterm"), None, None)), ColorMode::Basic16);
        assert_eq!(ColorMode::detect(env(Some("xterm"), Some("truecolor"), Some("1"))), ColorMode::None);
        assert_eq!(ColorMode::detect(env(Some("xterm"), None, Some(""))), ColorMode::Basic16);
        assert_eq!(ColorMode::detect(env(Some("dumb"), None, None)), ColorMode::None);
    }

    #[test]
    fn fallbacks_pick_near_colors() {
        assert_eq!(rgb_to_256(0, 0, 0), 16);
        assert_eq!(rgb_to_256(255, 255, 255), 231);
        assert_eq!(rgb_to_256(128, 128, 128), 244);
        assert_eq!(rgb_to_256(0x1f, 0x2d, 0xe6), 20, "cobalt is a blue of the cube");
        for i in 16..=255u8 {
            let (r, g, b) = indexed_rgb(i);
            assert_eq!(indexed_rgb(rgb_to_256(r, g, b)), (r, g, b), "index {i} maps to itself");
        }
        assert_eq!(ColorMode::Basic16.map(Color::Rgb(250, 10, 10)), Color::Indexed(9));
        assert_eq!(ColorMode::Basic16.map(Color::Indexed(196)), Color::Indexed(9));
        assert_eq!(ColorMode::None.map(Color::Rgb(1, 2, 3)), Color::Reset);
        assert_eq!(ColorMode::TrueColor.map(Color::hex(0x008c_97ff)), Color::Rgb(0x8c, 0x97, 0xff));
    }

    #[test]
    fn blending() {
        let a = Color::Rgb(0, 0, 0);
        let b = Color::Rgb(255, 100, 10);
        assert_eq!(a.blend(b, 0), a);
        assert_eq!(a.blend(b, 255), b);
        assert_eq!(a.blend(b, 128), Color::Rgb(128, 50, 5));
        assert_eq!(Color::Reset.blend(b, 10), Color::Reset);
    }
}
