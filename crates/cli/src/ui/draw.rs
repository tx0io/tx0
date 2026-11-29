//! Drawing `tx0 ui` with ratatui: a title line and a hint bar that changes with the view at
//! the top, the view in the middle, the crumbs or the line being typed at the bottom, and
//! popups over it. Only the rows that are visible are built, so a list of a hundred
//! thousand findings costs what the screen shows.

use std::fmt::Write as _;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use tx0_config::Area;
use tx0_diagnostics::{Applicability, Finding, Severity};

use super::app::{App, Confirm, Mode, Source};
use super::command::SHOWN;
use super::engine::Watch;
use super::highlight::Class;
use super::model::{Counts, Key, short_rule};
use super::settings::Section;
use super::theme::Theme;
use super::views::{Kind, OverviewPane};
use super::words;

/// The smallest screen the interface draws on.
pub(crate) const MIN: (u16, u16) = (60, 16);

pub(crate) fn draw(app: &mut App, frame: &mut Frame<'_>) {
    let area = frame.area();
    let theme = app.theme;
    frame.buffer_mut().set_style(area, theme.base());
    app.hits = super::app::Hits::default();
    app.status.frames = app.status.frames.wrapping_add(1);
    note_rate(app);
    if area.width < MIN.0 || area.height < MIN.1 {
        let text =
            format!("tx0 ui needs {}x{}; this terminal is {}x{}.", MIN.0, MIN.1, area.width, area.height);
        let y = area.y + area.height / 2;
        frame.buffer_mut().set_stringn(area.x, y, text, usize::from(area.width), theme.muted());
        return;
    }
    let [title, hints, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Min(4),
        Constraint::Length(1),
    ])
    .areas(area);
    app.hits.body = body;
    match app.view().kind {
        Kind::Overview => overview(app, frame, body),
        Kind::Groups(key) => groups(app, frame, body, key),
        Kind::Findings => findings(app, frame, body),
        Kind::Detail => detail(app, frame, body),
        Kind::Settings => settings(app, frame, body),
    }
    title_line(app, frame.buffer_mut(), title);
    hint_bar(app, frame.buffer_mut(), hints);
    footer_line(app, frame, footer);
    popups(app, frame, body);
}

// Small helpers.

/// A number with thousands separated: `12,345`.
pub(crate) fn num(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn width_of(text: &str) -> usize {
    Span::raw(text).width()
}

/// `text` cut to `width` columns from the left, keeping its end: `…/drivers/net/foo.c`.
fn keep_end(text: &str, width: usize, ellipsis: &str) -> String {
    if width_of(text) <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = width_of(ellipsis);
    for c in text.chars().rev() {
        let w = width_of(c.encode_utf8(&mut [0; 4]));
        if used + w > width {
            break;
        }
        used += w;
        out.insert(0, c);
    }
    format!("{ellipsis}{out}")
}

/// `text` cut to `width` columns, with an ellipsis when it was longer.
fn cut(text: &str, width: usize, ellipsis: &str) -> String {
    if width_of(text) <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = width_of(ellipsis);
    for c in text.chars() {
        let w = width_of(c.encode_utf8(&mut [0; 4]));
        if used + w > width {
            break;
        }
        used += w;
        out.push(c);
    }
    out.push_str(ellipsis);
    out
}

fn block<'a>(theme: &Theme, title: Line<'a>, focused: bool) -> Block<'a> {
    Block::bordered()
        .border_set(theme.sym.border)
        .border_style(theme.border(focused))
        .title(title)
        .style(theme.base())
}

/// A pane title: the name, and a count after it.
fn title<'a>(theme: &Theme, name: &str, count: Option<String>, focused: bool) -> Line<'a> {
    let mut spans =
        vec![Span::styled(format!(" {name} "), if focused { theme.strong() } else { theme.text() })];
    if let Some(count) = count {
        spans.push(Span::styled(format!("{count} "), theme.muted()));
    }
    Line::from(spans)
}

fn bar(theme: &Theme, value: usize, max: usize, width: usize) -> String {
    if max == 0 || width == 0 {
        return String::new();
    }
    let filled = (value * width).div_ceil(max).min(width);
    let mut out = theme.sym.bar.repeat(filled);
    out.push_str(&theme.sym.bar_empty.repeat(width - filled));
    out
}

/// The signs and counts of findings by level: `● 2 ▲ 9 ◆ 1`, leaving out zeros.
fn counts_spans(theme: &Theme, counts: Counts, all: bool) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    for (i, severity) in [Severity::Error, Severity::Warning, Severity::Note].into_iter().enumerate() {
        if counts[i] == 0 && !all {
            continue;
        }
        if !spans.is_empty() {
            spans.push(Span::raw(" "));
        }
        let style = if counts[i] == 0 { theme.faint() } else { theme.severity(severity) };
        spans.push(Span::styled(format!("{} {}", theme.sign(severity), num(counts[i])), style));
    }
    spans
}

fn worst(counts: Counts) -> Severity {
    if counts[0] > 0 {
        Severity::Error
    } else if counts[1] > 0 {
        Severity::Warning
    } else {
        Severity::Note
    }
}

/// Fills a row of the buffer with a style, for the selected row.
fn paint_row(buf: &mut Buffer, rect: Rect, y: u16, style: Style) {
    buf.set_style(Rect { x: rect.x, y, width: rect.width, height: 1 }, style);
}

fn spinner(app: &App) -> &'static str {
    let frames = app.theme.sym.spinner;
    // By frame rather than by time, so that a frame depends only on the state.
    frames[(app.status.frames as usize) % frames.len()]
}

// The title line, the hints and the footer.

fn title_line(app: &App, buf: &mut Buffer, rect: Rect) {
    let theme = &app.theme;
    buf.set_style(rect, theme.surface());
    let project = app.root.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
    let stats = &app.model.stats;
    let mut left = vec![
        Span::styled(" tx0 ", theme.badge()),
        Span::styled(format!(" {project} "), theme.strong()),
        Span::styled(format!("tier {}", app.tier.as_str()), theme.muted()),
    ];
    if app.status.timing.is_some() || stats.unfiltered > 0 {
        left.push(Span::styled(format!("  {} ", theme.sym.dot), theme.faint()));
        left.extend(counts_spans(theme, stats.counts, false));
        let files = if stats.files == 1 { "file" } else { "files" };
        let found = if stats.total == 1 { "finding" } else { "findings" };
        left.push(Span::styled(
            format!("  {} {found} in {} {files}", num(stats.total), num(stats.files)),
            theme.text(),
        ));
        if stats.fresh > 0 {
            left.push(Span::styled(format!(" {} ", theme.sym.dot), theme.faint()));
            left.push(Span::styled(format!("{} new", num(stats.fresh)), theme.new_mark()));
        }
        if let Some(first) = app.status.first_total {
            let removed = (first + stats.appeared).saturating_sub(stats.unfiltered);
            if stats.appeared > 0 || removed > 0 {
                left.push(Span::styled(format!(" {} ", theme.sym.dot), theme.faint()));
                left.push(Span::styled(format!("+{}", stats.appeared), theme.new_mark()));
                left.push(Span::styled(
                    format!(" {}{}", if theme.sym.unicode { "−" } else { "-" }, removed),
                    theme.good(),
                ));
                left.push(Span::styled(" this session", theme.muted()));
            }
        }
    }
    let line = Line::from(left);
    let mut right = status_spans(app, false);
    let mut right_width: usize = right.iter().map(Span::width).sum();
    // Where both do not fit, the status says only what it must.
    if line.width() + right_width + 3 > usize::from(rect.width) {
        right = status_spans(app, true);
        right_width = right.iter().map(Span::width).sum();
    }
    let room = usize::from(rect.width).saturating_sub(right_width + 3);
    buf.set_line(rect.x, rect.y, &line, room as u16);
    let x = rect.x + rect.width.saturating_sub(right_width as u16 + 1);
    buf.set_line(x, rect.y, &Line::from(right), right_width as u16);
}

/// What the engine is doing, at the right of the title line; `short` where room is scarce.
fn status_spans(app: &App, short: bool) -> Vec<Span<'static>> {
    let theme = &app.theme;
    if let Some(error) = &app.status.failed {
        return vec![Span::styled(format!("stopped: {error}"), theme.severity(Severity::Error))];
    }
    if app.status.config.is_some() {
        let text = if short {
            "tx0.toml has an error"
        } else {
            "tx0.toml has an error; the last good settings stay"
        };
        return vec![Span::styled(text, theme.severity(Severity::Warning))];
    }
    if let Some((what, _)) = app.status.busy {
        let text = format!("{} {}", spinner(app), busy_text(app, what));
        return vec![Span::styled(text, theme.accent())];
    }
    let mut spans = Vec::new();
    if short {
        return match &app.status.watch {
            Watch::Watching => {
                vec![Span::styled(theme.sym.error, theme.good()), Span::styled(" watching", theme.muted())]
            }
            Watch::Polling(_) => vec![Span::styled("polling", theme.muted())],
            Watch::Starting => Vec::new(),
        };
    }
    if let Some(timing) = app.status.timing {
        let checked = if timing.files == 1 { "file" } else { "files" };
        let cached = if timing.cached > 0 && timing.cached < timing.files {
            format!(", {} from the cache", num(timing.cached))
        } else {
            String::new()
        };
        spans.push(Span::styled(
            format!("Checked {} {checked} in {}{cached}  ", num(timing.files), millis(timing.millis)),
            theme.muted(),
        ));
    }
    match &app.status.watch {
        Watch::Starting => {}
        Watch::Watching => {
            spans.push(Span::styled(theme.sym.error, theme.good()));
            spans.push(Span::styled(" watching for changes", theme.muted()));
        }
        Watch::Polling(_) => spans.push(Span::styled("looking for changes every 2 s", theme.muted())),
    }
    spans
}

/// Notes the work done for the rate of the analysis, which starts anew with every check.
fn note_rate(app: &mut App) {
    match app.status.counts.as_deref() {
        Some(counts) if app.status.busy.is_some() && counts.phase() == tx0_check::Phase::Analysing => {
            app.status.clock.note(counts, std::time::Instant::now());
        }
        _ => app.status.clock = crate::progress::Clock::default(),
    }
}

/// What the engine does while it is busy, from what it counts: the tree being scanned or
/// read, the files being analysed with the one that takes long, the pass across files.
fn busy_text(app: &App, what: &str) -> String {
    use tx0_check::Phase;
    let counted = app.status.counts.as_deref().and_then(|counts| match counts.phase() {
        Phase::Scanning => Some(match counts.scan().reading() {
            None => {
                format!("waiting for the index: scanning the tree, {} files", num(counts.scan().listed()))
            }
            Some((done, total)) => {
                format!("waiting for the index: reading {}/{} changed files", num(done), num(total))
            }
        }),
        Phase::Analysing if counts.total() > 0 => {
            let total = counts.total();
            let mut text = format!("{what} {}/{} files", num(counts.done().min(total)), num(total));
            if let Some(slow) = counts.slow_file() {
                let _ = write!(text, " · at {slow}");
            }
            if let Some(left) = app.status.clock.time_left(counts, std::time::Instant::now()) {
                let _ = write!(text, " · about {} left", crate::console::duration(left));
            }
            Some(text)
        }
        Phase::Summaries => {
            let (done, total) = counts.step();
            Some(format!("cross-file pass: reading summaries {}/{}", num(done), num(total)))
        }
        Phase::Linking => Some("cross-file pass: linking types".to_owned()),
        Phase::CrossFile => Some(match counts.step() {
            (done, total) if total > 0 => format!("cross-file pass {}/{} files", num(done), num(total)),
            _ => "cross-file pass".to_owned(),
        }),
        _ => None,
    });
    counted.unwrap_or_else(|| match app.status.progress {
        Some((done, of)) => format!("{what} {}/{} files", num(done), num(of)),
        None => what.to_owned(),
    })
}

pub(crate) fn millis(ms: f64) -> String {
    if ms >= 10_000.0 {
        format!("{:.0} s", ms / 1000.0)
    } else if ms >= 1000.0 {
        format!("{:.1} s", ms / 1000.0)
    } else if ms >= 10.0 {
        format!("{ms:.0} ms")
    } else {
        format!("{ms:.1} ms")
    }
}

/// The keys of the hint bar for the current view and mode: key, label.
#[allow(clippy::too_many_lines)]
pub(crate) fn hints(app: &App) -> Vec<(&'static str, &'static str, KeyEvent)> {
    let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let code = |c: KeyCode| KeyEvent::new(c, KeyModifiers::NONE);
    let enter = code(KeyCode::Enter);
    let esc = code(KeyCode::Esc);
    let tab = code(KeyCode::Tab);
    match &app.mode {
        Mode::Filter(_) => {
            return vec![
                ("enter", "keep the filter", enter),
                ("esc", "clear it", esc),
                ("↑↓", "move", code(KeyCode::Down)),
            ];
        }
        Mode::Command(_) => {
            return vec![
                ("tab", "complete", tab),
                ("↑↓", "pick", code(KeyCode::Down)),
                ("enter", "run", enter),
                ("esc", "cancel", esc),
            ];
        }
        Mode::Help(_) => return vec![("j k", "scroll", key('j')), ("esc", "close", esc)],
        Mode::Menu(_) => {
            return vec![("↑↓", "pick", code(KeyCode::Down)), ("enter", "run", enter), ("esc", "close", esc)];
        }
        Mode::Normal | Mode::Welcome | Mode::Prefix(_) => {}
        _ => return vec![("enter", "confirm", enter), ("esc", "cancel", esc)],
    }
    let view = app.view();
    let item = app.current_item().map(|i| &app.model.items[i]);
    let fix = item.and_then(super::model::Item::fix);
    let mut out: Vec<(&'static str, &'static str, KeyEvent)> = Vec::new();
    match view.kind {
        Kind::Overview => {
            out.push(("enter", "open", enter));
            out.push(("1-7", "theme", key('1')));
            out.push(("tab", "pane", tab));
            out.push(("d", if app.model.filters.only_new { "all findings" } else { "new only" }, key('d')));
            out.push(("F", "fixable", key('F')));
            out.push(("L", "level", key('L')));
            out.push(("t", "tier", key('t')));
        }
        Kind::Groups(_) => {
            out.push(("enter", "open", enter));
            out.push(("esc", "back", esc));
            out.push(("/", "filter", key('/')));
            out.push(("o", "group by", key('o')));
            out.push(("d", if app.model.filters.only_new { "all findings" } else { "new only" }, key('d')));
            out.push(("L", "level", key('L')));
        }
        Kind::Findings => {
            out.push(("enter", "open", enter));
            out.push(("esc", "back", esc));
            out.push(("/", "filter", key('/')));
            if matches!(fix, Some(Applicability::Safe | Applicability::Unsafe)) {
                out.push(("f", "fix", key('f')));
            }
            out.push(("s", "suppress", key('s')));
            out.push(("e", "editor", key('e')));
            out.push(("a", "actions", key('a')));
            out.push(("tab", "code", tab));
        }
        Kind::Detail => {
            out.push(("esc", "back", esc));
            out.push(("n N", "next, previous", key('n')));
            if matches!(fix, Some(Applicability::Safe | Applicability::Unsafe)) {
                out.push((
                    "f",
                    if fix == Some(Applicability::Safe) { "apply fix" } else { "fix (asks)" },
                    key('f'),
                ));
            }
            out.push(("s", "suppress", key('s')));
            out.push(("e", "editor", key('e')));
            out.push(("a", "actions", key('a')));
            out.push(("y", "copy id", key('y')));
        }
        Kind::Settings => {
            use super::settings::Edit;
            let settings = view.settings.as_ref();
            let row = settings.filter(|s| !s.in_sections).and_then(|s| s.rows.get(s.list.selected));
            match row.map(|r| &r.edit) {
                None if settings.is_some_and(|s| s.in_sections) => out.push(("enter", "open section", enter)),
                Some(Edit::Rule(_)) => {
                    out.push(("enter", "open the rule", enter));
                    out.push(("space", "on, off", key(' ')));
                    out.push(("← →", "level", code(KeyCode::Right)));
                }
                Some(Edit::Level { .. }) => {
                    out.push(("enter", "choose", enter));
                    out.push(("space", "on, off", key(' ')));
                    out.push(("← →", "level", code(KeyCode::Right)));
                    out.push(("del", "default", code(KeyCode::Delete)));
                }
                Some(Edit::Choice { .. }) => {
                    out.push(("enter", "choose", enter));
                    out.push(("← →", "step", code(KeyCode::Right)));
                    out.push(("del", "default", code(KeyCode::Delete)));
                }
                Some(Edit::None) | None => {}
                Some(_) => {
                    out.push(("enter", "change", enter));
                    out.push(("del", "default", code(KeyCode::Delete)));
                }
            }
            out.push(("/", "search rules", key('/')));
            out.push(("tab", "sections", tab));
            out.push(("esc", "back", esc));
        }
    }
    out.push((":", "command", key(':')));
    out.push(("g", "go to", key('g')));
    if view.kind != Kind::Settings {
        out.push((",", "settings", key(',')));
        out.push(("r", "recheck", key('r')));
    }
    out.push(("?", "help", key('?')));
    out.push(("q", "quit", key('q')));
    out
}

fn hint_bar(app: &mut App, buf: &mut Buffer, rect: Rect) {
    let theme = app.theme;
    buf.set_style(rect, theme.surface());
    let hints = hints(app);
    let cell = hints.iter().map(|(k, l, _)| width_of(k) + width_of(l) + 4).max().unwrap_or(10).max(12);
    let columns = (usize::from(rect.width.saturating_sub(1)) / cell).max(1);
    let rows = usize::from(rect.height);
    // Fill column by column, so related keys stay together; keep `?` and `q` when cut.
    let capacity = columns * rows;
    let mut shown: Vec<_> = hints.clone();
    if shown.len() > capacity {
        let tail: Vec<_> = shown.split_off(shown.len() - 2);
        shown.truncate(capacity.saturating_sub(2));
        shown.extend(tail);
    }
    for (i, (key, label, event)) in shown.iter().enumerate() {
        let (column, row) = (i / rows, i % rows);
        let x = rect.x + 1 + (column * cell) as u16;
        let y = rect.y + row as u16;
        if x >= rect.x + rect.width {
            break;
        }
        let line = Line::from(vec![
            Span::styled(format!("<{key}>"), theme.key()),
            Span::styled(format!(" {label}"), theme.muted()),
        ]);
        let width = (cell as u16).min(rect.x + rect.width - x);
        buf.set_line(x, y, &line, width);
        app.hits.hints.push((Rect { x, y, width: (line.width() as u16).min(width), height: 1 }, *event));
    }
}

fn footer_line(app: &mut App, frame: &mut Frame<'_>, rect: Rect) {
    let theme = app.theme;
    let buf = frame.buffer_mut();
    buf.set_style(rect, theme.surface());
    match &app.mode {
        Mode::Filter(line) => {
            let prompt = Line::from(vec![
                Span::styled(" / ", theme.badge()),
                Span::styled(format!(" {}", line.text), theme.text()),
            ]);
            buf.set_line(rect.x, rect.y, &prompt, rect.width);
            let searching =
                app.view().search.as_ref().filter(|s| !s.done()).map(super::model::Search::progress);
            let info = match searching {
                Some(p) => format!("searching {:.0}% ", p * 100.0),
                None => format!("{} rows ", num(app.view().len())),
            };
            let x = rect.x + rect.width.saturating_sub(width_of(&info) as u16);
            buf.set_stringn(x, rect.y, &info, info.len(), theme.muted());
            frame.set_cursor_position((rect.x + 4 + line.cursor_column(), rect.y));
            return;
        }
        Mode::Command(prompt) => {
            let text = Line::from(vec![
                Span::styled(" : ", theme.badge()),
                Span::styled(format!(" {}", prompt.line.text), theme.text()),
            ]);
            buf.set_line(rect.x, rect.y, &text, rect.width);
            frame.set_cursor_position((rect.x + 4 + prompt.line.cursor_column(), rect.y));
            return;
        }
        _ => {}
    }
    // The crumbs, each clickable.
    let mut x = rect.x + 1;
    let depth = app.stack.len();
    for i in 0..depth {
        let label = app.crumb(&app.stack[i]);
        let last = i + 1 == depth;
        let style = if last { theme.strong() } else { theme.muted() };
        let w = (width_of(&label) as u16).min((rect.x + rect.width).saturating_sub(x));
        frame.buffer_mut().set_stringn(x, rect.y, &label, usize::from(w), style);
        app.hits.crumbs.push((Rect { x, y: rect.y, width: w, height: 1 }, i));
        x += w;
        if !last {
            let sep = theme.sym.crumb;
            frame.buffer_mut().set_stringn(x, rect.y, sep, sep.len(), theme.faint());
            x += width_of(sep) as u16;
        }
    }
    // Then the message, or the filters in use.
    let mut right: Vec<Span<'static>> = Vec::new();
    if let Some(note) = app.current_note() {
        right.push(Span::styled(note.to_owned(), theme.text()));
    } else {
        let filters = &app.model.filters;
        let mut chips = Vec::new();
        if filters.only_new {
            chips.push("new only".to_owned());
        }
        if filters.only_fixable {
            chips.push("fixable only".to_owned());
        }
        match filters.level {
            Some(Severity::Error) => chips.push("errors only".to_owned()),
            Some(Severity::Warning) => chips.push("warnings and errors".to_owned()),
            _ => {}
        }
        if !chips.is_empty() {
            right.push(Span::styled(format!(" {} ", chips.join(" · ")), theme.badge()));
            right.push(Span::styled("  x clears", theme.muted()));
        }
    }
    let width: usize = right.iter().map(Span::width).sum();
    let room = usize::from((rect.x + rect.width).saturating_sub(x + 3));
    if width > 0 && room > 8 {
        let line = Line::from(right);
        let shown = width.min(room) as u16;
        let at = rect.x + rect.width - shown - 1;
        frame.buffer_mut().set_line(at, rect.y, &line, shown);
    }
}

// The overview.

#[allow(clippy::too_many_lines)]
fn overview(app: &mut App, frame: &mut Frame<'_>, body: Rect) {
    let theme = app.theme;
    let stats = app.model.stats.clone();
    let checking = app.status.timing.is_none();
    if !checking && app.status.files == 0 && stats.unfiltered == 0 {
        let languages = words::supported_languages(&app.checker);
        empty(
            frame,
            &theme,
            body,
            "No files tx0 can check here.",
            &[
                &format!("Supported languages: {languages}."),
                "tx0 is watching: files you add show up here as they are saved.",
                "Run tx0 ui in a project directory, or give it a path: tx0 ui src/.",
            ],
        );
        return;
    }
    if !checking && stats.total == 0 {
        if app.model.filters.active() {
            empty(
                frame,
                &theme,
                body,
                "No findings match the filters.",
                &[
                    &if stats.unfiltered == 1 {
                        "1 finding is hidden by them.".to_owned()
                    } else {
                        format!("{} findings are hidden by them.", num(stats.unfiltered))
                    },
                    "x clears the filters.",
                ],
            );
        } else {
            let tier = app.tier;
            let more = if tier == tx0_config::Tier::All {
                "Every rule ran.".to_owned()
            } else {
                format!(
                    "Tier {} ran; t tries a stricter one for this session, , opens the settings.",
                    tier.as_str()
                )
            };
            empty(
                frame,
                &theme,
                body,
                "No findings.",
                &[
                    "tx0 is watching your files; a finding shows up here as soon as a file with one is saved.",
                    &more,
                ],
            );
        }
        return;
    }
    // The tiles of the themes fit in one row on a wide screen only.
    let two_rows = body.width < 160;
    // Short screens get smaller tiles, and no summary below them.
    let short = body.height < if two_rows { 26 } else { 20 };
    let tile_height = if short { 4 } else { 6 };
    let [tiles_area, summary_area, lists_area] = Layout::vertical([
        Constraint::Length(if two_rows { tile_height * 2 } else { tile_height }),
        Constraint::Length(if short { 0 } else { 4 }),
        Constraint::Min(4),
    ])
    .areas(body);
    let view = app.view().overview.clone();
    // One tile for each theme: in one row, or in two on a narrow screen.
    let themes = tx0_config::packs::THEMES.len();
    let tile_rects: Vec<Rect> = if two_rows {
        let first = themes.div_ceil(2);
        let [top, bottom] = Layout::vertical([Constraint::Length(tile_height); 2]).areas(tiles_area);
        let row = |rect: Rect, n: usize| {
            Layout::horizontal(vec![Constraint::Ratio(1, first as u32); n]).split(rect).to_vec()
        };
        let mut rects = row(top, first);
        rects.extend(row(bottom, themes - first));
        rects
    } else {
        Layout::horizontal(vec![Constraint::Ratio(1, themes as u32); themes]).split(tiles_area).to_vec()
    };
    let total = stats.total.max(1);
    for (i, rect) in tile_rects.iter().copied().enumerate().take(themes) {
        let area = super::model::theme_area(i as u8);
        let counts = stats.by_theme.get(i).copied().unwrap_or_default();
        let n: usize = counts.iter().sum();
        let selected = view.pane == OverviewPane::Areas && view.area == i;
        let name = Line::from(vec![
            Span::styled(" ", theme.text()),
            Span::styled(theme.sym.error, theme.area(area)),
            Span::styled(
                format!(" {} ", super::model::theme_title(i as u8)),
                if selected { theme.strong() } else { theme.text() },
            ),
        ]);
        let mut tile = block(&theme, name, selected)
            .title_bottom(Line::from(Span::styled(format!(" {} ", i + 1), theme.faint())).right_aligned());
        if selected {
            tile =
                tile.title_bottom(Line::from(Span::styled(" enter opens ", theme.accent())).left_aligned());
        }
        let frame_block = tile;
        let inner = frame_block.inner(rect);
        frame.render_widget(frame_block, rect);
        if selected && theme.rich() {
            frame.buffer_mut().set_style(inner, theme.selected(false));
        }
        let fresh = stats.fresh_by_theme.get(i).copied().unwrap_or(0);
        let fixable = stats.fixable_by_theme.get(i).copied().unwrap_or(0);
        let mut first = vec![Span::styled(
            num(n),
            if n == 0 { theme.faint() } else { theme.strong().add_modifier(Modifier::BOLD) },
        )];
        if fresh > 0 {
            first.push(Span::styled(format!("  +{} new", num(fresh)), theme.new_mark()));
        }
        if n == 0 && !checking {
            first.push(Span::styled("  nothing found", theme.good()));
        }
        let share = n * 100 / total;
        let bar_width = usize::from(inner.width).saturating_sub(7).min(24);
        let lines = vec![
            Line::from(first),
            Line::from(counts_spans(&theme, counts, false)),
            Line::from(vec![
                Span::styled(bar(&theme, n, total, bar_width), theme.area(area)),
                Span::styled(format!(" {share:>2}%"), theme.muted()),
            ]),
            Line::from(Span::styled(
                if fixable > 0 { format!("{} with a fix", num(fixable)) } else { String::new() },
                theme.muted(),
            )),
        ];
        let inner = Rect { x: inner.x + 1, width: inner.width.saturating_sub(1), ..inner };
        frame.render_widget(Paragraph::new(lines), inner);
        app.hits.tiles.push(rect);
    }
    // Top rules and top files.
    let [rules_rect, files_rect] = if lists_area.width >= 90 {
        Layout::horizontal([Constraint::Ratio(1, 2); 2]).areas(lists_area)
    } else {
        Layout::vertical([Constraint::Ratio(1, 2); 2]).areas(lists_area)
    };
    for (rect, pane) in [(rules_rect, OverviewPane::Rules), (files_rect, OverviewPane::Files)] {
        let focused = view.pane == pane;
        let (groups, count, name) = match pane {
            OverviewPane::Rules => (&stats.top_rules, stats.rules, "Top rules"),
            _ => (&stats.top_files, stats.files, "Top files"),
        };
        let frame_block =
            block(&theme, title(&theme, name, Some(format!("of {}", num(count))), focused), focused);
        let inner = frame_block.inner(rect);
        frame.render_widget(frame_block, rect);
        let mut list = if pane == OverviewPane::Rules { view.rules } else { view.files };
        list.scroll(usize::from(inner.height), groups.len());
        let max = groups.first().map_or(1, super::model::Group::total);
        let label_key = if pane == OverviewPane::Rules { Key::Rule } else { Key::File };
        for (row, group) in groups.iter().enumerate().skip(list.offset).take(usize::from(inner.height)) {
            let y = inner.y + (row - list.offset) as u16;
            let selected = focused && row == list.selected;
            if selected {
                paint_row(frame.buffer_mut(), inner, y, theme.selected(true));
            }
            let bar_width = 10usize.min(usize::from(inner.width) / 5);
            let label_width = usize::from(inner.width).saturating_sub(bar_width + 12);
            let label = app.model.label(label_key, group.value);
            let label = if pane == OverviewPane::Files {
                keep_end(&label, label_width, theme.sym.ellipsis)
            } else {
                cut(&label, label_width, theme.sym.ellipsis)
            };
            let severity = worst(group.counts);
            let line = Line::from(vec![
                Span::styled(format!(" {} ", theme.sign(severity)), theme.severity(severity)),
                Span::styled(format!("{:>6} ", num(group.total())), theme.text()),
                Span::styled(
                    format!("{label:<label_width$} "),
                    if selected { theme.strong() } else { theme.text() },
                ),
                Span::styled(bar(&theme, group.total(), max, bar_width), theme.area(group.area)),
            ]);
            frame.buffer_mut().set_line(inner.x, y, &line, inner.width);
        }
        if pane == OverviewPane::Rules {
            app.hits.top_rules = inner;
        } else {
            app.hits.top_files = inner;
        }
        let overview = &mut app.view_mut().overview;
        if pane == OverviewPane::Rules {
            overview.rules.offset = list.offset;
        } else {
            overview.files.offset = list.offset;
        }
    }
    if summary_area.height > 0 {
        summary(app, frame, summary_area, &stats);
    }
}

/// The bottom of the overview: new against known, fixes, the level split and the trend.
fn summary(app: &App, frame: &mut Frame<'_>, rect: Rect, stats: &super::model::Stats) {
    let theme = &app.theme;
    let frame_block = block(theme, title(theme, "Since the baseline", None, false), false);
    let inner = frame_block.inner(rect);
    frame.render_widget(frame_block, rect);
    let known = stats.total - stats.fresh;
    let width = usize::from(inner.width);
    let bar_width = (width / 4).clamp(8, 30);
    let mut first = vec![
        Span::styled(format!(" {} new", num(stats.fresh)), theme.new_mark()),
        Span::styled(format!(" {} ", theme.sym.dot), theme.faint()),
        Span::styled(format!("{} known  ", num(known)), theme.muted()),
        Span::styled(bar(theme, stats.fresh, stats.total.max(1), bar_width), theme.new_mark()),
    ];
    let fixes = format!(
        "   {} {} safe {}, {} that {} a look",
        theme.sym.fixable,
        num(stats.safe_fixes),
        if stats.safe_fixes == 1 { "fix" } else { "fixes" },
        num(stats.unsafe_fixes),
        if stats.unsafe_fixes == 1 { "needs" } else { "need" }
    );
    first.push(Span::styled(fixes, theme.muted()));
    let history: Vec<usize> = app.status.history.iter().copied().collect();
    let mut second = vec![Span::styled(" Total over the checks of this session ", theme.muted())];
    second.push(Span::styled(sparkline(theme, &history, (width / 3).max(8)), theme.accent()));
    if let (Some(first_total), Some(last)) = (history.first(), history.last()) {
        let (text, style) = match last.cmp(first_total) {
            std::cmp::Ordering::Greater => {
                (format!("  +{}", last - first_total), theme.severity(Severity::Warning))
            }
            std::cmp::Ordering::Less => (format!("  -{}", first_total - last), theme.good()),
            std::cmp::Ordering::Equal => ("  steady".to_owned(), theme.muted()),
        };
        second.push(Span::styled(text, style));
    }
    frame.render_widget(Paragraph::new(vec![Line::from(first), Line::from(second)]), inner);
}

fn sparkline(theme: &Theme, values: &[usize], width: usize) -> String {
    let values = &values[values.len().saturating_sub(width)..];
    let (Some(&min), Some(&max)) = (values.iter().min(), values.iter().max()) else { return String::new() };
    let sparks = theme.sym.sparks;
    values
        .iter()
        .map(|&v| {
            let level =
                if max == min { sparks.len() / 2 } else { (v - min) * (sparks.len() - 1) / (max - min) };
            sparks[level]
        })
        .collect()
}

fn empty(frame: &mut Frame<'_>, theme: &Theme, body: Rect, heading: &str, lines: &[&str]) {
    let frame_block = block(theme, Line::default(), false);
    let inner = frame_block.inner(body);
    frame.render_widget(frame_block, body);
    let mut text = vec![Line::default(), Line::from(Span::styled(format!("  {heading}"), theme.strong()))];
    text.push(Line::default());
    for line in lines {
        text.push(Line::from(Span::styled(format!("  {line}"), theme.muted())));
    }
    let top = inner.height.saturating_sub(text.len() as u16) / 3;
    let rect = Rect { y: inner.y + top, height: inner.height - top, ..inner };
    frame.render_widget(Paragraph::new(text).wrap(ratatui::widgets::Wrap { trim: false }), rect);
}

// Lists.

/// Splits the body into the list and the pane beside it, at the divider the mouse can drag.
fn split(app: &mut App, body: Rect) -> (Rect, Rect) {
    if body.width < 90 {
        let [list, side] =
            Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(body);
        return (list, side);
    }
    let left = (u32::from(body.width) * u32::from(app.split) / 100) as u16;
    let [list, side] = Layout::horizontal([Constraint::Length(left), Constraint::Min(20)]).areas(body);
    app.hits.divider = Some(side.x);
    (list, side)
}

#[allow(clippy::too_many_lines)]
fn groups(app: &mut App, frame: &mut Frame<'_>, body: Rect, key: Key) {
    let theme = app.theme;
    let (list_rect, side_rect) = split(app, body);
    let view = app.view();
    let len = view.len();
    let total = view.groups.len();
    let name = match (key, view.scope.area) {
        (Key::Rule, Some(area)) => format!("{} rules", area.title()),
        (Key::Rule, None) if view.scope.pack.is_some() => {
            format!("{} rules", app.model.label(Key::Pack, u32::from(view.scope.pack.unwrap_or_default())))
        }
        (Key::Pack, None) if view.scope.theme.is_some() => {
            format!("{} packs", super::model::theme_title(view.scope.theme.unwrap_or_default()))
        }
        _ => key.plural().to_owned(),
    };
    let count = if len == total { num(total) } else { format!("{} of {}", num(len), num(total)) };
    let frame_block =
        block(&theme, title(&theme, &name, Some(count), !view.preview_focus), !view.preview_focus);
    let inner = frame_block.inner(list_rect);
    frame.render_widget(frame_block, list_rect);
    app.hits.list = inner;
    let height = usize::from(inner.height);
    {
        let view = app.view_mut();
        view.list.scroll(height, len);
    }
    let view = app.view();
    if len == 0 {
        let text = if !view.query.is_empty() {
            "Nothing matches the filter; esc clears it."
        } else if app.model.filters.active() {
            "Nothing here with the filters in use; x clears them."
        } else {
            "Nothing found here."
        };
        frame.buffer_mut().set_stringn(
            inner.x + 1,
            inner.y,
            text,
            usize::from(inner.width - 1),
            theme.muted(),
        );
    }
    let max = view.groups.iter().map(super::model::Group::total).max().unwrap_or(1);
    let now = Instant::now();
    let flash = app.flash_until.is_some_and(|t| now < t);
    for row in view.list.offset..(view.list.offset + height).min(len) {
        let (index, matched) = &view.shown[row];
        let group = &view.groups[*index];
        let y = inner.y + (row - view.list.offset) as u16;
        let selected = row == view.list.selected;
        if selected {
            paint_row(frame.buffer_mut(), inner, y, theme.selected(!view.preview_focus));
        } else if flash && group.appeared.is_some_and(|at| now.duration_since(at) < super::app::FLASH) {
            paint_row(frame.buffer_mut(), inner, y, theme.flash());
        }
        let label = app.model.label(key, group.value);
        let bar_width = if inner.width > 50 { 8 } else { 0 };
        let new_text = if group.fresh > 0 { format!(" +{}", num(group.fresh)) } else { String::new() };
        let label_width = usize::from(inner.width).saturating_sub(10 + bar_width + width_of(&new_text) + 1);
        let shown_label = if key == Key::File {
            keep_end(&label, label_width, theme.sym.ellipsis)
        } else {
            cut(&label, label_width, theme.sym.ellipsis)
        };
        let severity = worst(group.counts);
        let mut spans = vec![
            Span::styled(format!(" {} ", theme.sign(severity)), theme.severity(severity)),
            Span::styled(format!("{:>6} ", num(group.total())), theme.text()),
        ];
        spans.extend(highlighted(
            &theme,
            &shown_label,
            if shown_label == label { matched } else { &[] },
            selected,
        ));
        spans.push(Span::styled(new_text, theme.new_mark()));
        let used: usize = spans.iter().map(Span::width).sum();
        let pad = usize::from(inner.width).saturating_sub(used + bar_width + 1);
        spans.push(Span::raw(" ".repeat(pad)));
        let color = match key {
            Key::Area => theme.area(Area::ALL[group.value as usize % 4]),
            Key::Theme => theme.area(super::model::theme_area(group.value as u8)),
            Key::Pack => theme.area(super::model::theme_area(super::model::theme_of(group.value as u8))),
            _ => theme.area(group.area),
        };
        spans.push(Span::styled(bar(&theme, group.total(), max, bar_width), color));
        frame.buffer_mut().set_line(inner.x, y, &Line::from(spans), inner.width);
    }
    scrollbar(frame.buffer_mut(), &theme, list_rect, view.list.offset, height, len);
    // Beside the list: what the selected row is.
    let side = block(&theme, title(&theme, "About", None, false), false);
    let side_inner = side.inner(side_rect);
    frame.render_widget(side, side_rect);
    app.hits.preview = side_inner;
    let Some(group) = app.view().selected_group().cloned() else { return };
    let mut lines = Vec::new();
    if key == Key::Rule {
        let id = app.model.rules.name(group.value).to_owned();
        lines.extend(rule_card(app, &id, group.counts[0..3].iter().sum(), usize::from(side_inner.width)));
    } else {
        lines.push(Line::from(Span::styled(app.model.label(key, group.value), theme.strong())));
        if let Some(about) = super::model::Model::about(key, group.value) {
            lines.push(Line::from(Span::styled(about, theme.muted())));
        }
        lines.push(Line::default());
    }
    lines.push(Line::from(counts_spans(&theme, group.counts, true)));
    if group.fresh > 0 {
        lines.push(Line::from(Span::styled(
            format!("{} new since the baseline", num(group.fresh)),
            theme.new_mark(),
        )));
    }
    if group.fixable > 0 {
        lines.push(Line::from(Span::styled(
            format!("{} {} with an automatic fix", theme.sym.fixable, num(group.fixable)),
            theme.muted(),
        )));
    }
    lines.push(Line::default());
    let next = if key == Key::File {
        "Enter shows its findings.".to_owned()
    } else {
        let scope = app.view().scope.with(key, group.value);
        match scope.next_key() {
            Some(k) => format!("Enter shows them by {}.", k.noun()),
            None => "Enter shows the findings.".into(),
        }
    };
    lines.push(Line::from(Span::styled(next, theme.muted())));
    let inner = Rect { x: side_inner.x + 1, width: side_inner.width.saturating_sub(2), ..side_inner };
    frame.render_widget(Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }), inner);
}

/// A label with the characters the filter matched in the accent color.
fn highlighted(theme: &Theme, label: &str, matched: &[usize], selected: bool) -> Vec<Span<'static>> {
    let base = if selected { theme.strong() } else { theme.text() };
    if matched.is_empty() {
        return vec![Span::styled(label.to_owned(), base)];
    }
    let mut spans = Vec::new();
    let mut run = String::new();
    let mut run_matched = false;
    for (i, c) in label.char_indices() {
        let m = matched.contains(&i);
        if m != run_matched && !run.is_empty() {
            spans.push(Span::styled(std::mem::take(&mut run), if run_matched { theme.key() } else { base }));
        }
        run_matched = m;
        run.push(c);
    }
    spans.push(Span::styled(run, if run_matched { theme.key() } else { base }));
    spans
}

fn scrollbar(buf: &mut Buffer, theme: &Theme, rect: Rect, offset: usize, height: usize, len: usize) {
    if len <= height || height == 0 || rect.height < 3 {
        return;
    }
    let track = usize::from(rect.height - 2);
    let thumb = (track * height / len).max(1);
    let start = (track - thumb) * offset / (len - height).max(1);
    let x = rect.x + rect.width - 1;
    for i in 0..thumb {
        let y = rect.y + 1 + (start + i) as u16;
        if let Some(cell) = buf.cell_mut((x, y)) {
            cell.set_symbol(if theme.sym.unicode { "┃" } else { "#" }).set_style(theme.accent());
        }
    }
}

/// What a rule is, for the pane beside a list and the side of the code view.
fn rule_card(app: &App, id: &str, count: usize, width: usize) -> Vec<Line<'static>> {
    let theme = &app.theme;
    let info = app.checker.catalog().rule(id);
    let mut lines = vec![Line::from(Span::styled(words::rule_title(id), theme.strong()))];
    let area = info.map_or(Area::Maintainability, tx0_config::RuleInfo::area);
    let mut meta = vec![
        Span::styled(short_rule(id).to_owned(), theme.accent()),
        Span::styled(format!(" {} ", theme.sym.dot), theme.faint()),
        Span::styled(area.title().to_owned(), theme.area(area)),
    ];
    if let Some(info) = info {
        meta.push(Span::styled(
            format!(
                " {} tier {} {} {}",
                theme.sym.dot,
                info.tier.as_str(),
                theme.sym.dot,
                info.level.as_str()
            ),
            theme.muted(),
        ));
    }
    lines.push(Line::from(meta));
    if count > 0 {
        let findings = if count == 1 { "finding" } else { "findings" };
        lines.push(Line::from(Span::styled(format!("{} {findings} here", num(count)), theme.muted())));
    }
    lines.push(Line::default());
    if let Some(info) = info {
        lines.push(Line::from(Span::styled("What it finds", theme.strong())));
        lines.push(Line::from(Span::styled(words::sentence(&info.summary), theme.text())));
        lines.push(Line::default());
        lines.push(Line::from(Span::styled("Why it matters", theme.strong())));
        let severity = match info.level {
            tx0_config::Level::Error => Severity::Error,
            tx0_config::Level::Warning => Severity::Warning,
            _ => Severity::Note,
        };
        lines.push(Line::from(Span::styled(words::why_it_matters(Some(info), severity), theme.text())));
        let tags: Vec<&str> = info.tags.iter().map(String::as_str).collect();
        if !tags.is_empty() {
            lines.push(Line::default());
            lines.push(Line::from(Span::styled(
                cut(&tags.join(" · "), width, theme.sym.ellipsis),
                theme.muted(),
            )));
        }
    } else {
        lines.push(Line::from(Span::styled(words::why_it_matters(None, Severity::Warning), theme.text())));
    }
    lines.push(Line::default());
    lines
}

#[allow(clippy::too_many_lines)]
fn findings(app: &mut App, frame: &mut Frame<'_>, body: Rect) {
    let theme = app.theme;
    let (list_rect, side_rect) = split(app, body);
    let view = app.view();
    let len = view.len();
    let total = view.findings.len();
    let searching = view.searching();
    let name = match view.scope.file {
        Some(file) => {
            keep_end(app.model.files.name(file), usize::from(list_rect.width) / 2, theme.sym.ellipsis)
        }
        None => "Findings".to_owned(),
    };
    let count = if searching {
        format!("{}+ of {}", num(len), num(total))
    } else if len == total {
        num(total)
    } else {
        format!("{} of {}", num(len), num(total))
    };
    let focused = !view.preview_focus;
    let frame_block = block(&theme, title(&theme, &name, Some(count), focused), focused);
    let inner = frame_block.inner(list_rect);
    frame.render_widget(frame_block, list_rect);
    app.hits.list = inner;
    let height = usize::from(inner.height);
    app.view_mut().list.scroll(height, len);
    let in_file = app.view().scope.file.is_some();
    // The lines of the shown findings need their files; only visible rows read them.
    let rows: Vec<usize> = {
        let view = app.view();
        view.rows().iter().skip(view.list.offset).take(height).map(|&i| i as usize).collect()
    };
    let mut lines_of = Vec::with_capacity(rows.len());
    for &i in &rows {
        let finding = app.model.items[i].finding.clone();
        let line = app
            .source(&finding.path, false)
            .map_or(0, |s| s.lines.position(&s.text, finding.span.start).line + 1);
        lines_of.push(line);
    }
    let view = app.view();
    if len == 0 && !searching {
        let text = if !view.query.is_empty() {
            "Nothing matches the filter; esc clears it."
        } else if app.model.filters.active() {
            "Nothing here with the filters in use; x clears them."
        } else {
            "Nothing found here."
        };
        frame.buffer_mut().set_stringn(
            inner.x + 1,
            inner.y,
            text,
            usize::from(inner.width - 1),
            theme.muted(),
        );
    }
    let now = Instant::now();
    for (n, &index) in rows.iter().enumerate() {
        let row = view.list.offset + n;
        let item = &app.model.items[index];
        let y = inner.y + n as u16;
        let selected = row == view.list.selected;
        if selected {
            paint_row(frame.buffer_mut(), inner, y, theme.selected(focused));
        } else if item.appeared.is_some_and(|at| now.duration_since(at) < super::app::FLASH) {
            paint_row(frame.buffer_mut(), inner, y, theme.flash());
        }
        let severity = item.finding.severity;
        let location = if in_file {
            format!("{:>5}", lines_of[n])
        } else {
            let place = format!("{}:{}", item.finding.path, lines_of[n]);
            keep_end(&place, (usize::from(inner.width) / 3).max(12), theme.sym.ellipsis)
        };
        let mut spans = vec![
            Span::styled(format!(" {} ", theme.sign(severity)), theme.severity(severity)),
            Span::styled(if item.fresh { theme.sym.new } else { " " }, theme.new_mark()),
            Span::styled(format!("{location} "), theme.muted()),
            Span::styled(format!("{} ", short_rule(&item.finding.rule)), theme.area(item.area)),
        ];
        if item.fixable() {
            spans.push(Span::styled(format!("{} ", theme.sym.fixable), theme.good()));
        }
        spans.push(Span::styled(
            item.finding.message.clone(),
            if selected { theme.strong() } else { theme.text() },
        ));
        frame.buffer_mut().set_line(inner.x, y, &Line::from(spans), inner.width);
    }
    scrollbar(frame.buffer_mut(), &theme, list_rect, view.list.offset, height, len);
    let preview_focus = view.preview_focus;
    let scroll = view.preview_scroll;
    let side = block(&theme, title(&theme, "Code", None, preview_focus), preview_focus);
    let side_inner = side.inner(side_rect);
    app.hits.preview = side_inner;
    match app.view().selected_item() {
        Some(index) => {
            let item = &app.model.items[index];
            let name = format!("{}:{}", item.finding.path, app.line_of(&item.finding));
            let side = side.title(title(
                &theme,
                &keep_end(&name, usize::from(side_rect.width).saturating_sub(6), theme.sym.ellipsis),
                None,
                preview_focus,
            ));
            frame.render_widget(side, side_rect);
            code_view(
                app,
                frame.buffer_mut(),
                side_inner,
                index,
                Some(side_inner.height as usize / 3),
                scroll,
                true,
            );
        }
        None => frame.render_widget(side, side_rect),
    }
}

// The code.

/// One row of the code view: a line of the file, or a row below the finding.
enum Row {
    Code(u32),
    Underline,
    Message(String),
    Diff(char, String),
    Note(String),
}

/// The rows of the code view of a finding, around it: the lines, and below the finding's
/// last line its message, what it labels, and the fix as a diff.
fn finding_rows(item: &Finding, source: &Source, compact: bool) -> (Vec<(u32, Vec<Row>)>, u32) {
    let start = source.lines.position(&source.text, item.span.start);
    let end = source.lines.position(&source.text, item.span.end.max(item.span.start + 1) - 1);
    let mut below = Vec::new();
    if start.line == end.line {
        below.push(Row::Underline);
    } else {
        below.push(Row::Message(item.message.clone()));
    }
    if !compact {
        for label in &item.labels {
            let line = source.lines.position(&source.text, label.span.start).line + 1;
            below.push(Row::Note(format!("line {line}: {}", label.message)));
        }
        for note in &item.notes {
            below.push(Row::Note(note.clone()));
        }
    }
    if let Some(fix) = &item.fix {
        let kind = match fix.applicability {
            Applicability::Safe => "fix (safe)",
            Applicability::Unsafe => "fix (may change behaviour)",
            Applicability::Suggestion => "suggested change",
        };
        below.push(Row::Note(format!("{kind}: {}", fix.description)));
        for (c, line) in fix_diff(item, &source.text) {
            below.push(Row::Diff(c, line));
        }
    }
    (vec![(end.line, below)], start.line)
}

/// The fix of a finding as removed and added lines.
pub(crate) fn fix_diff(finding: &Finding, text: &str) -> Vec<(char, String)> {
    let Some(fix) = &finding.fix else { return Vec::new() };
    if fix.edits.is_empty() {
        return Vec::new();
    }
    let first = fix.edits.iter().map(|e| e.span.start).min().unwrap_or(0) as usize;
    let last = fix.edits.iter().map(|e| e.span.end).max().unwrap_or(0) as usize;
    let (first, last) = (first.min(text.len()), last.min(text.len()));
    let line_start = text[..first].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[last..].find('\n').map_or(text.len(), |i| last + i);
    let old = &text[line_start..line_end];
    let mut new = String::new();
    let mut at = line_start;
    let mut edits = fix.edits.clone();
    edits.sort_by_key(|e| e.span.start);
    for edit in &edits {
        let s = (edit.span.start as usize).clamp(at, line_end);
        new.push_str(&text[at..s]);
        new.push_str(&edit.replacement);
        at = (edit.span.end as usize).clamp(s, line_end);
    }
    new.push_str(&text[at..line_end]);
    let mut old: Vec<&str> = old.lines().collect();
    let mut new: Vec<&str> = new.lines().collect();
    // Lines the fix leaves as they were are not part of the diff.
    while old.len() > 1 && new.len() > 1 && old.last() == new.last() {
        old.pop();
        new.pop();
    }
    if !new.is_empty() && old.last() == new.last() && old.len() > new.len() {
        new.pop();
        old.pop();
    }
    let mut out: Vec<(char, String)> = old.iter().map(|l| ('-', (*l).to_owned())).collect();
    out.extend(new.iter().map(|l| ('+', (*l).to_owned())));
    out
}

/// Draws the code around a finding: highlighted lines with numbers, signs in the gutter
/// for every finding in the file, the selected one underlined with its message and fix below
/// it. `anchor` places the finding that many rows down unless `scroll` says otherwise.
#[allow(clippy::too_many_lines)]
fn code_view(
    app: &mut App,
    buf: &mut Buffer,
    rect: Rect,
    index: usize,
    anchor: Option<usize>,
    scroll: usize,
    compact: bool,
) -> usize {
    let theme = app.theme;
    let item = app.model.items[index].clone();
    let others: Vec<(u32, Severity, String)> = {
        let path = item.finding.path.clone();
        let range = app.model.file_range(&path);
        let idx: Vec<(u32, Severity, String)> = range
            .map(|i| &app.model.items[i])
            .map(|i| (i.finding.span.start, i.finding.severity, i.finding.message.clone()))
            .collect();
        idx
    };
    let unreadable = app.unreadable(&item.finding.path);
    let Some(source) = app.source(&item.finding.path, true) else {
        let text = if unreadable { "The file cannot be read." } else { "Reading the file…" };
        buf.set_stringn(rect.x + 1, rect.y, text, usize::from(rect.width), theme.muted());
        return 0;
    };
    let (below, start_line) = finding_rows(&item.finding, source, compact);
    let (end_line, extra) = &below[0];
    let extra_len = extra.len();
    let line_count = source.lines.line_count() as usize;
    let total = line_count + extra_len;
    let height = usize::from(rect.height);
    let first = match anchor {
        Some(a) => (start_line as usize).saturating_sub(a) + scroll,
        None => scroll,
    }
    .min(total.saturating_sub(height.min(total)));
    // Lines with findings, for the gutter.
    let mut marks: std::collections::HashMap<u32, (Severity, String)> = std::collections::HashMap::new();
    for (start, severity, message) in &others {
        let line = source.lines.position(&source.text, *start).line;
        marks
            .entry(line)
            .and_modify(|m| {
                if *severity < m.0 {
                    *m = (*severity, message.clone());
                }
            })
            .or_insert((*severity, message.clone()));
    }
    let number_width = line_count.to_string().len().max(3);
    let gutter = number_width + 3;
    let text_width = usize::from(rect.width).saturating_sub(gutter);
    let span = item.finding.span;
    let sev = item.finding.severity;
    let start_col =
        display_column(&source.text, source.lines.line_range(start_line).map_or(0, |r| r.0), span.start);
    for row in first..(first + height).min(total) {
        let y = rect.y + (row - first) as u16;
        let kind = if row <= *end_line as usize {
            Row::Code(row as u32)
        } else if row <= *end_line as usize + extra_len {
            match &extra[row - *end_line as usize - 1] {
                Row::Underline => Row::Underline,
                Row::Message(m) => Row::Message(m.clone()),
                Row::Diff(c, l) => Row::Diff(*c, l.clone()),
                Row::Note(n) => Row::Note(n.clone()),
                Row::Code(c) => Row::Code(*c),
            }
        } else {
            Row::Code((row - extra_len) as u32)
        };
        match kind {
            Row::Code(line) => {
                let in_span = line >= start_line && line <= *end_line;
                let mark = marks.get(&line);
                let number_style = if in_span { theme.severity(sev) } else { theme.faint() };
                buf.set_stringn(
                    rect.x,
                    y,
                    format!("{:>number_width$} ", line + 1),
                    number_width + 1,
                    number_style,
                );
                let (gutter_sign, gutter_style) = match mark {
                    Some((s, _)) => (theme.sign(*s), theme.severity(*s)),
                    None if in_span => (theme.sym.gutter_mark, theme.severity(sev)),
                    None => (theme.sym.gutter, theme.faint()),
                };
                buf.set_stringn(rect.x + number_width as u16 + 1, y, gutter_sign, 1, gutter_style);
                let Some((ls, le)) = source.lines.line_range(line) else { continue };
                let spans = code_spans(
                    &theme,
                    source,
                    ls,
                    le,
                    if in_span { Some((span.start, span.end, sev)) } else { None },
                );
                let mut line_spans = spans;
                if let Some((s, message)) = mark
                    && !(in_span)
                {
                    let used: usize = line_spans.iter().map(Span::width).sum();
                    if used + 6 < text_width {
                        line_spans.push(Span::styled(
                            format!("   {} {message}", theme.sign(*s)),
                            theme.faint().add_modifier(Modifier::ITALIC),
                        ));
                    }
                }
                buf.set_line(rect.x + gutter as u16, y, &Line::from(line_spans), text_width as u16);
            }
            Row::Underline => {
                let len = display_column(
                    &source.text,
                    span.start,
                    span.end.min(source.lines.line_range(start_line).map_or(span.end, |r| r.1)),
                )
                .max(1);
                let line = Line::from(vec![
                    Span::raw(" ".repeat(start_col)),
                    Span::styled(theme.sym.underline.repeat(len), theme.severity(sev)),
                    Span::styled(format!(" {} ", theme.sign(sev)), theme.severity(sev)),
                    Span::styled(item.finding.message.clone(), theme.strong()),
                ]);
                buf.set_stringn(rect.x + number_width as u16 + 1, y, theme.sym.gutter, 1, theme.faint());
                buf.set_line(rect.x + gutter as u16, y, &line, text_width as u16);
            }
            Row::Message(message) => {
                let line = Line::from(vec![
                    Span::styled(
                        format!("{} {} ", theme.sym.virtual_text, theme.sign(sev)),
                        theme.severity(sev),
                    ),
                    Span::styled(message, theme.strong()),
                ]);
                buf.set_stringn(rect.x + number_width as u16 + 1, y, theme.sym.gutter, 1, theme.faint());
                buf.set_line(rect.x + gutter as u16, y, &line, text_width as u16);
            }
            Row::Note(note) => {
                buf.set_stringn(rect.x + number_width as u16 + 1, y, theme.sym.gutter, 1, theme.faint());
                buf.set_line(
                    rect.x + gutter as u16,
                    y,
                    &Line::from(Span::styled(note, theme.muted().add_modifier(Modifier::ITALIC))),
                    text_width as u16,
                );
            }
            Row::Diff(c, text) => {
                let style = if c == '-' { theme.removed() } else { theme.added() };
                let row_rect = Rect {
                    x: rect.x + gutter as u16 - 2,
                    y,
                    width: rect.width.saturating_sub(gutter as u16 - 2),
                    height: 1,
                };
                buf.set_style(row_rect, style);
                buf.set_stringn(
                    rect.x + gutter as u16 - 2,
                    y,
                    c.to_string(),
                    1,
                    style.add_modifier(Modifier::BOLD),
                );
                buf.set_stringn(rect.x + gutter as u16, y, expand_tabs(&text), text_width, style);
            }
        }
    }
    first
}

/// Columns from `start` to `end` on one line, with tabs as four columns.
fn display_column(text: &str, start: u32, end: u32) -> usize {
    let (s, e) = (start as usize, (end as usize).min(text.len()));
    text.get(s..e).map_or(0, |t| {
        t.chars().map(|c| if c == '\t' { 4 } else { width_of(c.encode_utf8(&mut [0; 4])) }).sum()
    })
}

fn expand_tabs(text: &str) -> String {
    text.replace('\t', "    ")
}

/// The spans of one line with colors from the parser's tokens and the finding's span.
fn code_spans(
    theme: &Theme,
    source: &Source,
    start: u32,
    end: u32,
    finding: Option<(u32, u32, Severity)>,
) -> Vec<Span<'static>> {
    let text = &source.text;
    let len = u32::try_from(text.len()).unwrap_or(u32::MAX);
    let pieces: Vec<(u32, u32, Class)> = match &source.highlight {
        Some(h) => h.within(start, end, len).collect(),
        None => vec![(start, end, Class::Plain)],
    };
    let mut spans = Vec::new();
    for (s, e, class) in pieces {
        // Split at the finding's span.
        let mut cuts = vec![s, e];
        if let Some((fs, fe, _)) = finding {
            for c in [fs, fe] {
                if c > s && c < e {
                    cuts.push(c);
                }
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let Some(piece) = text.get(a as usize..b as usize) else { continue };
            let mut style = theme.syntax(class);
            if let Some((fs, fe, sev)) = finding
                && a >= fs
                && b <= fe.max(fs + 1)
            {
                style = style.patch(theme.span(sev));
            }
            spans.push(Span::styled(expand_tabs(piece.trim_end_matches('\r')), style));
        }
    }
    spans
}

#[allow(clippy::too_many_lines)]
fn detail(app: &mut App, frame: &mut Frame<'_>, body: Rect) {
    let theme = app.theme;
    let Some(index) = app.detail_item() else {
        empty(frame, &theme, body, "No findings left in this file.", &["Esc goes back."]);
        return;
    };
    // Follow the finding when its id changed after an edit.
    let id = app.model.items[index].id.clone();
    if app.view().detail.id != id {
        app.view_mut().detail.id = id;
    }
    let wide = body.width >= 100;
    let (code_rect, side_rect) = if wide {
        let side = (body.width / 3).clamp(36, 56);
        let [code, side_rect] =
            Layout::horizontal([Constraint::Min(40), Constraint::Length(side)]).areas(body);
        (code, Some(side_rect))
    } else {
        (body, None)
    };
    let item = app.model.items[index].clone();
    let path = item.finding.path.clone();
    let items = app.file_items(&path);
    let position = items.iter().position(|&i| i == index).map_or(0, |p| p + 1);
    let name = format!("{path}  {} of {} in the file", position, items.len());
    let frame_block = block(
        &theme,
        title(
            &theme,
            &keep_end(&name, usize::from(code_rect.width).saturating_sub(6), theme.sym.ellipsis),
            None,
            true,
        ),
        true,
    );
    let inner = frame_block.inner(code_rect);
    frame.render_widget(frame_block, code_rect);
    app.hits.code = inner;
    let scroll = app.view().detail.scroll;
    let first = match scroll {
        Some(s) => code_view(app, frame.buffer_mut(), inner, index, None, s, false),
        None => {
            code_view(app, frame.buffer_mut(), inner, index, Some(usize::from(inner.height) / 3), 0, false)
        }
    };
    app.view_mut().detail.scroll = Some(first);
    if let Some(side_rect) = side_rect {
        let side = block_plain(&theme, "Rule");
        let side_inner = side.inner(side_rect);
        frame.render_widget(side, side_rect);
        let mut lines = rule_card(app, &item.finding.rule, 0, usize::from(side_inner.width));
        lines.push(Line::from(Span::styled("This finding", theme.strong())));
        let mut first = vec![
            Span::styled(
                format!("{} {}", theme.sign(item.finding.severity), words::level(item.finding.severity)),
                theme.severity(item.finding.severity),
            ),
            Span::styled(format!(" {} id {}", theme.sym.dot, item.id), theme.muted()),
        ];
        if item.fresh {
            first.push(Span::styled(format!(" {} new", theme.sym.dot), theme.new_mark()));
        }
        lines.push(Line::from(first));
        lines.push(Line::from(Span::styled(words::fix_kind(item.fix()).to_owned(), theme.text())));
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            "a for more: turn the rule off here, lower its level.",
            theme.muted(),
        )));
        let inner = Rect { x: side_inner.x + 1, width: side_inner.width.saturating_sub(2), ..side_inner };
        frame.render_widget(Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }), inner);
    }
}

fn block_plain<'a>(theme: &Theme, name: &str) -> Block<'a> {
    block(theme, title(theme, name, None, false), false)
}

// The settings.

#[allow(clippy::too_many_lines)]
fn settings(app: &mut App, frame: &mut Frame<'_>, body: Rect) {
    let theme = app.theme;
    let Some(settings) = app.view().settings.as_ref() else { return };
    let in_sections = settings.in_sections;
    let [left, right] = Layout::horizontal([Constraint::Length(20), Constraint::Min(30)]).areas(body);
    let block_left = block(&theme, title(&theme, "Settings", None, in_sections), in_sections);
    let left_inner = block_left.inner(left);
    frame.render_widget(block_left, left);
    for (i, section) in Section::ALL.iter().enumerate() {
        let y = left_inner.y + i as u16;
        if y >= left_inner.y + left_inner.height {
            break;
        }
        let selected = i == settings.section;
        if selected {
            paint_row(frame.buffer_mut(), left_inner, y, theme.selected(in_sections));
        }
        let style = if selected { theme.strong() } else { theme.text() };
        frame.buffer_mut().set_stringn(
            left_inner.x + 1,
            y,
            section.title(),
            usize::from(left_inner.width),
            style,
        );
    }
    let file_line = if settings.exists { "tx0.toml" } else { "no tx0.toml yet" };
    let y = left_inner.y + left_inner.height.saturating_sub(1);
    frame.buffer_mut().set_stringn(
        left_inner.x + 1,
        y,
        file_line,
        usize::from(left_inner.width),
        theme.faint(),
    );
    let section = settings.section();
    let heading = match (&settings.rule, section) {
        (Some(rule), _) => short_rule(rule).to_owned(),
        (None, Section::Rules) if !settings.query.is_empty() => format!("Rules /{}", settings.query),
        (None, s) => s.title().to_owned(),
    };
    let count = if section == Section::Rules && settings.rule.is_none() {
        Some(num(settings.rows.len()))
    } else {
        None
    };
    let block_right = block(&theme, title(&theme, &heading, count, !in_sections), !in_sections);
    let right_inner = block_right.inner(right);
    frame.render_widget(block_right, right);
    let help_height = 3u16;
    let mut about_lines = Vec::new();
    if let Some(error) = &settings.error {
        about_lines.push(Line::from(Span::styled(
            format!("tx0.toml has an error: {error}"),
            theme.severity(Severity::Error),
        )));
    }
    let intro = match &settings.rule {
        Some(rule) => app.checker.catalog().rule(rule).map_or(String::new(), |r| words::sentence(&r.summary)),
        None => section.about().to_owned(),
    };
    about_lines.push(Line::from(Span::styled(intro, theme.muted())));
    let about_height = about_lines.len() as u16 + 1;
    let rows_rect = Rect {
        x: right_inner.x,
        y: right_inner.y + about_height,
        width: right_inner.width,
        height: right_inner.height.saturating_sub(about_height + help_height),
    };
    frame.render_widget(
        Paragraph::new(about_lines),
        Rect {
            x: right_inner.x + 1,
            height: about_height,
            width: right_inner.width.saturating_sub(2),
            ..right_inner
        },
    );
    app.hits.rows = rows_rect;
    app.hits.sections = left_inner;
    let height = usize::from(rows_rect.height);
    let Some(settings) = app.view_mut().settings.as_mut() else { return };
    let len = settings.rows.len();
    settings.list.scroll(height, len);
    let label_width = settings
        .rows
        .iter()
        .filter(|r| !r.heading)
        .map(|r| width_of(&r.label))
        .max()
        .unwrap_or(8)
        .clamp(8, 34);
    let source_width = 15;
    let room = usize::from(rows_rect.width).saturating_sub(label_width + source_width + 6);
    let value_width =
        settings.rows.iter().map(|r| width_of(&r.value)).max().unwrap_or(8).clamp(8, 28).min(room);
    let help_width = room.saturating_sub(value_width + 2);
    for (n, row) in settings.rows.iter().enumerate().skip(settings.list.offset).take(height) {
        let y = rows_rect.y + (n - settings.list.offset) as u16;
        let selected = n == settings.list.selected && !in_sections;
        if selected {
            paint_row(frame.buffer_mut(), rows_rect, y, theme.selected(true));
        }
        if row.heading {
            let line = Line::from(Span::styled(format!(" {}", row.label), theme.strong()));
            frame.buffer_mut().set_line(rows_rect.x, y, &line, rows_rect.width);
            continue;
        }
        let mark = match row.on {
            Some(true) => Span::styled(format!("{} ", theme.sym.fixable), theme.good()),
            Some(false) => {
                Span::styled(format!("{} ", if theme.sym.unicode { "○" } else { "o" }), theme.faint())
            }
            None => Span::raw("  "),
        };
        let value_style = match row.value.as_str() {
            "error" => theme.severity(Severity::Error),
            "warning" => theme.severity(Severity::Warning),
            "note" => theme.severity(Severity::Note),
            "off" | "none" | "no limit" | "nothing" => theme.faint(),
            _ => theme.accent(),
        };
        let line = Line::from(vec![
            Span::raw(" "),
            mark,
            Span::styled(
                format!("{:<label_width$} ", cut(&row.label, label_width, theme.sym.ellipsis)),
                if selected { theme.strong() } else { theme.text() },
            ),
            Span::styled(
                format!("{:<value_width$} ", cut(&row.value, value_width, theme.sym.ellipsis)),
                value_style,
            ),
            Span::styled(
                format!("{:<source_width$} ", cut(&row.source, source_width, theme.sym.ellipsis)),
                theme.faint(),
            ),
            Span::styled(
                if help_width > 12 { cut(&row.help, help_width, theme.sym.ellipsis) } else { String::new() },
                theme.muted(),
            ),
        ]);
        frame.buffer_mut().set_line(rows_rect.x, y, &line, rows_rect.width);
    }
    scrollbar(frame.buffer_mut(), &theme, right, settings.list.offset, height, len);
    let help = settings.rows.get(settings.list.selected).map(|r| r.help.clone()).unwrap_or_default();
    let help_rect = Rect {
        x: right_inner.x + 1,
        y: rows_rect.y + rows_rect.height,
        width: right_inner.width.saturating_sub(2),
        height: help_height,
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(help, theme.muted())))
            .wrap(ratatui::widgets::Wrap { trim: true }),
        help_rect,
    );
}

// Popups.

fn popup_rect(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width.saturating_sub(2));
    let height = height.min(area.height.saturating_sub(1));
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 3,
        width,
        height,
    }
}

fn popup_block<'a>(theme: &Theme, name: &str) -> Block<'a> {
    Block::bordered()
        .border_set(theme.sym.border)
        .border_style(theme.border(true))
        .title(Line::from(Span::styled(format!(" {name} "), theme.strong())))
        .style(theme.raised())
}

#[allow(clippy::too_many_lines)]
fn popups(app: &mut App, frame: &mut Frame<'_>, body: Rect) {
    let theme = app.theme;
    let full = frame.area();
    match app.mode.clone() {
        Mode::Normal | Mode::Filter(_) => {}
        Mode::Welcome => {
            let rect = popup_rect(body, 66, 15);
            frame.render_widget(Clear, rect);
            let frame_block = popup_block(&theme, "Welcome to tx0 ui");
            let inner = frame_block.inner(rect);
            frame.render_widget(frame_block, rect);
            let key = |k: &str, text: &str| {
                Line::from(vec![
                    Span::styled(format!("  {k:<9}"), theme.key()),
                    Span::styled(text.to_owned(), theme.text()),
                ])
            };
            let lines = vec![
                Line::from(Span::styled(
                    " The overview counts what tx0 found by area. Open one and go",
                    theme.text(),
                )),
                Line::from(Span::styled(
                    " down to a rule, a file and a finding; Esc goes back.",
                    theme.text(),
                )),
                Line::default(),
                key("↑↓ enter", "move and open"),
                key("esc", "back one level"),
                key(":", "commands, such as :security or :file"),
                key("/", "filter the list as you type"),
                key("g", "go to: the areas, all files, all findings"),
                key("?", "every key; the bar at the top shows the ones that apply"),
                Line::default(),
                Line::from(Span::styled(" Press enter to start. This shows only once.", theme.muted())),
            ];
            frame.render_widget(Paragraph::new(lines), inner);
            app.hits.popup = rect;
        }
        Mode::Prefix(prefix) => {
            let entries = App::prefix_entries();
            let width = 30;
            let height = entries.len() as u16 + 2;
            let rect = Rect {
                x: full.width.saturating_sub(width + 1),
                y: full.height.saturating_sub(height + 1),
                width,
                height,
            };
            frame.render_widget(Clear, rect);
            let frame_block = popup_block(&theme, &format!("{prefix} go to"));
            let inner = frame_block.inner(rect);
            frame.render_widget(frame_block, rect);
            let lines: Vec<Line> = entries
                .iter()
                .map(|(k, text)| {
                    Line::from(vec![
                        Span::styled(format!(" {k}  "), theme.key()),
                        Span::styled(*text, theme.text()),
                    ])
                })
                .collect();
            frame.render_widget(Paragraph::new(lines), inner);
        }
        Mode::Command(prompt) => {
            let shown: Vec<&(String, String)> = prompt.candidates.iter().take(SHOWN).collect();
            if shown.is_empty() {
                return;
            }
            let width =
                shown.iter().map(|(a, b)| width_of(a) + width_of(b) + 6).max().unwrap_or(20).clamp(30, 90)
                    as u16;
            let height = shown.len() as u16 + 2;
            let rect = Rect {
                x: full.x + 1,
                y: full.height.saturating_sub(height + 1),
                width: width.min(full.width - 2),
                height,
            };
            frame.render_widget(Clear, rect);
            let frame_block = popup_block(&theme, "Commands");
            let inner = frame_block.inner(rect);
            frame.render_widget(frame_block, rect);
            for (i, (text, about)) in shown.iter().enumerate() {
                let y = inner.y + i as u16;
                let selected = prompt.selected == Some(i);
                if selected {
                    paint_row(frame.buffer_mut(), inner, y, theme.selected(true));
                }
                let line = Line::from(vec![
                    Span::styled(format!(" {text}"), if selected { theme.strong() } else { theme.accent() }),
                    Span::styled(format!("  {about}"), theme.muted()),
                ]);
                frame.buffer_mut().set_line(inner.x, y, &line, inner.width);
                app.hits.candidates.push((Rect { x: inner.x, y, width: inner.width, height: 1 }, i));
            }
        }
        Mode::Help(scroll) => help(app, frame, body, scroll),
        Mode::Reason(line) => input_popup(
            app,
            frame,
            body,
            "Suppress this finding",
            "Why is this finding fine here? The reason goes into the comment.",
            &line,
        ),
        Mode::Edit { line, label, edit } => {
            let hint = match edit {
                super::settings::Edit::List { .. } => {
                    "Separate the items with commas. Empty removes the setting."
                }
                super::settings::Edit::Percent { .. } => "A percentage from 0 to 100. Empty removes it.",
                super::settings::Edit::Integer { .. } => "A whole number. Empty removes it.",
                super::settings::Edit::Param { .. } => {
                    "The parameter's value; lists are separated by commas. Empty gives the default."
                }
                _ => "Empty removes the setting.",
            };
            input_popup(app, frame, body, &format!("Change {label}"), hint, &line);
        }
        Mode::Menu(menu) => {
            let width = menu
                .entries
                .iter()
                .map(|e| width_of(&e.label) + 8)
                .max()
                .unwrap_or(20)
                .max(width_of(&menu.title) + 6) as u16;
            let rect = popup_rect(body, width, menu.entries.len() as u16 + 2);
            frame.render_widget(Clear, rect);
            let frame_block = popup_block(&theme, &menu.title);
            let inner = frame_block.inner(rect);
            frame.render_widget(frame_block, rect);
            for (i, entry) in menu.entries.iter().enumerate() {
                let y = inner.y + i as u16;
                if y >= inner.y + inner.height {
                    break;
                }
                let selected = i == menu.selected;
                if selected {
                    paint_row(frame.buffer_mut(), inner, y, theme.selected(true));
                }
                let line = Line::from(vec![
                    Span::styled(format!(" {} ", entry.key), theme.key()),
                    Span::styled(
                        format!(" {}", entry.label),
                        if selected { theme.strong() } else { theme.text() },
                    ),
                ]);
                frame.buffer_mut().set_line(inner.x, y, &line, inner.width);
                app.hits.menu.push((Rect { x: inner.x, y, width: inner.width, height: 1 }, i));
            }
            app.hits.popup = rect;
        }
        Mode::Confirm(confirm) => {
            let (heading, question, diff) = match &confirm {
                Confirm::Fix { path, diff, .. } => (
                    "Apply the fix?".to_owned(),
                    format!("Apply the fix to {path}? It may change what the code does."),
                    diff.clone(),
                ),
                Confirm::Config { diff, what, .. } => {
                    ("Change tx0.toml?".to_owned(), format!("Write tx0.toml to {what}?"), diff.clone())
                }
            };
            let width = diff
                .iter()
                .map(|(_, l)| width_of(l) + 6)
                .max()
                .unwrap_or(0)
                .max(width_of(&question) + 4)
                .clamp(50, 100) as u16;
            let height = (diff.len() as u16 + 6).min(body.height);
            let rect = popup_rect(body, width, height);
            frame.render_widget(Clear, rect);
            let frame_block = popup_block(&theme, &heading);
            let inner = frame_block.inner(rect);
            frame.render_widget(frame_block, rect);
            frame.buffer_mut().set_stringn(
                inner.x + 1,
                inner.y,
                &question,
                usize::from(inner.width.saturating_sub(2)),
                theme.text(),
            );
            for (i, (c, line)) in diff.iter().enumerate() {
                let y = inner.y + 2 + i as u16;
                if y + 2 > inner.y + inner.height {
                    break;
                }
                let style = match c {
                    '-' => theme.removed(),
                    '+' => theme.added(),
                    _ => theme.muted(),
                };
                let text =
                    if *c == '~' { "   …".to_owned() } else { format!(" {c} {}", expand_tabs(line)) };
                if matches!(c, '-' | '+') {
                    paint_row(
                        frame.buffer_mut(),
                        Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner },
                        y,
                        style,
                    );
                }
                frame.buffer_mut().set_stringn(
                    inner.x + 1,
                    y,
                    text,
                    usize::from(inner.width.saturating_sub(2)),
                    style,
                );
            }
            let keys = Line::from(vec![
                Span::styled(" enter ", theme.key()),
                Span::styled("yes, write it   ", theme.text()),
                Span::styled("esc ", theme.key()),
                Span::styled("no", theme.text()),
            ]);
            frame.buffer_mut().set_line(inner.x, inner.y + inner.height - 1, &keys, inner.width);
            app.hits.popup = rect;
        }
    }
}

fn input_popup(
    app: &mut App,
    frame: &mut Frame<'_>,
    body: Rect,
    heading: &str,
    hint: &str,
    line: &super::input::Line,
) {
    let theme = app.theme;
    let rect = popup_rect(body, 72, 6);
    frame.render_widget(Clear, rect);
    let frame_block = popup_block(&theme, heading);
    let inner = frame_block.inner(rect);
    frame.render_widget(frame_block, rect);
    frame.buffer_mut().set_stringn(
        inner.x + 1,
        inner.y,
        hint,
        usize::from(inner.width.saturating_sub(2)),
        theme.muted(),
    );
    let field = Rect { x: inner.x + 1, y: inner.y + 2, width: inner.width.saturating_sub(2), height: 1 };
    frame.buffer_mut().set_style(field, theme.surface().add_modifier(Modifier::UNDERLINED));
    frame.buffer_mut().set_stringn(
        field.x,
        field.y,
        &line.text,
        usize::from(field.width),
        theme.text().add_modifier(Modifier::UNDERLINED),
    );
    frame.set_cursor_position((field.x + line.cursor_column().min(field.width.saturating_sub(1)), field.y));
    app.hits.popup = rect;
}

/// The keys of every view, the current one first.
pub(crate) fn help_sections(kind: Kind) -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    let overview = (
        "Overview",
        vec![
            ("enter", "open the area, rule or file"),
            ("1 2 3 4", "open an area by its number"),
            ("tab", "next pane: areas, top rules, top files"),
            ("← →", "next and previous area"),
        ],
    );
    let lists = (
        "Lists",
        vec![
            ("enter l", "open the row"),
            ("esc h", "back one level"),
            ("/", "filter as you type; enter keeps it, esc clears it"),
            ("o", "group by rule, file, area, level, tier, ..."),
            ("n N", "next and previous row"),
            ("tab", "the code beside the list, and back"),
            ("< >", "narrower or wider list; or drag the divider"),
        ],
    );
    let finding = (
        "A finding",
        vec![
            ("f", "apply the fix; one that may change behaviour asks"),
            ("s", "suppress it with a comment and a reason"),
            ("e", "open the file in $EDITOR at the line"),
            ("y", "copy the finding's id"),
            ("a", "more: turn the rule off here, lower its level"),
            ("n N ] [", "next and previous finding in the file"),
        ],
    );
    let settings = (
        "Settings",
        vec![
            ("enter", "change the setting, open the rule"),
            ("space", "turn a rule on or off"),
            ("← → - +", "lower or raise a level, step a choice"),
            ("del", "back to the default: remove it from tx0.toml"),
            ("/", "search the rules"),
            ("tab", "between the sections and the settings"),
        ],
    );
    let everywhere = (
        "Everywhere",
        vec![
            (":", "a command: :security :rule :file :new ..."),
            ("g", "go to: an area, all rules, files, findings"),
            (",", "the settings"),
            ("d", "new findings only, or all"),
            ("F", "findings with a fix only, or all"),
            ("L", "lowest level shown: all, warnings, errors"),
            ("x", "clear the filters"),
            ("t", "check with the next tier, for this session"),
            ("r", "check again, and read tx0.toml again"),
            ("j k ↓ ↑", "move; ctrl-d ctrl-u pages, g g and G the ends"),
            ("mouse", "click selects, again opens; the wheel scrolls"),
            ("? q", "this help; quit (ctrl-c too)"),
        ],
    );
    let mut out = match kind {
        Kind::Overview => vec![overview, lists, finding, settings],
        Kind::Groups(_) | Kind::Findings => vec![lists, finding, overview, settings],
        Kind::Detail => vec![finding, lists, overview, settings],
        Kind::Settings => vec![settings, overview, lists, finding],
    };
    out.insert(1, everywhere);
    out
}

fn help(app: &mut App, frame: &mut Frame<'_>, body: Rect, scroll: usize) {
    let theme = app.theme;
    // Two columns where they fit, so that every key shows without scrolling.
    let two = body.width >= 124;
    let rect = popup_rect(body, if two { 160 } else { 84 }, body.height);
    frame.render_widget(Clear, rect);
    let frame_block = popup_block(&theme, "All keys").title_bottom(
        Line::from(Span::styled(" j k scroll · any other key closes ", theme.muted())).right_aligned(),
    );
    let inner = frame_block.inner(rect);
    frame.render_widget(frame_block, rect);
    let sections: Vec<Vec<Line>> = help_sections(app.view().kind)
        .into_iter()
        .map(|(name, keys)| {
            let mut lines = vec![Line::from(Span::styled(format!(" {name}"), theme.strong()))];
            for (key, text) in keys {
                lines.push(Line::from(vec![
                    Span::styled(format!("   {key:<10}"), theme.key()),
                    Span::styled(text, theme.text()),
                ]));
            }
            lines.push(Line::default());
            lines
        })
        .collect();
    let columns: Vec<Vec<Line>> = if two {
        let total: usize = sections.iter().map(Vec::len).sum();
        let mut left = Vec::new();
        let mut right = Vec::new();
        for section in sections {
            if left.len() + section.len() / 2 <= total / 2 && right.is_empty() {
                left.extend(section);
            } else {
                right.extend(section);
            }
        }
        vec![left, right]
    } else {
        vec![sections.into_iter().flatten().collect()]
    };
    let longest = columns.iter().map(Vec::len).max().unwrap_or(0);
    let max = longest.saturating_sub(usize::from(inner.height));
    let scroll = scroll.min(max);
    if let Mode::Help(s) = &mut app.mode {
        *s = scroll;
    }
    let width = inner.width / columns.len() as u16;
    for (i, lines) in columns.into_iter().enumerate() {
        let area = Rect { x: inner.x + width * i as u16, width, ..inner };
        frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), area);
    }
    app.hits.popup = rect;
}

#[cfg(test)]
mod tests {
    use super::{cut, keep_end, num};

    #[test]
    fn numbers_and_cuts() {
        assert_eq!(num(0), "0");
        assert_eq!(num(1234), "1,234");
        assert_eq!(num(1_234_567), "1,234,567");
        assert_eq!(keep_end("drivers/net/foo.c", 10, "…"), "…net/foo.c");
        assert_eq!(cut("go:self-assignment", 8, "…"), "go:self…");
        assert_eq!(cut("short", 8, "…"), "short");
    }
}
