//! The human format for a terminal: findings grouped by file under a header, each with a
//! symbol for its level, the excerpt with the span underlined, notes, and the fix as the
//! lines it changes. Colors and hyperlinks are optional, and lines are cut to the width of
//! the terminal rather than wrapped.
//!
//! ```text
//! server/conn.go
//!  ✖ error  the error returned by Close is ignored  tx0/go:unchecked-error
//!     ╭─ 12:5  3fa9c2e1
//!  12 │     conn.Close()
//!     │     ^^^^^^^^^^^^ returns an error
//!     · note: a failed close can lose buffered writes
//!     · fix (safe): check the error
//!     │ - conn.Close()
//!     │ + _ = conn.Close()
//! ```

use std::collections::BTreeMap;
use std::fmt;

use crate::render::{Located, Sources, TAB_WIDTH, excerpt_parts, locate, position};
use crate::{Finding, Severity, edit_hunks};

/// How a report is drawn on a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look<'a> {
    /// Whether to use colors and bold text.
    pub color: bool,
    /// Columns of the terminal; lines of source are cut to fit.
    pub width: usize,
    /// The URI of the root with a trailing `/`, such as `file://host/home/me/project/`;
    /// paths become hyperlinks to it. `None` for no hyperlinks.
    pub links: Option<&'a str>,
}

impl Look<'_> {
    /// Without colors and hyperlinks, at `width` columns.
    #[must_use]
    pub const fn plain(width: usize) -> Self {
        Look { color: false, width, links: None }
    }
}

/// Colors and attributes, as SGR parameters of the 16 colors every terminal has, so the
/// output follows the terminal's own palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Bold,
    Dim,
    Red,
    Yellow,
    Cyan,
    Green,
    BoldRed,
    BoldYellow,
    BoldCyan,
    BoldGreen,
}

impl Paint {
    const fn sgr(self) -> &'static str {
        match self {
            Self::Bold => "1",
            Self::Dim => "2",
            Self::Red => "31",
            Self::Yellow => "33",
            Self::Cyan => "36",
            Self::Green => "32",
            Self::BoldRed => "1;31",
            Self::BoldYellow => "1;33",
            Self::BoldCyan => "1;36",
            Self::BoldGreen => "1;32",
        }
    }

    /// The paint of a level.
    #[must_use]
    pub const fn of(severity: Severity) -> Self {
        match severity {
            Severity::Error => Self::BoldRed,
            Severity::Warning => Self::BoldYellow,
            Severity::Note => Self::BoldCyan,
        }
    }
}

/// The symbol of a level.
#[must_use]
pub const fn symbol(severity: Severity) -> char {
    match severity {
        Severity::Error => '✖',
        Severity::Warning => '▲',
        Severity::Note => '●',
    }
}

/// Writes `text` in `paint` when `look` has colors, else as it is.
///
/// # Errors
///
/// Errors of `out`.
pub fn paint(out: &mut dyn fmt::Write, look: &Look<'_>, paint: Paint, text: &str) -> fmt::Result {
    if look.color && !text.is_empty() {
        write!(out, "\x1b[{}m{text}\x1b[0m", paint.sgr())
    } else {
        out.write_str(text)
    }
}

/// Writes `text` as a hyperlink to `path` below the root, when `look` has hyperlinks.
///
/// # Errors
///
/// Errors of `out`.
pub fn link(
    out: &mut dyn fmt::Write,
    look: &Look<'_>,
    path: &str,
    text: impl FnOnce(&mut dyn fmt::Write) -> fmt::Result,
) -> fmt::Result {
    let Some(root) = look.links else { return text(out) };
    out.write_str("\x1b]8;;")?;
    out.write_str(root)?;
    uri_path(out, path)?;
    out.write_str("\x1b\\")?;
    text(out)?;
    out.write_str("\x1b]8;;\x1b\\")
}

/// Writes `path` with the bytes a URI cannot hold escaped.
///
/// # Errors
///
/// Errors of `out`.
pub fn uri_path(out: &mut dyn fmt::Write, path: &str) -> fmt::Result {
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            out.write_char(char::from(byte))?;
        } else {
            write!(out, "%{byte:02X}")?;
        }
    }
    Ok(())
}

/// The report as [`write_terminal`] writes it.
#[must_use]
pub fn terminal(findings: &[Finding], ids: &[String], sources: &Sources<'_>, look: &Look<'_>) -> String {
    let findings: Vec<&Finding> = findings.iter().collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut out = String::new();
    let _ = write_terminal(&mut out, &findings, &ids, sources, look);
    out
}

/// Lines of a fix shown under a finding; a longer fix ends with a line that says so.
const FIX_LINES: usize = 6;

/// Writes the findings, which come sorted by path, grouped under a header per file.
///
/// # Errors
///
/// Errors of `out`.
pub fn write_terminal(
    out: &mut dyn fmt::Write,
    findings: &[&Finding],
    ids: &[&str],
    sources: &Sources<'_>,
    look: &Look<'_>,
) -> fmt::Result {
    let mut cache = BTreeMap::new();
    let mut i = 0;
    while i < findings.len() {
        let path = findings[i].path.as_str();
        let count = findings[i..].iter().take_while(|f| f.path == path).count();
        header(out, look, path, count)?;
        for (k, finding) in findings[i..i + count].iter().enumerate() {
            locate(sources, &mut cache, path);
            write_finding(out, look, &cache, finding, ids.get(i + k).copied())?;
        }
        out.write_char('\n')?;
        i += count;
    }
    Ok(())
}

fn header(out: &mut dyn fmt::Write, look: &Look<'_>, path: &str, count: usize) -> fmt::Result {
    link(out, look, path, |out| paint(out, look, Paint::Bold, path))?;
    if count > 1 {
        out.write_str("  ")?;
        paint(out, look, Paint::Dim, &format!("{count} findings"))?;
    }
    out.write_char('\n')
}

fn write_finding(
    out: &mut dyn fmt::Write,
    look: &Look<'_>,
    cache: &BTreeMap<&str, Located<'_>>,
    finding: &Finding,
    id: Option<&str>,
) -> fmt::Result {
    let located = cache.get(finding.path.as_str());
    let start = position(cache, &finding.path, finding.span.start);
    let lines = || {
        std::iter::once((finding.span, "")).chain(finding.labels.iter().map(|l| (l.span, l.message.as_str())))
    };
    let shown: Vec<(u32, &str, usize, usize, &str)> = located
        .map(|l| {
            lines()
                .filter_map(|(span, message)| {
                    excerpt_parts(l, span).map(|(n, line, indent, carets)| (n, line, indent, carets, message))
                })
                .collect()
        })
        .unwrap_or_default();
    let gutter = shown.iter().map(|s| digits(s.0 + 1)).max().unwrap_or(1).max(2);

    // The title: symbol, level, message, and the rule where it fits.
    let level = finding.severity;
    let severity = format!(" {} {}", symbol(level), level.as_str());
    paint(out, look, Paint::of(level), &severity)?;
    out.write_str("  ")?;
    paint(out, look, Paint::Bold, &finding.message)?;
    let used = width(&severity) + 2 + width(&finding.message);
    if used + 2 + finding.rule.len() <= look.width {
        out.write_str("  ")?;
        paint(out, look, Paint::Dim, &finding.rule)?;
        out.write_char('\n')?;
    } else {
        out.write_char('\n')?;
        spaces(out, gutter + 2)?;
        paint(out, look, Paint::Dim, &finding.rule)?;
        out.write_char('\n')?;
    }

    // Where, and the id to act on it.
    spaces(out, gutter + 2)?;
    paint(out, look, Paint::Dim, "╭─ ")?;
    let place = format!("{}:{}", start.line + 1, start.column_utf8 + 1);
    link(out, look, &finding.path, |out| out.write_str(&place))?;
    if let Some(id) = id {
        out.write_str("  ")?;
        paint(out, look, Paint::Dim, id)?;
    }
    out.write_char('\n')?;

    for (number, line, indent, carets, message) in &shown {
        excerpt(out, look, gutter, level, (*number, line, *indent, *carets), message)?;
    }
    for note in &finding.notes {
        bar(out, look, gutter, "·")?;
        paint(out, look, Paint::Bold, "note")?;
        writeln!(out, ": {note}")?;
    }
    if let Some(fix) = &finding.fix {
        bar(out, look, gutter, "·")?;
        paint(out, look, Paint::BoldGreen, "fix")?;
        writeln!(out, " ({}): {}", fix.applicability.as_str(), fix.description)?;
        if let Some(located) = located {
            fix_lines(out, look, gutter, located.text, finding)?;
        }
    }
    Ok(())
}

/// The gutter of a line that holds no number, ending in `mark`.
fn bar(out: &mut dyn fmt::Write, look: &Look<'_>, gutter: usize, mark: &str) -> fmt::Result {
    spaces(out, gutter + 2)?;
    paint(out, look, Paint::Dim, mark)?;
    out.write_char(' ')
}

/// The lines a fix removes and adds, at most [`FIX_LINES`].
fn fix_lines(
    out: &mut dyn fmt::Write,
    look: &Look<'_>,
    gutter: usize,
    text: &str,
    finding: &Finding,
) -> fmt::Result {
    let Some(fix) = &finding.fix else { return Ok(()) };
    let Ok(hunks) = edit_hunks(text, &fix.edits, 0) else { return Ok(()) };
    let changed: Vec<&str> = hunks
        .lines()
        .filter(|l| (l.starts_with('-') || l.starts_with('+')) && !l.starts_with("---"))
        .collect();
    let room = look.width.saturating_sub(gutter + 4).max(8);
    for line in changed.iter().take(FIX_LINES) {
        bar(out, look, gutter, "│")?;
        let (sign, rest) = line.split_at(1);
        let paint_of = if sign == "-" { Paint::Red } else { Paint::Green };
        let shown = cut(&expand(rest), room.saturating_sub(2));
        paint(out, look, paint_of, &format!("{sign} {shown}"))?;
        out.write_char('\n')?;
    }
    if changed.len() > FIX_LINES {
        bar(out, look, gutter, "│")?;
        paint(out, look, Paint::Dim, &format!("… {} more lines", changed.len() - FIX_LINES))?;
        out.write_char('\n')?;
    }
    Ok(())
}

/// One line of source with the span underlined below it, cut to the width so that the
/// span stays in view.
fn excerpt(
    out: &mut dyn fmt::Write,
    look: &Look<'_>,
    gutter: usize,
    level: Severity,
    (number, line, indent, carets): (u32, &str, usize, usize),
    message: &str,
) -> fmt::Result {
    let room = look.width.saturating_sub(gutter + 4).max(16);
    let text = expand(line);
    let total = width(&text);
    // The first column shown: the start, unless the span would be out of view.
    let from = if total <= room || indent + carets.min(room / 2) < room {
        0
    } else {
        indent.saturating_sub(room / 3)
    };
    let mut shown: String = text.chars().skip(from).collect();
    let mut offset = 0;
    if from > 0 {
        shown.insert(0, '…');
        offset = 1;
    }
    let shown = cut(&shown, room);
    paint(out, look, Paint::Dim, &format!(" {:>gutter$} │ ", number + 1))?;
    out.write_str(shown.trim_end())?;
    out.write_char('\n')?;
    bar(out, look, gutter, "│")?;
    let at = (indent + offset).saturating_sub(from).min(room.saturating_sub(1));
    spaces(out, at)?;
    let marks = carets.min(room.saturating_sub(at).max(1));
    paint(out, look, Paint::of(level), &"^".repeat(marks))?;
    if !message.is_empty() {
        out.write_char(' ')?;
        paint(out, look, Paint::of(level), message)?;
    }
    out.write_char('\n')
}

/// `line` with tabs expanded and control characters made visible.
fn expand(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for c in line.chars() {
        match c {
            '\t' => out.extend(std::iter::repeat_n(' ', TAB_WIDTH)),
            c if c.is_control() => out.push('�'),
            c => out.push(c),
        }
    }
    out
}

/// `text` cut to `room` columns, ending with `…` when it was longer.
fn cut(text: &str, room: usize) -> String {
    if width(text) <= room {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(room.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Columns of `text`, one per character.
fn width(text: &str) -> usize {
    text.chars().count()
}

fn digits(mut n: u32) -> usize {
    let mut count = 1;
    while n >= 10 {
        n /= 10;
        count += 1;
    }
    count
}

fn spaces(out: &mut dyn fmt::Write, n: usize) -> fmt::Result {
    for _ in 0..n {
        out.write_char(' ')?;
    }
    Ok(())
}
