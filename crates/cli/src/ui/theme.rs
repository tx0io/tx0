//! The colors and symbols of `tx0 ui`, as semantic roles defined once: the cool greys and
//! the cobalt of tx0's website on a dark or a light ground, the terminal's own 16 colors where
//! 24-bit and 256 colors are not available, and attributes alone with `NO_COLOR`. Box drawing
//! and signs fall back to ASCII where the locale is not UTF-8.

use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::border;
use tx0_config::Area;
use tx0_diagnostics::Severity;
use tx0_tui::ColorMode;

use super::highlight::Class;

/// A color for each kind of terminal: 24-bit on a dark ground, on a light ground, and one of
/// the 16 palette colors.
#[derive(Clone, Copy, Debug)]
struct Role {
    dark: u32,
    light: u32,
    ansi: Color,
}

const fn role(dark: u32, light: u32, ansi: Color) -> Role {
    Role { dark, light, ansi }
}

const BG: Role = role(0x000c_0e12, 0x00f4_f5f7, Color::Reset);
const SURFACE: Role = role(0x0013_161c, 0x00ec_eef2, Color::Reset);
const RAISED: Role = role(0x001b_1f28, 0x00ff_ffff, Color::Reset);
const LINE: Role = role(0x002b_303b, 0x00d3_d7de, Color::DarkGray);
const TEXT: Role = role(0x00e9_ecf1, 0x0010_1318, Color::Reset);
const MUTED: Role = role(0x009a_a1ad, 0x0059_6170, Color::DarkGray);
const FAINT: Role = role(0x005f_6673, 0x008d_94a0, Color::DarkGray);
const ACCENT: Role = role(0x008c_97ff, 0x001f_2de6, Color::Blue);
const ON_ACCENT: Role = role(0x000b_0c0e, 0x00ff_ffff, Color::Black);
const SELECTION: Role = role(0x0026_2c45, 0x00df_e3ff, Color::Reset);
const SELECTION_IDLE: Role = role(0x001e_222b, 0x00e3_e6eb, Color::Reset);
const ERROR: Role = role(0x00ff_7b93, 0x00c0_264d, Color::Red);
const WARNING: Role = role(0x00f2_b252, 0x009a_5800, Color::Yellow);
const NOTE: Role = role(0x008c_97ff, 0x0033_41d6, Color::Blue);
const GOOD: Role = role(0x005f_d0a5, 0x000b_7a55, Color::Green);
const NEW: Role = role(0x005f_d0bf, 0x000b_7a6e, Color::Cyan);
const FLASH: Role = role(0x001d_3b3a, 0x00d2_f2ec, Color::Reset);
const ADDED: Role = role(0x007e_e0b8, 0x000b_6e4a, Color::Green);
const ADDED_BG: Role = role(0x0013_291f, 0x00dc_f5e8, Color::Reset);
const REMOVED: Role = role(0x00ff_9aaa, 0x00a8_2848, Color::Red);
const REMOVED_BG: Role = role(0x0030_161c, 0x00fb_e1e6, Color::Reset);
const KEYWORD: Role = role(0x008c_97ff, 0x002f_3bd0, Color::Blue);
const FUNCTION: Role = role(0x00e9_ecf1, 0x0010_1318, Color::Reset);
const STRING: Role = role(0x005f_d0bf, 0x000b_7a6e, Color::Cyan);
const NUMBER: Role = role(0x00f0_8bbd, 0x00a8_326e, Color::Magenta);
const COMMENT: Role = role(0x006b_7280, 0x007a_8190, Color::DarkGray);
const SECURITY: Role = role(0x00ff_7b93, 0x00c0_264d, Color::Red);
const RELIABILITY: Role = role(0x00f2_b252, 0x009a_5800, Color::Yellow);
const MAINTAINABILITY: Role = role(0x007c_c4ff, 0x0015_65b0, Color::Cyan);
const PERFORMANCE: Role = role(0x00c5_9bff, 0x0070_34c8, Color::Magenta);

/// The signs and borders in use: Unicode, or ASCII where the terminal cannot show it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Symbols {
    pub(crate) error: &'static str,
    pub(crate) warning: &'static str,
    pub(crate) note: &'static str,
    pub(crate) new: &'static str,
    pub(crate) fixable: &'static str,
    pub(crate) crumb: &'static str,
    pub(crate) bar: &'static str,
    pub(crate) bar_empty: &'static str,
    pub(crate) gutter: &'static str,
    pub(crate) gutter_mark: &'static str,
    pub(crate) underline: &'static str,
    pub(crate) virtual_text: &'static str,
    pub(crate) dot: &'static str,
    pub(crate) ellipsis: &'static str,
    pub(crate) spinner: &'static [&'static str],
    pub(crate) sparks: &'static [&'static str],
    pub(crate) border: border::Set,
    pub(crate) unicode: bool,
}

const UNICODE: Symbols = Symbols {
    error: "●",
    warning: "▲",
    note: "◆",
    new: "+",
    fixable: "✓",
    crumb: " › ",
    bar: "█",
    bar_empty: "░",
    gutter: "│",
    gutter_mark: "┃",
    underline: "^",
    virtual_text: "╰─",
    dot: "·",
    ellipsis: "…",
    spinner: &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
    sparks: &["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"],
    border: border::ROUNDED,
    unicode: true,
};

const ASCII_BORDER: border::Set = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

const ASCII: Symbols = Symbols {
    error: "E",
    warning: "W",
    note: "N",
    new: "+",
    fixable: "*",
    crumb: " > ",
    bar: "#",
    bar_empty: ".",
    gutter: "|",
    gutter_mark: ">",
    underline: "^",
    virtual_text: "`-",
    dot: "-",
    ellipsis: "~",
    spinner: &["|", "/", "-", "\\"],
    sparks: &["_", ".", "-", "=", "+", "*", "#", "#"],
    border: ASCII_BORDER,
    unicode: false,
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Theme {
    pub(crate) mode: ColorMode,
    pub(crate) dark: bool,
    pub(crate) sym: &'static Symbols,
}

impl Theme {
    pub(crate) fn new(dark: bool, mode: ColorMode, unicode: bool) -> Self {
        Self { mode, dark, sym: if unicode { &UNICODE } else { &ASCII } }
    }

    /// Whether backgrounds are painted: with 24-bit and 256 colors.
    pub(crate) fn rich(&self) -> bool {
        matches!(self.mode, ColorMode::TrueColor | ColorMode::Indexed256)
    }

    fn color(&self, role: Role) -> Color {
        let rgb = if self.dark { role.dark } else { role.light };
        let [_, r, g, b] = rgb.to_be_bytes();
        match self.mode {
            ColorMode::TrueColor => Color::Rgb(r, g, b),
            ColorMode::Indexed256 => Color::Indexed(nearest_256(r, g, b)),
            ColorMode::Basic16 => role.ansi,
            ColorMode::None => Color::Reset,
        }
    }

    /// A background color, painted only where backgrounds are.
    fn background(&self, role: Role) -> Color {
        if self.rich() { self.color(role) } else { Color::Reset }
    }

    fn fg(&self, role: Role) -> Style {
        Style::new().fg(self.color(role))
    }

    pub(crate) fn base(&self) -> Style {
        Style::new().fg(self.color(TEXT)).bg(self.background(BG))
    }

    pub(crate) fn surface(&self) -> Style {
        Style::new().fg(self.color(TEXT)).bg(self.background(SURFACE))
    }

    pub(crate) fn raised(&self) -> Style {
        Style::new().fg(self.color(TEXT)).bg(self.background(RAISED))
    }

    pub(crate) fn text(&self) -> Style {
        self.fg(TEXT)
    }

    pub(crate) fn strong(&self) -> Style {
        self.fg(TEXT).add_modifier(Modifier::BOLD)
    }

    pub(crate) fn muted(&self) -> Style {
        let style = self.fg(MUTED);
        if self.mode == ColorMode::None { style.add_modifier(Modifier::DIM) } else { style }
    }

    pub(crate) fn faint(&self) -> Style {
        let style = self.fg(FAINT);
        if matches!(self.mode, ColorMode::None | ColorMode::Basic16) {
            style.add_modifier(Modifier::DIM)
        } else {
            style
        }
    }

    pub(crate) fn accent(&self) -> Style {
        let style = self.fg(ACCENT);
        if self.mode == ColorMode::None { style.add_modifier(Modifier::BOLD) } else { style }
    }

    /// A key in a hint: the accent, bold.
    pub(crate) fn key(&self) -> Style {
        self.fg(ACCENT).add_modifier(Modifier::BOLD)
    }

    /// Text on the accent color, such as the mode label.
    pub(crate) fn badge(&self) -> Style {
        if self.mode == ColorMode::None {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::new().fg(self.color(ON_ACCENT)).bg(self.color(ACCENT)).add_modifier(Modifier::BOLD)
        }
    }

    pub(crate) fn border(&self, focused: bool) -> Style {
        if focused { self.fg(ACCENT) } else { self.fg(LINE) }
    }

    /// The selected row: a tinted background, or reversed video without backgrounds.
    pub(crate) fn selected(&self, focused: bool) -> Style {
        if self.rich() {
            Style::new().bg(self.color(if focused { SELECTION } else { SELECTION_IDLE }))
        } else if focused {
            Style::new().add_modifier(Modifier::REVERSED)
        } else {
            Style::new().add_modifier(Modifier::BOLD)
        }
    }

    /// A row that changed a moment ago.
    pub(crate) fn flash(&self) -> Style {
        if self.rich() {
            Style::new().bg(self.color(FLASH))
        } else {
            Style::new().add_modifier(Modifier::BOLD)
        }
    }

    pub(crate) fn good(&self) -> Style {
        self.fg(GOOD)
    }

    pub(crate) fn new_mark(&self) -> Style {
        self.fg(NEW).add_modifier(Modifier::BOLD)
    }

    pub(crate) fn severity(&self, severity: Severity) -> Style {
        let style = self.fg(match severity {
            Severity::Error => ERROR,
            Severity::Warning => WARNING,
            Severity::Note => NOTE,
        });
        if severity == Severity::Error { style.add_modifier(Modifier::BOLD) } else { style }
    }

    pub(crate) fn sign(&self, severity: Severity) -> &'static str {
        match severity {
            Severity::Error => self.sym.error,
            Severity::Warning => self.sym.warning,
            Severity::Note => self.sym.note,
        }
    }

    pub(crate) fn area(&self, area: Area) -> Style {
        self.fg(match area {
            Area::Security => SECURITY,
            Area::Reliability => RELIABILITY,
            Area::Maintainability => MAINTAINABILITY,
            Area::Performance => PERFORMANCE,
        })
    }

    pub(crate) fn added(&self) -> Style {
        Style::new().fg(self.color(ADDED)).bg(self.background(ADDED_BG))
    }

    pub(crate) fn removed(&self) -> Style {
        let style = Style::new().fg(self.color(REMOVED)).bg(self.background(REMOVED_BG));
        if self.rich() { style } else { style.add_modifier(Modifier::CROSSED_OUT) }
    }

    /// The span of the selected finding in the code.
    pub(crate) fn span(&self, severity: Severity) -> Style {
        self.severity(severity).add_modifier(Modifier::UNDERLINED)
    }

    pub(crate) fn syntax(&self, class: Class) -> Style {
        if self.mode == ColorMode::None {
            return match class {
                Class::Keyword | Class::Directive => Style::new().add_modifier(Modifier::BOLD),
                Class::Comment => Style::new().add_modifier(Modifier::DIM),
                _ => Style::new(),
            };
        }
        let style = self.fg(match class {
            Class::Plain => TEXT,
            Class::Function => FUNCTION,
            Class::Keyword | Class::Directive => KEYWORD,
            Class::Str => STRING,
            Class::Number => NUMBER,
            Class::Comment => COMMENT,
            Class::Punct => MUTED,
        });
        match class {
            Class::Function => style.add_modifier(Modifier::BOLD),
            Class::Comment => style.add_modifier(Modifier::ITALIC),
            _ => style,
        }
    }
}

/// The nearest color of the 256-color palette: the 6x6x6 cube or the grey ramp.
fn nearest_256(r: u8, g: u8, b: u8) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let step = |v: u8| -> (u8, u8) {
        let (i, level) = LEVELS
            .iter()
            .enumerate()
            .min_by_key(|(_, l)| (i32::from(**l) - i32::from(v)).abs())
            .map_or((0, 0), |(i, l)| (i as u8, *l));
        (i, level)
    };
    let ((ri, rl), (gi, gl), (bi, bl)) = (step(r), step(g), step(b));
    let distance = |a: (u8, u8, u8)| {
        let d = |x: u8, y: u8| (i32::from(x) - i32::from(y)).pow(2);
        d(a.0, r) + d(a.1, g) + d(a.2, b)
    };
    let cube = 16 + 36 * ri + 6 * gi + bi;
    let average = (u16::from(r) + u16::from(g) + u16::from(b)) / 3;
    let grey_index = ((average.saturating_sub(8)) / 10).min(23) as u8;
    let grey = 8 + 10 * grey_index;
    if distance((grey, grey, grey)) < distance((rl, gl, bl)) { 232 + grey_index } else { cube }
}

/// Whether a background color is dark, by its relative luminance.
pub(crate) fn is_dark(r: u8, g: u8, b: u8) -> bool {
    let luminance = 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
    luminance < 128.0
}

/// The ground from `COLORFGBG` (`fg;bg` in palette numbers), which some terminals set.
pub(crate) fn dark_from_colorfgbg(value: &str) -> Option<bool> {
    let bg: u8 = value.rsplit(';').next()?.parse().ok()?;
    Some(!matches!(bg, 7 | 9..=15))
}

/// Whether the locale says the terminal shows UTF-8: `LC_ALL`, `LC_CTYPE`, then `LANG`, as C
/// programs look them up. Without any of them, UTF-8 is assumed, as nearly every terminal
/// today shows it; `TERM=linux` (the console) gets ASCII.
pub(crate) fn unicode_from_env(
    lc_all: Option<&str>,
    lc_ctype: Option<&str>,
    lang: Option<&str>,
    term: Option<&str>,
) -> bool {
    if term == Some("linux") {
        return false;
    }
    let locale = [lc_all, lc_ctype, lang].into_iter().flatten().find(|v| !v.is_empty());
    locale.is_none_or(|l| {
        let l = l.to_ascii_lowercase();
        l.contains("utf-8") || l.contains("utf8")
    })
}

#[cfg(test)]
mod tests {
    use super::{dark_from_colorfgbg, is_dark, nearest_256, unicode_from_env};

    #[test]
    fn grounds() {
        assert!(is_dark(12, 14, 18));
        assert!(!is_dark(238, 240, 243));
        assert_eq!(dark_from_colorfgbg("15;0"), Some(true));
        assert_eq!(dark_from_colorfgbg("0;15"), Some(false));
        assert_eq!(dark_from_colorfgbg("x"), None);
    }

    #[test]
    fn palette_and_locale() {
        assert_eq!(nearest_256(255, 0, 0), 196);
        assert_eq!(nearest_256(0, 0, 0), 16);
        assert_eq!(nearest_256(128, 128, 128), 244);
        assert!(unicode_from_env(None, None, Some("en_US.UTF-8"), Some("xterm")));
        assert!(!unicode_from_env(Some("C"), None, Some("en_US.UTF-8"), Some("xterm")));
        assert!(unicode_from_env(None, None, None, Some("xterm")));
        assert!(!unicode_from_env(None, None, Some("en_US.UTF-8"), Some("linux")));
    }
}
