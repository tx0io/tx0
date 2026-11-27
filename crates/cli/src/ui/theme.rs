//! The colors of `tx0 ui`: the cool greys and the cobalt of tx0's website, on a light or a
//! dark ground, and the terminal's own 16 colors where 24-bit colors are not available.

use tx0_diagnostics::Severity;
use tx0_tui::{Color, ColorMode, Style};

use super::highlight::Class;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Theme {
    pub(crate) bg: Color,
    pub(crate) surface: Color,
    pub(crate) code_bg: Color,
    pub(crate) line: Color,
    pub(crate) line_strong: Color,
    pub(crate) ink: Color,
    pub(crate) muted: Color,
    pub(crate) accent: Color,
    pub(crate) on_accent: Color,
    pub(crate) selection: Color,
    pub(crate) selection_idle: Color,
    pub(crate) key: Color,
    pub(crate) string: Color,
    pub(crate) number: Color,
    pub(crate) comment: Color,
    pub(crate) error: Color,
    pub(crate) warning: Color,
    pub(crate) note: Color,
    pub(crate) added: Color,
    pub(crate) removed: Color,
    pub(crate) flash: Color,
    /// Whether colors are blended and backgrounds painted.
    pub(crate) rich: bool,
}

fn mix(a: Color, b: Color, share_of_a: u8) -> Color {
    b.blend(a, share_of_a)
}

impl Theme {
    /// The theme for a ground and what the terminal can show.
    pub(crate) fn new(dark: bool, mode: ColorMode) -> Self {
        match mode {
            ColorMode::TrueColor | ColorMode::Indexed256 => {
                if dark {
                    Self::dark()
                } else {
                    Self::light()
                }
            }
            ColorMode::Basic16 | ColorMode::None => Self::basic(dark),
        }
    }

    fn dark() -> Self {
        let bg = Color::hex(0x000c_0e12);
        let surface = Color::hex(0x0015_1820);
        let ink = Color::hex(0x00e9_ecf1);
        let accent = Color::hex(0x008c_97ff);
        Self {
            bg,
            surface,
            code_bg: surface,
            line: mix(ink, bg, 28),
            line_strong: mix(ink, bg, 51),
            ink,
            muted: Color::hex(0x009a_a1ad),
            accent,
            on_accent: Color::hex(0x000b_0c0e),
            selection: mix(accent, surface, 64),
            selection_idle: mix(ink, surface, 26),
            key: accent,
            string: Color::hex(0x005f_d0bf),
            number: Color::hex(0x00f0_8bbd),
            comment: Color::hex(0x0073_7a87),
            error: Color::hex(0x00f0_8bbd),
            warning: Color::hex(0x00f2_b252),
            note: accent,
            added: Color::hex(0x005f_d0bf),
            removed: Color::hex(0x00f0_8bbd),
            flash: mix(accent, surface, 110),
            rich: true,
        }
    }

    fn light() -> Self {
        let bg = Color::hex(0x00ee_f0f3);
        let surface = Color::hex(0x00e2_e5ea);
        let ink = Color::hex(0x000b_0c0e);
        let accent = Color::hex(0x001f_2de6);
        let paper = Color::hex(0x00fb_fcfd);
        Self {
            bg,
            surface,
            code_bg: paper,
            line: mix(ink, bg, 28),
            line_strong: mix(ink, bg, 51),
            ink,
            muted: Color::hex(0x005d_6470),
            accent,
            on_accent: Color::hex(0x00ff_ffff),
            selection: mix(accent, bg, 40),
            selection_idle: mix(ink, bg, 18),
            key: accent,
            string: Color::hex(0x000b_7a6e),
            number: Color::hex(0x00a8_326e),
            comment: Color::hex(0x0076_7d89),
            error: Color::hex(0x00a8_326e),
            warning: Color::hex(0x009a_5800),
            note: accent,
            added: Color::hex(0x000b_7a6e),
            removed: Color::hex(0x00a8_326e),
            flash: mix(accent, bg, 70),
            rich: true,
        }
    }

    /// The terminal's palette: no backgrounds, selection by reversed video.
    fn basic(dark: bool) -> Self {
        let blue = Color::Indexed(if dark { 12 } else { 4 });
        Self {
            bg: Color::Reset,
            surface: Color::Reset,
            code_bg: Color::Reset,
            line: Color::Indexed(8),
            line_strong: Color::Indexed(if dark { 7 } else { 8 }),
            ink: Color::Reset,
            muted: Color::Indexed(8),
            accent: blue,
            on_accent: Color::Indexed(if dark { 0 } else { 15 }),
            selection: Color::Reset,
            selection_idle: Color::Reset,
            key: blue,
            string: Color::Indexed(6),
            number: Color::Indexed(5),
            comment: Color::Indexed(8),
            error: Color::Indexed(if dark { 9 } else { 1 }),
            warning: Color::Indexed(if dark { 11 } else { 3 }),
            note: blue,
            added: Color::Indexed(if dark { 10 } else { 2 }),
            removed: Color::Indexed(if dark { 9 } else { 1 }),
            flash: Color::Reset,
            rich: false,
        }
    }

    pub(crate) fn base(&self) -> Style {
        Style::DEFAULT.fg(self.ink).bg(self.bg)
    }

    pub(crate) fn panel(&self) -> Style {
        Style::DEFAULT.fg(self.ink).bg(self.bg)
    }

    pub(crate) fn code(&self) -> Style {
        Style::DEFAULT.fg(self.ink).bg(self.code_bg)
    }

    pub(crate) fn muted(&self) -> Style {
        Style::DEFAULT.fg(self.muted)
    }

    pub(crate) fn border(&self, focused: bool) -> Style {
        Style::DEFAULT.fg(if focused { self.accent } else { self.line_strong })
    }

    /// The selected row: a tinted background, or reversed video without colors.
    pub(crate) fn selected(&self, focused: bool) -> Style {
        if self.rich {
            Style::DEFAULT.bg(if focused { self.selection } else { self.selection_idle })
        } else if focused {
            Style::DEFAULT.reverse()
        } else {
            Style::DEFAULT.bold()
        }
    }

    pub(crate) fn severity(&self, severity: Severity) -> Color {
        match severity {
            Severity::Error => self.error,
            Severity::Warning => self.warning,
            Severity::Note => self.note,
        }
    }

    pub(crate) fn syntax(&self, class: Class) -> Style {
        let fg = match class {
            Class::Plain | Class::Function => self.ink,
            Class::Keyword | Class::Directive => self.key,
            Class::Str => self.string,
            Class::Number => self.number,
            Class::Comment => self.comment,
            Class::Punct => self.muted,
        };
        let style = Style::DEFAULT.fg(fg);
        match class {
            Class::Function => style.bold(),
            Class::Comment => style.italic(),
            _ => style,
        }
    }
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

#[cfg(test)]
mod tests {
    use super::{dark_from_colorfgbg, is_dark};

    #[test]
    fn grounds() {
        assert!(is_dark(12, 14, 18));
        assert!(!is_dark(238, 240, 243));
        assert_eq!(dark_from_colorfgbg("15;0"), Some(true));
        assert_eq!(dark_from_colorfgbg("0;15"), Some(false));
        assert_eq!(dark_from_colorfgbg("x"), None);
    }
}
