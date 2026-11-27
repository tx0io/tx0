//! Drawing a frame of `tx0 ui` from the state of the interface.
//!
//! The frame, from the top: a header with what was found and how checking goes, in words;
//! the filter chips; the three panes (rows, their findings, and the selected finding
//! explained); a prompt row while one is open; and the action bar with the buttons that
//! apply right now. Every button and chip is recorded in [`Hits`](super::Hits) for the
//! mouse.

use std::time::Instant;

use tx0_diagnostics::{Applicability, Severity, edit_hunks};
use tx0_tui::widgets::{
    Block, Borders, ButtonSpec, ButtonStyles, Help, Line, Span, buttons, list, status_bar, tabs,
};
use tx0_tui::width::{graphemes, str_width};
use tx0_tui::{Buffer, Color, Constraint, Direction, Rect, Style};

use super::action::{self, Action, Picker, key_of};
use super::engine::{POLL, Watch};
use super::highlight::Highlighted;
use super::model::{Group, Item};
use super::theme::Theme;
use super::{App, FLASH, Mode, Pane, Tab, words};

/// Columns a tab advances to the next multiple of.
const TAB_WIDTH: usize = 4;

/// The smallest window the interface draws in.
const MIN_WIDTH: u16 = 40;
const MIN_HEIGHT: u16 = 10;

/// A button to draw: its key, label, rank, emphasis and what it does.
struct Pressable {
    key: &'static str,
    label: String,
    rank: u8,
    emphasis: bool,
    action: Action,
}

fn pressable(action: Action, label: impl Into<String>, rank: u8) -> Pressable {
    Pressable { key: key_of(action), label: label.into(), rank, emphasis: false, action }
}

/// Draws `items` as buttons in the row `area` and records them for the mouse.
fn draw_buttons(app: &mut App, buffer: &mut Buffer, area: Rect, items: &[Pressable], styles: &ButtonStyles) {
    let specs: Vec<ButtonSpec<'_>> = items
        .iter()
        .map(|p| ButtonSpec { key: p.key, label: &p.label, rank: p.rank, emphasis: p.emphasis })
        .collect();
    let regions = buttons(buffer, area, &specs, styles);
    for (region, item) in regions.into_iter().zip(items) {
        if let Some(region) = region {
            app.hits.buttons.push((region, item.action));
        }
    }
}

fn button_styles(theme: &Theme, ground: Color) -> ButtonStyles {
    let emphasis = if theme.rich {
        Style::DEFAULT.fg(theme.on_accent).bg(theme.accent).bold()
    } else {
        Style::DEFAULT.reverse().bold()
    };
    ButtonStyles {
        bracket: Style::DEFAULT.fg(theme.muted).bg(ground),
        key: Style::DEFAULT.fg(theme.accent).bg(ground).bold(),
        label: Style::DEFAULT.fg(theme.ink).bg(ground),
        emphasis,
    }
}

/// Draws the whole frame and returns where the cursor goes, if anywhere.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer) -> Option<(u16, u16)> {
    let theme = app.theme;
    let area = buffer.area();
    buffer.fill(area, theme.base());
    app.hits.buttons.clear();
    app.hits.picker_rows.clear();
    app.hits.picker = Rect::default();
    app.hits.hint = Rect::default();
    app.hits.tabs.clear();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let text = format!(
            "tx0 ui needs a window of at least {MIN_WIDTH} by {MIN_HEIGHT}; make it larger, or press q to quit."
        );
        for (i, line) in wrap_words(&text, usize::from(area.width.max(1))).iter().enumerate() {
            buffer.set_str(0, i as u16, line, theme.base(), area.width);
        }
        return None;
    }
    let (header, rest) = area.take_top(1);
    let (chips, mut rest) = rest.take_top(1);
    if let Some(error) = &app.status.config {
        // A configuration with an error gets a row of its own until it reads again.
        let (banner, below) = rest.take_top(1);
        let style = Style::DEFAULT.fg(theme.error).bg(theme.bg).bold();
        let text = format!(" tx0.toml has an error, so its last good settings stay in use: {error}");
        buffer.set_str(banner.x, banner.y, &text, style, banner.width);
        rest = below;
    }
    let (body, footer) = rest.take_bottom(1);
    let (body, prompt) = match app.mode {
        Mode::Search(_) | Mode::Reason(_) | Mode::Confirm => {
            let (b, p) = body.take_bottom(1);
            (b, Some(p))
        }
        _ => (body, None),
    };
    draw_header(app, buffer, header);
    draw_chips(app, buffer, chips);
    draw_body(app, buffer, body);
    draw_actions(app, buffer, footer);
    let mut cursor = prompt.and_then(|p| draw_prompt(app, buffer, p));
    match &app.mode {
        Mode::Help => {
            Help {
                title: "All keys",
                sections: super::KEYS,
                style: Style::DEFAULT.fg(theme.ink).bg(theme.surface),
                border_style: Style::DEFAULT.fg(theme.accent),
                heading_style: Style::DEFAULT.fg(theme.accent).bold(),
                key_style: Style::DEFAULT.fg(theme.ink).bold(),
            }
            .render(buffer, body);
        }
        Mode::Picker(picker) => {
            let picker = picker.clone();
            cursor = draw_picker(app, buffer, body, &picker);
        }
        _ => {
            if app.hint {
                draw_hint(app, buffer, body);
            }
        }
    }
    cursor
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 { format!("1 {word}") } else { format!("{} {word}s", group_digits(n)) }
}

/// `12345` as `12 345`, with a narrow space as in the documentation.
pub(crate) fn group_digits(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202F}');
        }
        out.push(c);
    }
    out
}

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// The top row: the tree, what was found in it, and how checking goes, in words.
fn draw_header(app: &App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let bar = Style::DEFAULT.fg(theme.ink).bg(theme.surface);
    // The fullest text that fits: the counts by level and the status in full words first,
    // then shorter forms.
    let fits = |left: &Line<'_>, right: &Line<'_>| left.width() + right.width() < usize::from(area.width);
    let mut left = header_left(app, bar, true);
    let mut right = header_right(app, bar, 2);
    if !fits(&left, &right) {
        right = header_right(app, bar, 1);
    }
    if !fits(&left, &right) {
        left = header_left(app, bar, false);
    }
    if !fits(&left, &right) {
        right = header_right(app, bar, 0);
    }
    status_bar(buffer, area, &left, &right, bar);
}

/// The left of the header: the tree and what was found, with the counts by level when
/// `detailed`.
fn header_left(app: &App, bar: Style, detailed: bool) -> Line<'static> {
    let theme = app.theme;
    let mut left =
        Line::new(vec![Span::new(" tx0 ", Style::DEFAULT.fg(theme.on_accent).bg(theme.accent).bold())]);
    let root = app.root.file_name().and_then(|n| n.to_str()).unwrap_or("");
    left.push(format!(" {root}  "), bar.bold());
    // The counts are of the rows shown, after the filters and the search.
    let (counts, fresh) = app.model.totals();
    let shown: usize = counts.iter().sum();
    let total = app.model.items.len();
    if app.status.timing.is_none() {
        left.push("looking for findings", bar.fg(theme.muted));
        return left;
    }
    if total == 0 {
        left.push("no findings", bar.fg(theme.muted));
        return left;
    }
    let findings = if shown == total {
        plural(total, "finding")
    } else {
        format!("{} of {}", group_digits(shown), plural(total, "finding"))
    };
    let files = if app.model.group() == Group::File { app.model.rows.len() } else { app.model.shown_files };
    left.push(format!("{findings} in {}", plural(files, "file")), bar.bold());
    if detailed {
        let parts: Vec<String> = counts
            .iter()
            .zip(["error", "warning", "note"])
            .filter(|(n, _)| **n > 0)
            .map(|(n, word)| plural(*n, word))
            .collect();
        if !parts.is_empty() {
            left.push(format!(": {}", parts.join(", ")), bar.fg(theme.muted));
        }
    }
    if fresh > 0 {
        left.push(format!(" · {} new", group_digits(fresh)), bar.fg(theme.accent).bold());
    }
    left
}

/// The right of the header: how checking goes and how changes are noticed, at `length` 2
/// in full, 1 shorter, 0 shortest.
fn header_right(app: &App, bar: Style, length: u8) -> Line<'static> {
    let theme = app.theme;
    let mut right = Line::default();
    if let Some(error) = &app.status.failed {
        right.push(format!("{error} "), bar.fg(theme.error).bold());
        return right;
    }
    if let Some((_, since)) = app.status.busy {
        let frame = (since.elapsed().as_millis() / 80) as usize % SPINNER.len();
        let what = if app.status.timing.is_none() { "Checking the files…" } else { "Checking again…" };
        right.push(format!("{} {what}", SPINNER[frame]), bar.fg(theme.accent));
    } else if let Some(timing) = app.status.timing {
        let text = if length == 0 {
            millis(timing.millis)
        } else {
            format!("Checked {} in {}", plural(timing.files, "file"), millis(timing.millis))
        };
        right.push(text, bar.fg(theme.ink));
        if timing.cached > 0 && length == 2 {
            right.push(format!(", {} from the cache", group_digits(timing.cached)), bar.fg(theme.muted));
        }
    }
    let watching = match (&app.status.watch, length) {
        (Watch::Starting, _) => None,
        (Watch::Watching, 2) => Some("watching for changes".to_owned()),
        (Watch::Watching, _) => Some("watching".to_owned()),
        (Watch::Polling(_), 2) => Some(format!("looking for changes every {} s", POLL.as_secs())),
        (Watch::Polling(_), _) => Some(format!("polling every {} s", POLL.as_secs())),
    };
    if let Some(watching) = watching {
        if !right.spans.is_empty() {
            right.push(" · ", bar.fg(theme.muted));
        }
        right.push(watching, bar.fg(theme.muted));
    }
    right.push(" ", bar);
    right
}

/// The second row: the filters and the grouping as chips, which open a menu when clicked,
/// and on the right the last message or what is wrong with `tx0.toml`.
fn draw_chips(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let ground = theme.bg;
    buffer.fill(area, Style::DEFAULT.bg(ground));
    let mut right = Line::default();
    if let Some(note) = app.current_note() {
        right.push(format!("{note} "), Style::DEFAULT.fg(theme.ink).bg(ground));
    } else if let Watch::Polling(why) = &app.status.watch {
        right.push(
            format!("File watching is not available ({why}). "),
            Style::DEFAULT.fg(theme.muted).bg(ground),
        );
    }
    // A message leaves room for the first chips; those that do not fit wait.
    let right_width = (right.width() as u16).min(area.width.saturating_sub(30));
    // A gap keeps a message from reading as the value of the last chip.
    let chips_area = Rect { x: area.x + 1, width: area.width.saturating_sub(right_width + 5), ..area };
    if right_width > 0 {
        right.render(buffer, area.right() - right_width, area.y, right_width, 0);
    }
    let filters = &app.model.filters;
    let group = match app.model.group() {
        Group::File => "files",
        Group::Rule => "rules",
        Group::Language => "languages",
        Group::Level => "levels",
        Group::Tier => "tiers",
        Group::Delta => "new or known",
    };
    let mut items = vec![
        pressable(Action::GroupMenu, format!("Group: {group} ▾"), 0),
        Pressable {
            emphasis: filters.level.is_some(),
            ..pressable(Action::LevelMenu, format!("Level: {} ▾", action::level_words(filters.level)), 1)
        },
        Pressable {
            emphasis: filters.only_new,
            ..pressable(
                Action::NewMenu,
                if filters.only_new { "Show: only new ▾" } else { "Show: all findings ▾" },
                2,
            )
        },
        pressable(Action::TierMenu, format!("Tier: {} ▾", app.tier.as_str()), 3),
    ];
    let query = filters.query.trim();
    items.push(if query.is_empty() {
        pressable(Action::Search, "Search", 1)
    } else {
        Pressable { emphasis: true, ..pressable(Action::Search, format!("Search: {query}"), 1) }
    });
    if app.model.filters_active() {
        items.push(pressable(Action::ClearFilters, "Clear filters", 0));
    }
    let styles = button_styles(&theme, ground);
    draw_buttons(app, buffer, chips_area, &items, &styles);
}

/// The bottom row: what can be done now, as buttons with their keys.
fn draw_actions(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let ground = theme.surface;
    buffer.fill(area, Style::DEFAULT.bg(ground));
    let mut right = Line::default();
    if app.show_timings
        && let Some(frame) = app.status.frame
    {
        right.push(
            format!("frame {:.2} ms {} B ", frame.as_secs_f64() * 1000.0, app.status.bytes),
            Style::DEFAULT.fg(theme.muted).bg(ground),
        );
    }
    let right_width = right.width() as u16;
    if right_width > 0 && right_width + 20 < area.width {
        right.render(buffer, area.right() - right_width, area.y, right_width, 0);
    }
    let mut row = Rect { x: area.x + 1, width: area.width.saturating_sub(right_width + 2), ..area };
    let styles = button_styles(&theme, ground);
    if matches!(app.mode, Mode::Normal) {
        // What works everywhere sits apart on the right; the finding's actions lead.
        let global = [
            pressable(Action::Palette, "All actions", 0),
            pressable(Action::Help, "Keys", 4),
            pressable(Action::Quit, "Quit", 5),
        ];
        let specs: Vec<ButtonSpec<'_>> = global
            .iter()
            .map(|p| ButtonSpec { key: p.key, label: &p.label, rank: p.rank, emphasis: p.emphasis })
            .collect();
        let room = row.width / 2;
        let width = tx0_tui::widgets::buttons_width(&specs).min(room);
        let at = Rect { x: row.right().saturating_sub(width), width, ..row };
        draw_buttons(app, buffer, at, &global, &styles);
        row.width = row.width.saturating_sub(width + 3);
    }
    let emphasized =
        |action: Action, label: &str| Pressable { emphasis: true, ..pressable(action, label, 0) };
    let items: Vec<Pressable> = match &app.mode {
        Mode::Search(_) => vec![
            emphasized(Action::Submit, "Keep this search"),
            pressable(Action::Cancel, "Clear the search", 0),
        ],
        Mode::Reason(_) => vec![
            emphasized(Action::Submit, "Write the suppression comment"),
            pressable(Action::Cancel, "Cancel", 0),
        ],
        Mode::Confirm => {
            vec![emphasized(Action::Confirm, "Apply the fix"), pressable(Action::Cancel, "Cancel", 0)]
        }
        Mode::Help => {
            vec![pressable(Action::Cancel, "Close", 0), pressable(Action::Palette, "All actions", 1)]
        }
        Mode::Picker(picker) => {
            // A click on the first button runs what is selected in the picker.
            let run = if picker.query.is_some() { "Run" } else { "Choose" };
            let action = picker.selected().unwrap_or(Action::Cancel);
            vec![
                Pressable { key: "Enter", label: run.into(), rank: 0, emphasis: true, action },
                pressable(Action::Cancel, "Close", 0),
            ]
        }
        Mode::Normal => normal_actions(app),
    };
    draw_buttons(app, buffer, row, &items, &styles);
}

/// The buttons of the normal mode for the selected finding, or for what to do without one.
fn normal_actions(app: &App) -> Vec<Pressable> {
    let mut items = Vec::new();
    if let Some(item) = app.model.selected_item() {
        let fix = item.finding.fix.as_ref().map(|f| f.applicability);
        if let Some(label) = words::fix_button(fix) {
            let action =
                if fix == Some(Applicability::Suggestion) { Action::Tab(Tab::Fix) } else { Action::Fix };
            items.push(Pressable {
                emphasis: fix == Some(Applicability::Safe),
                ..pressable(action, label, 0)
            });
        }
        items.push(pressable(Action::Suppress, "Suppress…", 1));
        items.push(pressable(Action::Edit, "Open in editor", 2));
        if app.model.shown > 1 {
            items.push(pressable(Action::NextFinding, "Next finding", 3));
        }
    } else if app.model.filters_active() {
        items.push(pressable(Action::ClearFilters, "Clear filters", 0));
    } else if app.status.timing.is_some() {
        items.push(pressable(Action::Rerun, "Check again", 1));
    }
    items
}

fn draw_body(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let (rows_area, findings_area, detail_area) = match layout(area.width) {
        Layout::Wide => {
            let parts = area.split(
                Direction::Horizontal,
                &[Constraint::Percent(24), Constraint::Percent(30), Constraint::Fill(1)],
            );
            (parts[0], parts[1], parts[2])
        }
        Layout::Medium => {
            let columns = area.split(Direction::Horizontal, &[Constraint::Percent(45), Constraint::Fill(1)]);
            let left = columns[0].split(Direction::Vertical, &[Constraint::Percent(40), Constraint::Fill(1)]);
            (left[0], left[1], columns[1])
        }
        Layout::Narrow => {
            let parts = area.split(
                Direction::Vertical,
                &[Constraint::Percent(20), Constraint::Percent(22), Constraint::Fill(1)],
            );
            (parts[0], parts[1], parts[2])
        }
    };
    if app.model.rows.is_empty() {
        // Without rows there are no findings to list: the rows pane takes both places and
        // says why it is empty.
        let x = rows_area.x.min(findings_area.x);
        let y = rows_area.y.min(findings_area.y);
        let right = rows_area.right().max(findings_area.right());
        let bottom = rows_area.bottom().max(findings_area.bottom());
        draw_rows(app, buffer, Rect::new(x, y, right - x, bottom - y));
        app.hits.findings = Rect::default();
    } else {
        draw_rows(app, buffer, rows_area);
        draw_findings(app, buffer, findings_area);
    }
    draw_detail(app, buffer, detail_area);
}

/// How the three panes are arranged at a width.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// Side by side.
    Wide,
    /// Rows above findings on the left, the finding on the right.
    Medium,
    /// One below the other.
    Narrow,
}

fn layout(width: u16) -> Layout {
    if width >= 120 {
        Layout::Wide
    } else if width >= 72 {
        Layout::Medium
    } else {
        Layout::Narrow
    }
}

fn pane<'a>(app: &App, pane: Pane, title: Line<'a>, right: Line<'a>) -> Block<'a> {
    let theme = app.theme;
    let focused = app.focus == pane;
    let mut title = title;
    for span in &mut title.spans {
        span.style =
            if focused { span.style.fg(theme.accent).bold() } else { span.style.fg(theme.ink).bold() };
    }
    let block =
        Block::new(Borders::Rounded).title(title).border_style(theme.border(focused)).style(theme.panel());
    if right.spans.is_empty() { block } else { block.title_right(right) }
}

/// Draws `paragraphs` wrapped into `area` from its top, each in its style, and returns the
/// row after the last one drawn.
fn draw_paragraphs(buffer: &mut Buffer, area: Rect, paragraphs: &[(String, Style)]) -> u16 {
    let mut y = area.y;
    for (text, style) in paragraphs {
        for line in wrap_words(text, usize::from(area.width.max(8))) {
            if y >= area.bottom() {
                return y;
            }
            buffer.set_str(area.x, y, &line, *style, area.width);
            y += 1;
        }
    }
    y
}

/// What a pane of rows says before the rows: what they are.
fn rows_explanation(group: Group) -> &'static str {
    match group {
        Group::File => "Files with findings. Pick one to see them.",
        Group::Rule => "Rules that found something. Pick one.",
        Group::Language => "Languages with findings. Pick one.",
        Group::Level => "Findings by how serious they are.",
        Group::Tier => "Findings by the tier of their rule.",
        Group::Delta => "New findings, and those known before.",
    }
}

fn draw_rows(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let count = Line::styled(group_digits(app.model.rows.len()), theme.muted());
    let block = pane(app, Pane::Rows, Line::raw(app.model.group().title()), count);
    let inner = block.render(buffer, area);
    let focused = app.focus == Pane::Rows;
    if app.model.rows.is_empty() {
        app.hits.rows = inner;
        draw_empty(app, buffer, pad(inner, 1));
        return;
    }
    let mut list_area = inner;
    let explanation =
        wrap_words(rows_explanation(app.model.group()), usize::from(inner.width.saturating_sub(1)));
    if usize::from(inner.height) >= explanation.len() + 3 {
        for (i, line) in explanation.iter().enumerate() {
            buffer.set_str(
                inner.x + 1,
                inner.y + i as u16,
                line,
                theme.muted(),
                inner.width.saturating_sub(1),
            );
        }
        list_area = inner.take_top(explanation.len() as u16).1;
    }
    let model = &mut app.model;
    let rows = &model.rows;
    let track = Style::DEFAULT.fg(theme.line);
    let thumb = Style::DEFAULT.fg(theme.line_strong);
    let drawn =
        list(buffer, list_area, &mut model.rows_state, rows.len(), track, thumb, |b, r, i, selected| {
            let row = &rows[i];
            let base = if selected { theme.panel().patch(theme.selected(focused)) } else { theme.panel() };
            b.fill(r, base);
            // Counts on the right, each with the mark of its level, as in the legend.
            let mut counts = Line::default();
            for (n, severity) in row.counts.iter().zip([Severity::Error, Severity::Warning, Severity::Note]) {
                if *n > 0 {
                    counts.push(
                        format!(" {}{}", group_digits(*n), mark(severity)),
                        Style::DEFAULT.fg(theme.severity(severity)),
                    );
                }
            }
            if row.fresh > 0 {
                counts.push(" +", Style::DEFAULT.fg(theme.accent).bold());
            }
            let counts_width = counts.width() as u16;
            let label_width = r.width.saturating_sub(counts_width + 2);
            let label = shorten(&row.label, usize::from(label_width));
            let marker = if selected && focused { "▌" } else { " " };
            b.set_str(r.x, r.y, marker, base.fg(theme.accent), 1);
            let mut x = r.x + 1;
            if row.matched.is_empty() || label.len() != row.label.len() {
                b.set_str(x, r.y, &label, base, label_width);
            } else {
                // Search matches stand out.
                for (at, (cluster, _)) in grapheme_offsets(&label) {
                    let style = if row.matched.contains(&at) {
                        base.fg(theme.accent).bold().underline()
                    } else {
                        base
                    };
                    x = b.set_str(x, r.y, cluster, style, label_width.saturating_sub(x - r.x - 1));
                }
            }
            counts.style = base;
            counts.render(b, r.right().saturating_sub(counts_width + 1), r.y, counts_width + 1, 0);
        });
    app.hits.rows = drawn;
}

/// What the rows pane says when it has no rows: why, and what to do.
fn draw_empty(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let strong = Style::DEFAULT.fg(theme.ink).bold();
    let muted = theme.muted();
    let paragraphs: Vec<(String, Style)> = if app.status.timing.is_none() {
        vec![("Checking the files for the first time…".into(), muted)]
    } else if app.status.files == 0 {
        vec![
            ("No files tx0 can check here.".into(), strong),
            (format!("Supported languages: {}.", words::supported_languages(&app.checker)), muted),
            ("Start tx0 ui in a project, or name a directory: tx0 ui src".into(), muted),
        ]
    } else if !app.model.items.is_empty() {
        vec![
            ("No findings match the search and the filters.".into(), strong),
            ("Clear them to see all findings again.".into(), muted),
        ]
    } else {
        let follow = match &app.status.watch {
            Watch::Watching | Watch::Starting => {
                "tx0 is watching your files; save a change to check again.".to_owned()
            }
            Watch::Polling(_) => format!(
                "tx0 looks at your files every {} seconds; save a change to check again.",
                POLL.as_secs()
            ),
        };
        vec![("No findings.".into(), strong), (follow, muted)]
    };
    let y = draw_paragraphs(buffer, area, &paragraphs);
    if app.model.filters_active() && !app.model.items.is_empty() && y + 1 < area.bottom() {
        let styles = button_styles(&theme, theme.bg);
        let row = Rect { y: y + 1, height: 1, ..area };
        draw_buttons(app, buffer, row, &[pressable(Action::ClearFilters, "Clear filters", 0)], &styles);
    }
}

/// Each cluster with its byte offset.
fn grapheme_offsets(text: &str) -> impl Iterator<Item = (usize, (&str, u8))> {
    let mut at = 0;
    graphemes(text).map(move |(cluster, width)| {
        let start = at;
        at += cluster.len();
        (start, (cluster, width))
    })
}

/// `text` shortened to `max` columns by cutting out its middle, which keeps the file name
/// of a long path.
fn shorten(text: &str, max: usize) -> String {
    if str_width(text) <= max {
        return text.to_owned();
    }
    if max < 4 {
        return tx0_tui::width::truncate(text, max).0.to_owned();
    }
    let keep_end = (max - 1) * 2 / 3;
    let keep_start = max - 1 - keep_end;
    let (start, _) = tx0_tui::width::truncate(text, keep_start);
    let mut end_at = text.len();
    let mut used = 0;
    for (at, (_, width)) in grapheme_offsets(text).collect::<Vec<_>>().into_iter().rev() {
        if used + usize::from(width) > keep_end {
            break;
        }
        used += usize::from(width);
        end_at = at;
    }
    format!("{start}…{}", &text[end_at..])
}

/// Line and column of a finding, one-based, if its file can be read.
fn position(app: &mut App, path: &str, offset: u32) -> Option<(u32, u32)> {
    let source = app.source(path, false)?;
    let p = source.lines.position(&source.text, offset);
    Some((p.line + 1, p.column_utf8 + 1))
}

/// The mark of a level, as the findings and the legend show it.
fn mark(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "●",
        Severity::Warning => "▲",
        Severity::Note => "◆",
    }
}

fn draw_findings(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let len = app.model.selected_row().map_or(0, |r| r.items.len());
    let title = match (app.model.selected_row(), app.model.group()) {
        (None, _) => "Findings".to_owned(),
        (Some(row), Group::File) => {
            let name = row.label.rsplit('/').next().unwrap_or(&row.label);
            format!("Findings in {name}")
        }
        (Some(row), Group::Rule) => format!("Findings of {}", row.label),
        (Some(row), _) => format!("Findings: {}", row.label),
    };
    let block = pane(app, Pane::Findings, Line::raw(title), Line::styled(group_digits(len), theme.muted()));
    let inner = block.render(buffer, area);
    app.hits.findings = inner;
    if len == 0 {
        if !app.model.rows.is_empty() {
            buffer.set_str(
                inner.x + 1,
                inner.y,
                "Pick a row to see its findings.",
                theme.muted(),
                inner.width,
            );
        }
        return;
    }
    let mut inner = inner;
    if inner.height >= 4 {
        // A legend of the marks, so the symbols explain themselves.
        let (top, rest) = inner.take_top(1);
        let mut legend = Line::default();
        for severity in [Severity::Error, Severity::Warning, Severity::Note] {
            legend.push(format!(" {} ", mark(severity)), Style::DEFAULT.fg(theme.severity(severity)));
            legend.push(severity.as_str(), theme.muted());
        }
        legend.push(" + ", Style::DEFAULT.fg(theme.accent).bold());
        legend.push("new", theme.muted());
        legend.render(buffer, top.x, top.y, top.width, 0);
        inner = rest;
        app.hits.findings = inner;
    }
    let focused = app.focus == Pane::Findings;
    let by_file = app.model.group() == Group::File;
    // Positions of the visible findings, read before drawing borrows the model.
    let mut state = app.model.findings_state;
    state.scroll_into_view(usize::from(inner.height), len);
    let visible: Vec<usize> = app.model.selected_row().map_or_else(Vec::new, |row| {
        row.items.iter().skip(state.offset).take(usize::from(inner.height)).map(|&i| i as usize).collect()
    });
    let mut positions = Vec::with_capacity(visible.len());
    for &i in &visible {
        let (path, start) = (app.model.items[i].finding.path.clone(), app.model.items[i].finding.span.start);
        positions.push(position(app, &path, start));
    }
    let now = Instant::now();
    let model = &mut app.model;
    let row = &model.rows[model.rows_state.selected].items;
    let items = &model.items;
    let track = Style::DEFAULT.fg(theme.line);
    let thumb = Style::DEFAULT.fg(theme.line_strong);
    let offset = state.offset;
    model.findings_state = state;
    list(buffer, inner, &mut model.findings_state, len, track, thumb, |b, r, i, selected| {
        let item = &items[row[i] as usize];
        let mut base = theme.panel();
        if let Some(t) = item.appeared {
            let age = now.duration_since(t);
            if age < FLASH && theme.rich {
                // Fades from the highlight to the ground.
                let share = 255 - (age.as_millis() * 255 / FLASH.as_millis()) as u8;
                base = base.bg(theme.bg.blend(theme.flash, share));
            } else if age < FLASH {
                base = base.bold();
            }
        }
        if selected {
            base = base.patch(theme.selected(focused));
        }
        b.fill(r, base);
        let marker = if selected && focused { "▌" } else { " " };
        b.set_str(r.x, r.y, marker, base.fg(theme.accent), 1);
        let line = finding_line(item, positions.get(i - offset).copied().flatten(), by_file, &theme, base);
        line.render(b, r.x + 1, r.y, r.width.saturating_sub(1), 0);
    });
}

fn finding_line<'a>(
    item: &'a Item,
    position: Option<(u32, u32)>,
    by_file: bool,
    theme: &Theme,
    base: Style,
) -> Line<'a> {
    let f = &item.finding;
    let mut line = Line::default();
    let place = position.map_or_else(String::new, |(l, c)| format!("{l}:{c}"));
    if by_file {
        line.push(format!("{place:>8} "), base.fg(theme.muted));
    } else {
        let name = f.path.rsplit('/').next().unwrap_or(&f.path);
        line.push(format!("{name}:{place} "), base.fg(theme.muted));
    }
    line.push(mark(f.severity), base.fg(theme.severity(f.severity)));
    line.push(if item.fresh { "+" } else { " " }, base.fg(theme.accent).bold());
    let rule = f.rule.strip_prefix("tx0/").unwrap_or(&f.rule);
    let rule = rule.split_once(':').map_or(rule, |(_, name)| name);
    line.push(format!("{rule} "), base.fg(theme.ink).bold());
    line.push(f.message.as_str(), base.fg(theme.muted));
    line
}

/// The selected finding in plain words: what it is, why it matters and what the fix does.
fn summary_lines(app: &App, item: &Item, width: usize) -> Vec<Line<'static>> {
    let theme = app.theme;
    let f = &item.finding;
    let rule = app.checker.catalog().rule(&f.rule);
    let label = Style::DEFAULT.fg(theme.muted).bold();
    let ink = Style::DEFAULT.fg(theme.ink);
    let mut paragraphs: Vec<Line<'static>> = Vec::new();
    paragraphs.push(Line::styled(words::sentence(&f.message), Style::DEFAULT.fg(theme.ink).bold()));
    let mut why = Line::styled("Why it matters: ", label);
    why.push(words::why_it_matters(rule, f.severity), ink);
    paragraphs.push(why);
    let mut fix = Line::default();
    if let Some(found) = &f.fix {
        let (head, tail) = match found.applicability {
            Applicability::Safe => ("Fix: ", "Safe: it does not change what the code does."),
            Applicability::Unsafe => ("Fix: ", "It may change what the code does, so tx0 asks first."),
            Applicability::Suggestion => ("Suggested fix: ", "Finish it by hand."),
        };
        fix.push(head, label);
        fix.push(format!("{} ", words::sentence(&found.description)), ink);
        let tail_style = if found.applicability == Applicability::Unsafe {
            Style::DEFAULT.fg(theme.warning)
        } else {
            Style::DEFAULT.fg(theme.muted)
        };
        fix.push(tail, tail_style);
    } else {
        fix.push("Fix: ", label);
        fix.push(words::fix_kind(None), ink);
    }
    paragraphs.push(fix);
    paragraphs.iter().flat_map(|l| wrap_line(l, width)).collect()
}

fn draw_detail(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let Some(index) = app.model.selected_index() else {
        let block = pane(app, Pane::Detail, Line::raw("Selected finding"), Line::default());
        let inner = pad(block.render(buffer, area), 1);
        app.hits.detail = inner;
        let text = if app.model.items.is_empty() && app.status.timing.is_some() {
            "When tx0 finds something, it is explained here: where it is, why it matters and how to fix it."
        } else if app.status.timing.is_none() {
            "Checking the files…"
        } else {
            "Pick a finding to see where it is, why it matters and how to fix it."
        };
        draw_paragraphs(buffer, inner, &[(text.to_owned(), theme.muted())]);
        return;
    };
    let item = app.model.items[index].clone();
    // The plain explanation first, then the source, then the tabs below.
    let summary = summary_lines(app, &item, usize::from(area.width.saturating_sub(4)));
    // In a low pane the explanation and the source come first and the tabs are left out.
    let low = area.height < 16;
    let share = if low { area.height / 2 } else { area.height / 3 };
    let summary_height = (summary.len() as u16 + 2).min(share).max(3);
    let (summary_area, rest) = area.take_top(summary_height);
    let severity = item.finding.severity;
    let mut title = Line::default();
    title.push(format!("{} ", mark(severity)), Style::DEFAULT.fg(theme.severity(severity)));
    title.push(
        format!("{}: {}", words::level(severity), words::rule_title(&item.finding.rule)),
        Style::DEFAULT,
    );
    let right = if item.fresh {
        Line::styled("new", Style::DEFAULT.fg(theme.accent).bold())
    } else {
        Line::default()
    };
    let block = pane(app, Pane::Detail, title, right);
    let inner = block.render(buffer, summary_area);
    // The level's mark keeps its color in the title, which the pane draws in one color.
    if summary_area.width > 3 {
        let at = Rect::new(summary_area.x + 2, summary_area.y, 1, 1);
        buffer.patch_style(at, Style::DEFAULT.fg(theme.severity(severity)));
    }
    for (row, line) in summary.iter().take(usize::from(inner.height)).enumerate() {
        line.render(buffer, inner.x + 1, inner.y + row as u16, inner.width.saturating_sub(2), 0);
    }

    let (source_area, card_area) = if low {
        (rest, Rect::default())
    } else {
        let parts = rest.split(Direction::Vertical, &[Constraint::Percent(55), Constraint::Fill(1)]);
        (parts[0], parts[1])
    };
    let place = position(app, &item.finding.path, item.finding.span.start)
        .map_or_else(String::new, |(l, _)| format!(", line {l}"));
    let title = Line::raw(format!("{}{place}", item.finding.path));
    let id = Line::styled(format!("id {}", item.id), theme.muted());
    let block = pane(app, Pane::Detail, title, id);
    let inner = block.render(buffer, source_area);
    app.hits.detail = inner;
    draw_source(app, buffer, inner, &item);
    if card_area.is_empty() {
        return;
    }

    let border = theme.border(app.focus == Pane::Detail);
    let block = Block::new(Borders::Rounded).border_style(border).style(theme.panel());
    let inner = block.render(buffer, card_area);
    let (tab_row, body) = inner.take_top(1);
    let fix_title = match item.finding.fix.as_ref().map(|f| f.applicability) {
        Some(Applicability::Safe) => "[2] Fix: safe",
        Some(Applicability::Unsafe) => "[2] Fix: unsafe",
        Some(Applicability::Suggestion) => "[2] Fix: suggestion",
        None => "[2] Fix: none",
    };
    let selected = match app.tab {
        Tab::Rule => 0,
        Tab::Fix => 1,
        Tab::Details => 2,
    };
    let tab_style = Style::DEFAULT.fg(theme.muted).bg(theme.bg);
    let tab_selected = if theme.rich {
        Style::DEFAULT.fg(theme.on_accent).bg(theme.accent).bold()
    } else {
        Style::DEFAULT.reverse().bold()
    };
    let tab_area = Rect { x: tab_row.x + 1, width: tab_row.width.saturating_sub(1), ..tab_row };
    app.hits.tabs =
        tabs(buffer, tab_area, &["[1] Rule", fix_title, "[3] Details"], selected, tab_style, tab_selected);
    let body = Rect { x: body.x + 1, width: body.width.saturating_sub(2), ..body };
    let width = usize::from(body.width);
    let lines: Vec<Line<'static>> = match app.tab {
        Tab::Rule => rule_lines(app, &item).iter().flat_map(|l| wrap_line(l, width)).collect(),
        Tab::Fix => fix_lines(app, &item, width),
        Tab::Details => detail_lines(app, &item).iter().flat_map(|l| wrap_line(l, width)).collect(),
    };
    let max_scroll = lines.len().saturating_sub(usize::from(body.height.saturating_sub(1)));
    app.detail_scroll = app.detail_scroll.min(max_scroll);
    for (row, line) in
        lines.iter().skip(app.detail_scroll).take(usize::from(body.height.saturating_sub(1))).enumerate()
    {
        line.render(buffer, body.x, body.y + 1 + row as u16, body.width, 0);
    }
}

/// The display column of byte `offset` in `line`, with tabs expanded.
fn column_of(line: &str, offset: usize) -> usize {
    let mut column = 0;
    for (cluster, width) in graphemes(&line[..offset.min(line.len())]) {
        column =
            if cluster == "\t" { (column / TAB_WIDTH + 1) * TAB_WIDTH } else { column + usize::from(width) };
    }
    column
}

/// `line` with tabs expanded, and syntax classes per piece.
fn expand(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut column = 0;
    for (cluster, width) in graphemes(line) {
        if cluster == "\t" {
            let next = (column / TAB_WIDTH + 1) * TAB_WIDTH;
            out.extend(std::iter::repeat_n(' ', next - column));
            column = next;
        } else {
            out.push_str(cluster);
            column += usize::from(width);
        }
    }
    out
}

/// The geometry of the source view: the gutter, where code starts, and how far it is
/// scrolled sideways.
struct Gutter {
    theme: Theme,
    area: Rect,
    digits: usize,
    code_x: u16,
    code_width: u16,
    skip: usize,
}

impl Gutter {
    /// Draws the line number, or none for an annotation row, and the rule beside it.
    fn mark(&self, buffer: &mut Buffer, y: u16, number: Option<usize>, color: Option<Color>) {
        let code = self.theme.code();
        if let Some(number) = number {
            let style = color.map_or(Style::DEFAULT.fg(self.theme.comment), |c| Style::DEFAULT.fg(c).bold());
            let text = format!("{number:>width$} ", width = self.digits);
            buffer.set_str(self.area.x + 1, y, &text, code.patch(style), self.digits as u16 + 1);
        }
        let (bar, fg) = match color {
            Some(c) if number.is_some() => ("┃", c),
            _ => ("│", self.theme.line_strong),
        };
        buffer.set_str(self.area.x + self.digits as u16 + 2, y, bar, code.patch(Style::DEFAULT.fg(fg)), 1);
    }

    /// The screen column of display column `column` of the code.
    fn x(&self, column: usize) -> usize {
        usize::from(self.code_x) + column.saturating_sub(self.skip)
    }

    /// Draws a line of code with its syntax colors and tabs expanded.
    fn code(
        &self,
        buffer: &mut Buffer,
        y: u16,
        text: &str,
        range: (u32, u32),
        highlight: Option<&Highlighted>,
    ) {
        let (start, end) = range;
        let mut line = Line::default();
        let mut column = 0;
        let mut push = |piece: &str, style: Style| {
            let mut out = String::with_capacity(piece.len());
            for (cluster, width) in graphemes(piece) {
                if cluster == "\t" {
                    let next = (column / TAB_WIDTH + 1) * TAB_WIDTH;
                    out.extend(std::iter::repeat_n(' ', next - column));
                    column = next;
                } else {
                    out.push_str(cluster);
                    column += usize::from(width);
                }
            }
            line.push(out, style);
        };
        match highlight {
            Some(h) => {
                for (s, e, class) in h.within(start, end, text.len() as u32) {
                    push(&text[s as usize..e as usize], self.theme.code().patch(self.theme.syntax(class)));
                }
            }
            None => push(&text[start as usize..end as usize], self.theme.code()),
        }
        line.render(buffer, self.code_x, y, self.code_width, self.skip);
    }

    /// Draws `style` over display columns `from..to` of a row.
    fn mark_columns(&self, buffer: &mut Buffer, y: u16, from: usize, to: usize, style: Style) {
        let x0 = self.x(from);
        let x1 = self.x(to.max(from + 1)).min(usize::from(self.area.right()));
        if x1 > x0 {
            buffer.patch_style(Rect::new(x0 as u16, y, (x1 - x0) as u16, 1), style);
        }
    }

    /// Draws carets under `columns` with a message after them, wrapped onto more rows when
    /// it is long, and returns the row after the last one used.
    fn annotate(
        &self,
        buffer: &mut Buffer,
        mut y: u16,
        (from, to): (usize, usize),
        message: &str,
        primary: bool,
        style: Style,
    ) -> u16 {
        let style = self.theme.code().patch(style);
        let right = self.area.right();
        self.mark(buffer, y, None, None);
        let x = self.x(from);
        if x >= usize::from(right) {
            return y + 1;
        }
        let carets = if primary { "^".repeat(to.max(from + 1) - from) } else { "-".to_owned() };
        let after = buffer.set_str(x as u16, y, &carets, style, right - x as u16);
        // With little room left after the carets, the message starts below at the left edge.
        let room = usize::from(right.saturating_sub(after + 1));
        let (start, room) = if room >= 24 || room >= str_width(message) {
            (after + 1, room)
        } else {
            y += 1;
            (self.code_x, usize::from(self.code_width))
        };
        for (i, chunk) in wrap_words(message, room.max(8)).into_iter().enumerate() {
            if i > 0 {
                y += 1;
            }
            if y >= self.area.bottom() {
                return y;
            }
            self.mark(buffer, y, None, None);
            buffer.set_str(start, y, &chunk, style, right.saturating_sub(start));
        }
        y + 1
    }
}

fn draw_source(app: &mut App, buffer: &mut Buffer, area: Rect, item: &Item) {
    let theme = app.theme;
    buffer.fill(area, theme.code());
    let finding = &item.finding;
    let Some(source) = app.source(&finding.path, true) else {
        buffer.set_str(
            area.x + 1,
            area.y,
            "The file cannot be read; it may have been moved or deleted.",
            theme.muted(),
            area.width.saturating_sub(1),
        );
        return;
    };
    let (text, lines, highlight) = (source.text.as_str(), &source.lines, source.highlight.as_ref());
    let start = lines.position(text, finding.span.start);
    let end = lines.position(text, finding.span.end);
    // The finding's first line sits a third of the way down.
    let first_line = (start.line as usize).saturating_sub(usize::from(area.height) / 3);
    let last_line = (lines.line_count() as usize).saturating_sub(1);
    let digits = (last_line + 1).to_string().len().max(3);
    let code_x = area.x + digits as u16 + 3;
    let code_width = area.right().saturating_sub(code_x);
    let line_text = |n: u32| {
        lines.line_range(n).map_or("", |(s, e)| {
            let line = &text[s as usize..e as usize];
            line.strip_suffix('\r').unwrap_or(line)
        })
    };
    // Scroll sideways so the start of the finding is visible.
    let caret_column = column_of(line_text(start.line), start.column_utf8 as usize);
    let skip = if caret_column + 8 > usize::from(code_width) {
        caret_column.saturating_sub(usize::from(code_width) / 3)
    } else {
        0
    };
    let gutter = Gutter { theme, area, digits, code_x, code_width, skip };
    let severity = theme.severity(finding.severity);
    let span_style = if theme.rich {
        Style::DEFAULT.bg(theme.code_bg.blend(severity, 48)).underline()
    } else {
        Style::DEFAULT.underline().bold()
    };
    let mut y = area.y;
    let mut line_no = first_line as u32;
    while y < area.bottom() && line_no as usize <= last_line {
        let Some((line_start, _)) = lines.line_range(line_no) else { break };
        let raw = line_text(line_no);
        let in_span = line_no >= start.line && line_no <= end.line;
        gutter.mark(buffer, y, Some(line_no as usize + 1), in_span.then_some(severity));
        gutter.code(buffer, y, text, (line_start, line_start + raw.len() as u32), highlight);
        let end_column = column_of(raw, raw.len());
        let from = if line_no == start.line { column_of(raw, start.column_utf8 as usize) } else { 0 };
        let to = if line_no == end.line { column_of(raw, end.column_utf8 as usize) } else { end_column };
        if in_span {
            gutter.mark_columns(buffer, y, from, to, span_style);
        }
        // Labels: underlined in the code, with their message below.
        let mut notes = Vec::new();
        for label in &finding.labels {
            let p = lines.position(text, label.span.start);
            if p.line == line_no {
                let q = lines.position(text, label.span.end);
                let label_from = column_of(raw, p.column_utf8 as usize);
                let label_to =
                    if q.line == p.line { column_of(raw, q.column_utf8 as usize) } else { end_column };
                gutter.mark_columns(buffer, y, label_from, label_to, Style::DEFAULT.underline());
                notes.push((label_from, label.message.as_str()));
            }
        }
        y += 1;
        if line_no == start.line && y < area.bottom() {
            let to = if end.line == start.line { to } else { end_column };
            let style = Style::DEFAULT.fg(severity).bold();
            y = gutter.annotate(buffer, y, (from, to), &finding.message, true, style);
        }
        for (at, message) in notes {
            if y >= area.bottom() {
                break;
            }
            y = gutter.annotate(buffer, y, (at, at + 1), message, false, Style::DEFAULT.fg(theme.muted));
        }
        line_no += 1;
    }
}

/// `text` in lines of at most `width` columns, broken at spaces where possible.
fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut used = 0;
    for word in text.split_inclusive(' ') {
        let mut word = word;
        let w = str_width(word.trim_end());
        if used > 0 && used + w > width {
            lines.push(String::new());
            used = 0;
        }
        // A word longer than a line is cut.
        while str_width(word.trim_end()) > width {
            let (head, _) = tx0_tui::width::truncate(word, width);
            if head.is_empty() {
                break;
            }
            lines.last_mut().expect("never empty").push_str(head);
            lines.push(String::new());
            word = &word[head.len()..];
        }
        lines.last_mut().expect("never empty").push_str(word);
        used += str_width(word);
    }
    for line in &mut lines {
        line.truncate(line.trim_end().len());
    }
    lines
}

/// A line wrapped to `width` columns at spaces, keeping the styles of its spans; the
/// continuation lines are indented by two columns.
fn wrap_line(line: &Line<'_>, width: usize) -> Vec<Line<'static>> {
    if line.width() <= width || width < 8 {
        return vec![owned(line)];
    }
    let mut out = vec![Line::default()];
    let mut used = 0;
    for span in &line.spans {
        for word in span.text.split_inclusive(' ') {
            let w = str_width(word.trim_end());
            if used > 0 && used + w > width {
                out.push(Line::styled("  ", span.style));
                used = 2;
            }
            out.last_mut().expect("never empty").push(word.to_owned(), span.style);
            used += str_width(word);
        }
    }
    out
}

fn owned(line: &Line<'_>) -> Line<'static> {
    let spans = line.spans.iter().map(|s| Span::new(s.text.to_string(), s.style)).collect();
    Line { spans, style: line.style }
}

/// `rect` without `n` columns on the left and on the right.
fn pad(rect: Rect, n: u16) -> Rect {
    let n = n.min(rect.width / 2);
    Rect { x: rect.x + n, width: rect.width - 2 * n, ..rect }
}

/// The rule in words: what it finds, why it matters, where it runs, and how to turn it off
/// or allow it in one place.
fn rule_lines(app: &mut App, item: &Item) -> Vec<Line<'static>> {
    let theme = app.theme;
    let f = &item.finding;
    let heading = Style::DEFAULT.fg(theme.accent).bold();
    let ink = Style::DEFAULT.fg(theme.ink);
    let muted = Style::DEFAULT.fg(theme.muted);
    let code = Style::DEFAULT.fg(theme.ink).bold();
    let mut out = vec![Line::styled(words::rule_title(&f.rule), Style::DEFAULT.fg(theme.ink).bold())];
    let Some(rule) = app.checker.catalog().rule(&f.rule).cloned() else {
        out.push(Line::styled(f.rule.clone(), muted));
        out.push(Line::default());
        out.push(Line::styled("What it finds", heading));
        out.push(Line::styled(
            "  Suppression comments that cannot be read, give no reason, have expired or match no finding.",
            ink,
        ));
        out.push(Line::styled("What to do", heading));
        out.push(Line::styled("  Correct the comment, or remove it.", ink));
        return out;
    };
    let packs: Vec<_> =
        app.checker.packs().iter().filter(|p| p.rules.iter().any(|r| r.info().id == rule.id)).collect();
    let mut languages: Vec<String> = Vec::new();
    for pack in &packs {
        let name = words::language_name(pack.language.name);
        let extensions: Vec<String> = pack.extensions.iter().map(|e| format!(".{e}")).collect();
        let text = format!("{name} ({})", extensions.join(" "));
        if !languages.contains(&text) {
            languages.push(text);
        }
    }
    let language = packs.first().map_or_else(String::new, |p| words::language_name(p.language.name));
    out.push(Line::styled(
        format!("{} · {} · {}", rule.id, language, words::level(f.severity).to_lowercase()),
        muted,
    ));
    out.push(Line::default());
    out.push(Line::styled("What it finds", heading));
    out.push(Line::styled(format!("  {}", words::sentence(&rule.summary)), ink));
    out.push(Line::styled("Why it matters", heading));
    out.push(Line::styled(format!("  {}", words::why_it_matters(Some(&rule), f.severity)), ink));
    out.push(Line::styled("Where it runs", heading));
    out.push(Line::styled(
        format!("  {}; tier {}: {}.", languages.join(", "), rule.tier.as_str(), words::tier_words(rule.tier)),
        ink,
    ));
    if !rule.params.is_empty() {
        out.push(Line::styled("Settings", heading));
        for param in &rule.params {
            let mut line = Line::styled(
                format!("  {} = {}", param.name, crate::check::param_value(&param.default)),
                code,
            );
            line.push(format!(": {}", param.description), ink);
            out.push(line);
        }
    }
    out.push(Line::styled("Turn it off for the project", heading));
    out.push(Line::styled("  Add this to tx0.toml:", ink));
    out.push(Line::styled(format!("  [rules] \"{}\" = \"off\"", rule.id), code));
    out.push(Line::styled("Allow it in one place", heading));
    let marker =
        if packs.iter().all(|p| p.language.name == "python") && !packs.is_empty() { "#" } else { "//" };
    out.push(Line::styled("  Press s and say why; tx0 writes this comment above the line:", ink));
    out.push(Line::styled(format!("  {marker} tx0: ignore[{}] reason=\"...\"", rule.id), code));
    out
}

fn fix_lines(app: &mut App, item: &Item, width: usize) -> Vec<Line<'static>> {
    let theme = app.theme;
    let ink = Style::DEFAULT.fg(theme.ink);
    let muted = Style::DEFAULT.fg(theme.muted);
    let Some(fix) = &item.finding.fix else {
        let lines = [
            Line::styled("This finding has no automatic fix.", Style::DEFAULT.fg(theme.ink).bold()),
            Line::styled(
                "Change the code as the Rule tab describes, or press s to suppress the finding with a reason.",
                ink,
            ),
        ];
        return lines.iter().flat_map(|l| wrap_line(l, width)).collect();
    };
    // The change comes right after its name, so it shows in a low pane too; what it means
    // for the code follows.
    let how = match fix.applicability {
        Applicability::Safe => "Safe: it does not change what the code does. Press f to apply it.",
        Applicability::Unsafe => {
            "It may change what the code does. Press f and tx0 asks before it writes the file."
        }
        Applicability::Suggestion => "A suggestion: finish the change by hand in your editor (press e).",
    };
    let mut out = Vec::new();
    out.extend(wrap_line(
        &Line::styled(words::sentence(&fix.description), Style::DEFAULT.fg(theme.ink).bold()),
        width,
    ));
    let path = item.finding.path.clone();
    let diff =
        app.source(&path, false).and_then(|s| edit_hunks(&s.text, &fix.edits, 1).ok()).unwrap_or_default();
    for text in diff.lines() {
        let style = if text.starts_with("@@") {
            Style::DEFAULT.fg(theme.accent)
        } else if text.starts_with('+') {
            Style::DEFAULT.fg(theme.added)
        } else if text.starts_with('-') {
            Style::DEFAULT.fg(theme.removed)
        } else {
            muted
        };
        out.push(Line::styled(expand(text), style));
    }
    let how_style =
        if fix.applicability == Applicability::Unsafe { Style::DEFAULT.fg(theme.warning) } else { muted };
    out.extend(wrap_line(&Line::styled(how, how_style), width));
    out
}

fn detail_lines(app: &mut App, item: &Item) -> Vec<Line<'static>> {
    let theme = app.theme;
    let f = &item.finding;
    let place = position(app, &f.path, f.span.start)
        .map_or_else(String::new, |(l, c)| format!(", line {l}, column {c}"));
    let field = |key: &str, value: String| {
        let mut line = Line::default();
        line.push(format!("{key:<11}"), Style::DEFAULT.fg(theme.muted));
        line.push(value, Style::DEFAULT.fg(theme.ink));
        line
    };
    let status = if item.fresh {
        "new: not in the baseline or the last recorded check"
    } else {
        "known: in the baseline or the last recorded check, or nothing was recorded yet"
    };
    let mut out = vec![
        Line::styled(words::sentence(&f.message), Style::DEFAULT.fg(theme.severity(f.severity)).bold()),
        Line::default(),
        field("Where", format!("{}{place}", f.path)),
        field("Level", words::level(f.severity).to_owned()),
        field("Status", status.to_owned()),
        field("Rule", f.rule.clone()),
        field("Tier", item.tier.as_str().to_owned()),
        field("Finding id", item.id.clone()),
    ];
    for label in &f.labels {
        let at = position(app, &f.path, label.span.start)
            .map_or_else(String::new, |(l, c)| format!(" (line {l}, column {c})"));
        out.push(field("Also here", format!("{}{at}", label.message)));
    }
    for note in &f.notes {
        out.push(field("Note", note.clone()));
    }
    out.push(Line::default());
    out.push(Line::styled(
        format!("The id names this finding in the shell, for example: tx0 explain {}", item.id),
        Style::DEFAULT.fg(theme.muted),
    ));
    out
}

/// The prompt row of a search, a suppression or a confirmation, in full sentences.
fn draw_prompt(app: &App, buffer: &mut Buffer, area: Rect) -> Option<(u16, u16)> {
    let theme = app.theme;
    let style = Style::DEFAULT.fg(theme.ink).bg(theme.surface);
    let prompt = Style::DEFAULT.fg(theme.accent).bg(theme.surface).bold();
    match &app.mode {
        Mode::Search(line) => {
            let what = format!(" Search the {}s by name: ", action::group_noun(app.model.group()));
            Some(line.render(buffer, area, &what, prompt, style))
        }
        Mode::Reason(line) => Some(line.render(
            buffer,
            area,
            " Why is this finding fine here? The reason goes into the comment: ",
            prompt,
            style,
        )),
        Mode::Confirm => {
            buffer.fill(area, style);
            let path = app.pending_fix.as_ref().map_or("the file", |(_, p)| p.as_str());
            let name = path.rsplit('/').next().unwrap_or(path);
            let mut text = Line::default();
            text.push(format!(" Apply the fix to {name}? "), prompt);
            text.push("It may change what the code does; ", style.fg(theme.warning).bold());
            text.push("the change is shown above.", style);
            text.render(buffer, area.x, area.y, area.width, 0);
            None
        }
        _ => None,
    }
}

/// Where a picker goes: the palette in the middle near the top, a menu below its chip.
fn picker_area(picker: &Picker, body: Rect) -> Rect {
    let label_width = picker.entries.iter().map(|e| str_width(&e.label)).max().unwrap_or(10);
    let palette = picker.query.is_some();
    if palette {
        let width = (label_width as u16 + 22).clamp(40, body.width.saturating_sub(4).max(40)).min(body.width);
        let height =
            (picker.entries.len() as u16 + 5).min(body.height.saturating_sub(2).max(6)).min(body.height);
        let x = body.x + (body.width - width) / 2;
        Rect::new(x, body.y + 1.min(body.height - height), width, height)
    } else {
        let title_width = str_width(&picker.title) + 8;
        let width = ((label_width + 8).max(title_width) as u16).min(body.width);
        let height = (picker.entries.len() as u16 + 2).min(body.height);
        let anchor = picker.anchor.unwrap_or(Rect::new(body.x + 1, body.y, 1, 1));
        let x = anchor.x.min(body.right().saturating_sub(width));
        Rect::new(x, body.y, width, height)
    }
}

/// The command palette in the middle of the body, or a chip's menu below the chip.
fn draw_picker(app: &mut App, buffer: &mut Buffer, body: Rect, picker: &Picker) -> Option<(u16, u16)> {
    let theme = app.theme;
    let surface = Style::DEFAULT.fg(theme.ink).bg(theme.surface);
    let muted = surface.fg(theme.muted);
    let palette = picker.query.is_some();
    let area = picker_area(picker, body);
    app.hits.picker = area;
    // The action bar says how to choose and close; the palette also says it can be searched.
    let mut block = Block::new(Borders::Rounded)
        .title(Line::styled(picker.title.clone(), surface.fg(theme.accent).bold()))
        .border_style(Style::DEFAULT.fg(theme.accent))
        .style(surface);
    if palette {
        block = block.title_right(Line::styled("type to search · Enter runs · Esc closes", muted));
    }
    let inner = block.render(buffer, area);
    let mut list_area = inner;
    let mut cursor = None;
    if let Some(query) = &picker.query {
        let (top, rest) = inner.take_top(2);
        let row = Rect { height: 1, ..pad(top, 1) };
        let (x, y) = query.render(buffer, row, "› ", surface.fg(theme.accent).bold(), surface);
        if query.text.is_empty() {
            buffer.set_str(
                x,
                y,
                "Search the actions by name, for example fix or group",
                muted,
                row.right() - x,
            );
        }
        cursor = Some((x, y));
        list_area = rest;
    }
    if picker.shown.is_empty() {
        buffer.set_str(
            list_area.x + 2,
            list_area.y,
            "No action matches; Esc closes.",
            muted,
            list_area.width,
        );
        return cursor;
    }
    let mut state = picker.state;
    let rows = list_area;
    let track = Style::DEFAULT.fg(theme.line).bg(theme.surface);
    let thumb = Style::DEFAULT.fg(theme.line_strong).bg(theme.surface);
    let mut regions = Vec::new();
    list(buffer, rows, &mut state, picker.shown.len(), track, thumb, |b, r, i, selected| {
        let (index, matched) = &picker.shown[i];
        let entry = &picker.entries[*index];
        let base = if selected { surface.patch(theme.selected(true)) } else { surface };
        b.fill(r, base);
        let marker = if selected { "▌" } else { " " };
        b.set_str(r.x, r.y, marker, base.fg(theme.accent), 1);
        let mut x = r.x + 2;
        if !palette {
            x = b.set_str(x, r.y, if entry.current { "✓ " } else { "  " }, base.fg(theme.accent).bold(), 2);
        }
        // The key on the right, and in the palette the part of the interface before it.
        // Menus leave the key out: it is on the chip they open from.
        let key = if palette { format!("[{}]", entry.key) } else { String::new() };
        let key_width = str_width(&key) as u16;
        let section_width = if palette { str_width(entry.section) as u16 + 2 } else { 0 };
        let label_end = r.right().saturating_sub(key_width + section_width + 2);
        for (at, (cluster, _)) in grapheme_offsets(&entry.label) {
            let style = if matched.contains(&at) { base.fg(theme.accent).bold().underline() } else { base };
            if x >= label_end {
                break;
            }
            x = b.set_str(x, r.y, cluster, style, label_end - x);
        }
        let key_x = r.right().saturating_sub(key_width + 1);
        if palette {
            b.set_str(
                key_x.saturating_sub(section_width),
                r.y,
                entry.section,
                base.fg(theme.muted),
                section_width,
            );
        }
        b.set_str(key_x, r.y, &key, base.fg(theme.accent).bold(), key_width);
        regions.push((r, i));
    });
    app.hits.picker_rows = regions;
    if let Mode::Picker(open) = &mut app.mode {
        open.state = state;
    }
    cursor
}

/// The hint on the first run: the layout and the palette in three lines.
fn draw_hint(app: &mut App, buffer: &mut Buffer, body: Rect) {
    let theme = app.theme;
    let surface = Style::DEFAULT.fg(theme.ink).bg(theme.surface);
    let first = match layout(body.width) {
        Layout::Wide => {
            "Left: files with findings. Middle: their findings. Right: the one you pick, explained."
        }
        Layout::Medium => {
            "Top left: files with findings. Below: their findings. Right: the one you pick, explained."
        }
        Layout::Narrow => {
            "Top: files with findings. Middle: their findings. Bottom: the one you pick, explained."
        }
    };
    let lines = [
        first,
        "The buttons at the bottom act on it: click one, or press the key in brackets.",
        "Press : (or Ctrl-P) to find any action by name; ? lists all keys.",
    ];
    let text_width = lines.iter().map(|l| str_width(l)).max().unwrap_or(40) as u16;
    let width = (text_width + 6).min(body.width);
    let wrapped: Vec<String> =
        lines.iter().flat_map(|l| wrap_words(l, usize::from(width.saturating_sub(6)))).collect();
    let height = (wrapped.len() as u16 + 5).min(body.height);
    let area = body.centered(width, height);
    app.hits.hint = area;
    let inner = Block::new(Borders::Rounded)
        .title(Line::styled("Welcome to tx0 ui", surface.fg(theme.accent).bold()))
        .border_style(Style::DEFAULT.fg(theme.accent))
        .style(surface)
        .render(buffer, area);
    let text = pad(inner, 2);
    for (i, line) in wrapped.iter().enumerate() {
        let y = text.y + 1 + i as u16;
        if y >= text.bottom() {
            break;
        }
        buffer.set_str(text.x, y, line, surface, text.width);
    }
    let button = Pressable {
        key: "Enter",
        label: "Got it".into(),
        rank: 0,
        emphasis: true,
        action: Action::DismissHint,
    };
    let row = Rect { y: inner.bottom().saturating_sub(1), height: 1, ..text };
    let styles = button_styles(&theme, theme.surface);
    draw_buttons(app, buffer, row, &[button], &styles);
}

fn millis(ms: f64) -> String {
    if ms < 10.0 {
        format!("{ms:.1} ms")
    } else if ms < 10_000.0 {
        format!("{ms:.0} ms")
    } else {
        format!("{:.1} s", ms / 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{column_of, expand, group_digits, shorten, wrap_words};

    #[test]
    fn helpers() {
        assert_eq!(group_digits(0), "0");
        assert_eq!(group_digits(1_234_567), "1\u{202F}234\u{202F}567");
        assert_eq!(shorten("src/server/handler.go", 12), "src/…dler.go");
        assert_eq!(shorten("short.go", 12), "short.go");
        assert_eq!(column_of("\tab", 1), 4);
        assert_eq!(column_of("a\tb", 2), 4);
        assert_eq!(column_of("中x", 3), 2);
        assert_eq!(expand("a\tb"), "a   b");
        assert_eq!(wrap_words("a value is assigned to itself", 10), ["a value is", "assigned", "to itself"]);
        assert_eq!(wrap_words("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    }
}
