//! What the terminal of a run can show, decided once from the environment.
//!
//! The output for terminals (colors, files under headers, a live line of progress) is used
//! only where a person reads it: standard output or standard error is a terminal, `TERM` is
//! not `dumb`, and `CI` is not set. Everywhere else the output is the plain format, byte for
//! byte, and machine formats never change. `NO_COLOR` turns colors off, `CLICOLOR_FORCE`
//! turns them on when the output is not a terminal, and `--color` decides over both.

use std::env;
use std::io::IsTerminal;

use tx0_diagnostics::Look;

/// The `--color` option.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorChoice {
    #[default]
    Auto,
    Always,
    Never,
}

impl ColorChoice {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            _ => None,
        }
    }
}

/// The facts about the terminal that the output depends on. The default is no terminal at
/// all, which gives the plain output: what tests and embedders get unless they ask.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "independent facts of the environment")]
pub struct Console {
    pub stdout_tty: bool,
    pub stderr_tty: bool,
    pub stdin_tty: bool,
    /// `NO_COLOR` is set and not empty.
    pub no_color: bool,
    /// `CLICOLOR_FORCE` is set and not `0`.
    pub force_color: bool,
    /// `TERM` is `dumb`.
    pub dumb: bool,
    /// `CI` is set, as continuous integration services do.
    pub ci: bool,
    /// The terminal shows OSC 8 hyperlinks, as far as its environment tells.
    pub hyperlinks: bool,
    /// Columns of the terminal, if known.
    pub columns: Option<u16>,
    pub choice: ColorChoice,
    /// The host name for `file:` hyperlinks.
    pub host: String,
    /// `--quiet`: no progress at all, also where it would be plain lines.
    pub quiet: bool,
}

/// Columns assumed when the terminal reports none.
const DEFAULT_COLUMNS: usize = 100;

impl Console {
    /// The console of this process.
    #[must_use]
    pub fn detect() -> Self {
        let var = |name: &str| env::var(name).ok();
        let set = |name: &str| var(name).is_some_and(|v| !v.is_empty());
        let term = var("TERM").unwrap_or_default();
        let columns = tx0_sys::term::columns()
            .or_else(|| var("COLUMNS").and_then(|c| c.trim().parse().ok()))
            .filter(|&c| c > 0);
        Self {
            stdout_tty: std::io::stdout().is_terminal(),
            stderr_tty: std::io::stderr().is_terminal(),
            stdin_tty: std::io::stdin().is_terminal(),
            no_color: set("NO_COLOR"),
            force_color: var("CLICOLOR_FORCE").is_some_and(|v| !v.is_empty() && v != "0"),
            dumb: term == "dumb",
            ci: var("CI").is_some_and(|v| !v.is_empty() && v != "0" && v != "false"),
            hyperlinks: hyperlinks(&var),
            columns,
            choice: ColorChoice::Auto,
            host: host(),
            quiet: false,
        }
    }

    /// Whether the environment is one where a person watches: neither a dumb terminal nor
    /// a CI service.
    fn attended(&self) -> bool {
        !self.dumb && !self.ci
    }

    /// Whether reports on standard output use the layout for terminals.
    #[must_use]
    pub fn rich(&self) -> bool {
        match self.choice {
            ColorChoice::Always => true,
            ColorChoice::Never => self.stdout_tty && self.attended(),
            ColorChoice::Auto => (self.force_color && !self.no_color) || (self.stdout_tty && self.attended()),
        }
    }

    /// Whether the terminal layout is in color.
    #[must_use]
    pub fn color(&self) -> bool {
        match self.choice {
            ColorChoice::Always => true,
            ColorChoice::Never => false,
            ColorChoice::Auto => self.rich() && !self.no_color,
        }
    }

    /// Whether what is drawn on standard error is in color.
    #[must_use]
    pub fn stderr_color(&self) -> bool {
        match self.choice {
            ColorChoice::Always => true,
            ColorChoice::Never => false,
            ColorChoice::Auto => self.stderr_tty && self.attended() && !self.no_color,
        }
    }

    /// Whether standard error shows a live line of progress.
    #[must_use]
    pub fn progress(&self) -> bool {
        self.stderr_tty && self.attended() && !self.quiet
    }

    /// Whether the interactive views of `tx0 watch` can run: keys come from a terminal and
    /// the view goes to one.
    #[must_use]
    pub fn interactive(&self) -> bool {
        self.stdin_tty && self.stdout_tty && self.attended()
    }

    /// Columns to draw in.
    #[must_use]
    pub fn width(&self) -> usize {
        self.columns.map_or(DEFAULT_COLUMNS, usize::from).max(20)
    }

    /// The `file:` URI of `root` with a trailing `/`, when paths should be hyperlinks.
    #[must_use]
    pub fn links(&self, root: &std::path::Path) -> Option<String> {
        if !(self.hyperlinks && self.stdout_tty && self.rich() && self.choice != ColorChoice::Never) {
            return None;
        }
        let root = root.to_str()?;
        let mut uri = format!("file://{}", self.host);
        let _ = tx0_diagnostics::uri_path(&mut uri, &root.replace('\\', "/"));
        if !uri.ends_with('/') {
            uri.push('/');
        }
        Some(uri)
    }

    /// The look of reports for the tree at `links`.
    #[must_use]
    pub fn look<'a>(&self, links: Option<&'a str>) -> Look<'a> {
        Look { color: self.color(), width: self.width(), links }
    }
}

/// Whether the terminal shows hyperlinks: `FORCE_HYPERLINK` decides, else the terminals
/// that are known to.
fn hyperlinks(var: &dyn Fn(&str) -> Option<String>) -> bool {
    if let Some(force) = var("FORCE_HYPERLINK") {
        return !force.is_empty() && force != "0";
    }
    if ["KITTY_WINDOW_ID", "WT_SESSION", "KONSOLE_VERSION", "WEZTERM_PANE", "GHOSTTY_RESOURCES_DIR"]
        .iter()
        .any(|name| var(name).is_some())
    {
        return true;
    }
    let program = var("TERM_PROGRAM").unwrap_or_default();
    if ["iTerm.app", "WezTerm", "vscode", "ghostty", "Hyper", "WarpTerminal"].contains(&program.as_str()) {
        return true;
    }
    if var("VTE_VERSION").and_then(|v| v.parse::<u32>().ok()).is_some_and(|v| v >= 5000) {
        return true;
    }
    let term = var("TERM").unwrap_or_default();
    ["kitty", "foot", "wezterm", "alacritty", "ghostty"].iter().any(|t| term.contains(t))
}

/// The name of this machine, for `file://host/path`; empty if unknown, which terminals take
/// as this machine too.
fn host() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .or_else(|| env::var("HOSTNAME").ok())
        .map(|h| h.trim().to_owned())
        .filter(|h| h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.'))
        .unwrap_or_default()
}

/// A count with a space between groups of three digits, as in `97 012`.
pub(crate) fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// A duration as people read it: `840 µs`, `84 ms`, `1.4 s`, `2 min 5 s`.
pub(crate) fn duration(elapsed: std::time::Duration) -> String {
    let micros = elapsed.as_micros();
    if micros < 1_000 {
        format!("{micros} µs")
    } else if micros < 10_000 {
        format!("{:.1} ms", elapsed.as_secs_f64() * 1000.0)
    } else if micros < 1_000_000 {
        format!("{} ms", micros / 1_000)
    } else if micros < 60_000_000 {
        format!("{:.1} s", elapsed.as_secs_f64())
    } else {
        let seconds = elapsed.as_secs();
        format!("{} min {} s", seconds / 60, seconds % 60)
    }
}

/// The noun for `n` things: `one` if `n` is 1, else `many`.
pub(crate) fn noun<'a>(n: impl TryInto<u8>, one: &'a str, many: &'a str) -> &'a str {
    if n.try_into().ok() == Some(1) { one } else { many }
}

/// `n` and the noun, in the plural unless `n` is 1.
pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", count(n), if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terminal() -> Console {
        Console { stdout_tty: true, stderr_tty: true, stdin_tty: true, ..Console::default() }
    }

    #[test]
    fn the_plain_output_is_kept_wherever_no_person_watches() {
        assert!(!Console::default().rich());
        assert!(!Console::default().progress());
        assert!(terminal().rich() && terminal().color() && terminal().progress());
        for console in [Console { ci: true, ..terminal() }, Console { dumb: true, ..terminal() }] {
            assert!(!console.rich() && !console.color() && !console.progress(), "{console:?}");
        }
    }

    #[test]
    fn colors_follow_no_color_clicolor_force_and_the_option() {
        assert!(terminal().rich() && !Console { no_color: true, ..terminal() }.color());
        let forced = Console { force_color: true, ..Console::default() };
        assert!(forced.rich() && forced.color() && !forced.progress());
        assert!(!Console { no_color: true, ..forced.clone() }.color());
        let always = Console { choice: ColorChoice::Always, no_color: true, ..Console::default() };
        assert!(always.rich() && always.color());
        let never = Console { choice: ColorChoice::Never, ..terminal() };
        assert!(never.rich() && !never.color() && never.progress());
        assert_eq!(never.links(std::path::Path::new("/p")), None);
    }

    #[test]
    fn links_name_the_host_and_escape_the_path() {
        let console = Console { hyperlinks: true, host: "box".into(), ..terminal() };
        assert_eq!(console.links(std::path::Path::new("/my code")).as_deref(), Some("file://box/my%20code/"));
        assert_eq!(terminal().links(std::path::Path::new("/p")), None);
    }

    #[test]
    fn numbers_read_as_in_the_documentation() {
        assert_eq!(count(7), "7");
        assert_eq!(count(1_204), "1 204");
        assert_eq!(count(97_012), "97 012");
        assert_eq!(count(1_000_000), "1 000 000");
        assert_eq!(duration(std::time::Duration::from_micros(840)), "840 µs");
        assert_eq!(duration(std::time::Duration::from_micros(8_400)), "8.4 ms");
        assert_eq!(duration(std::time::Duration::from_millis(84)), "84 ms");
        assert_eq!(duration(std::time::Duration::from_millis(1_440)), "1.4 s");
        assert_eq!(duration(std::time::Duration::from_secs(125)), "2 min 5 s");
        assert_eq!(plural(1, "file", "files"), "1 file");
        assert_eq!(plural(2, "file", "files"), "2 files");
    }
}
