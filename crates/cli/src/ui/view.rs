//! Drawing a frame of `tx0 ui` from the state of the interface.

use std::fmt::Write as _;
use std::time::Instant;

use tx0_diagnostics::{Applicability, Severity, edit_hunks};
use tx0_tui::widgets::{Block, Borders, Help, Line, Span, list, status_bar, tabs};
use tx0_tui::width::{graphemes, str_width};
use tx0_tui::{Buffer, Color, Constraint, Direction, Rect, Style};

use super::highlight::Highlighted;
use super::model::Item;
use super::{App, FLASH, Mode, Pane, Tab};

/// Columns a tab advances to the next multiple of.
const TAB_WIDTH: usize = 4;

/// Draws the whole frame and returns where the cursor goes, if anywhere.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer) -> Option<(u16, u16)> {
    let theme = app.theme;
    let area = buffer.area();
    buffer.fill(area, theme.base());
    if area.width < 20 || area.height < 6 {
        buffer.set_str(0, 0, "tx0: the window is too small", theme.base(), area.width);
        return None;
    }
    let (header, rest) = area.take_top(1);
    let (body, footer) = rest.take_bottom(1);
    let (body, prompt) = match app.mode {
        Mode::Search(_) | Mode::Reason(_) | Mode::Confirm => {
            let (b, p) = body.take_bottom(1);
            (b, Some(p))
        }
        _ => (body, None),
    };
    draw_header(app, buffer, header);
    draw_body(app, buffer, body);
    draw_status(app, buffer, footer);
    let cursor = prompt.and_then(|p| draw_prompt(app, buffer, p));
    if matches!(app.mode, Mode::Help) {
        let theme = app.theme;
        Help {
            title: "Keys",
            sections: super::KEYS,
            style: Style::DEFAULT.fg(theme.ink).bg(theme.surface),
            border_style: Style::DEFAULT.fg(theme.accent),
            heading_style: Style::DEFAULT.fg(theme.accent).bold(),
            key_style: Style::DEFAULT.fg(theme.ink).bold(),
        }
        .render(buffer, body);
    }
    cursor
}

fn draw_header(app: &App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let bar = Style::DEFAULT.fg(theme.ink).bg(theme.surface);
    let mut left =
        Line::new(vec![Span::new(" tx0 ", Style::DEFAULT.fg(theme.on_accent).bg(theme.accent).bold())]);
    let root = app.root.file_name().and_then(|n| n.to_str()).unwrap_or("");
    left.push(format!(" {root}"), bar.bold());
    left.push(format!("  {}", app.model.group().title().to_lowercase()), bar.fg(theme.muted));
    if let Some(level) = app.model.filters.level {
        left.push(format!(" · {} and above", level.as_str()), bar.fg(theme.muted));
    }
    if app.model.filters.only_new {
        left.push(" · new only", bar.fg(theme.accent));
    }
    if !app.model.filters.query.is_empty() {
        left.push(format!(" · /{}", app.model.filters.query), bar.fg(theme.accent));
    }
    let (counts, fresh) = app.model.totals();
    let mut right = Line::default();
    for (n, severity) in counts.iter().zip([Severity::Error, Severity::Warning, Severity::Note]) {
        right.push(format!("{} ", group_digits(*n)), bar.fg(theme.severity(severity)).bold());
        right.push(format!("{}  ", plural(*n, severity.as_str())), bar.fg(theme.muted));
    }
    if fresh > 0 {
        right.push(format!("{} new  ", group_digits(fresh)), bar.fg(theme.accent).bold());
    }
    right.push(format!("tier {} ", app.tier.as_str()), bar.fg(theme.muted));
    status_bar(buffer, area, &left, &right, bar);
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 { word.to_owned() } else { format!("{word}s") }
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

fn draw_body(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let wide = area.width >= 120;
    let (rows_area, findings_area, detail_area) = if wide {
        let parts = area.split(
            Direction::Horizontal,
            &[Constraint::Percent(24), Constraint::Percent(30), Constraint::Fill(1)],
        );
        (parts[0], parts[1], parts[2])
    } else if area.width >= 72 {
        let columns = area.split(Direction::Horizontal, &[Constraint::Percent(45), Constraint::Fill(1)]);
        let left = columns[0].split(Direction::Vertical, &[Constraint::Percent(40), Constraint::Fill(1)]);
        (left[0], left[1], columns[1])
    } else {
        let parts = area.split(
            Direction::Vertical,
            &[Constraint::Percent(25), Constraint::Percent(30), Constraint::Fill(1)],
        );
        (parts[0], parts[1], parts[2])
    };
    draw_rows(app, buffer, rows_area);
    draw_findings(app, buffer, findings_area);
    draw_detail(app, buffer, detail_area);
}

fn pane<'a>(app: &App, pane: Pane, title: Line<'a>, right: Line<'a>) -> Block<'a> {
    let theme = app.theme;
    let focused = app.focus == pane;
    let mut title = title;
    for span in &mut title.spans {
        span.style =
            if focused { span.style.fg(theme.accent).bold() } else { span.style.fg(theme.ink).bold() };
    }
    Block::new(Borders::Rounded)
        .title(title)
        .title_right(right)
        .border_style(theme.border(focused))
        .style(theme.panel())
}

fn draw_rows(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let count = Line::styled(group_digits(app.model.rows.len()), theme.muted());
    let block = pane(app, Pane::Rows, Line::raw(app.model.group().title()), count);
    let inner = block.render(buffer, area);
    let focused = app.focus == Pane::Rows;
    let model = &mut app.model;
    if model.rows.is_empty() {
        let text = if app.status.timing.is_none() { "checking" } else { "no findings" };
        buffer.set_str(inner.x + 1, inner.y, text, theme.muted(), inner.width.saturating_sub(1));
        app.hits.rows = inner;
        return;
    }
    let rows = &model.rows;
    let track = Style::DEFAULT.fg(theme.line);
    let thumb = Style::DEFAULT.fg(theme.line_strong);
    let drawn = list(buffer, inner, &mut model.rows_state, rows.len(), track, thumb, |b, r, i, selected| {
        let row = &rows[i];
        let base = if selected { theme.panel().patch(theme.selected(focused)) } else { theme.panel() };
        b.fill(r, base);
        // Counts on the right: errors, warnings and notes, each in its color.
        let mut counts = Line::default();
        for (n, severity) in row.counts.iter().zip([Severity::Error, Severity::Warning, Severity::Note]) {
            if *n > 0 {
                counts.push(format!(" {}", group_digits(*n)), Style::DEFAULT.fg(theme.severity(severity)));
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
            x = b.set_str(x, r.y, &label, base, label_width);
        } else {
            // Search matches stand out.
            for (at, (cluster, _)) in grapheme_offsets(&label) {
                let style =
                    if row.matched.contains(&at) { base.fg(theme.accent).bold().underline() } else { base };
                x = b.set_str(x, r.y, cluster, style, label_width.saturating_sub(x - r.x - 1));
            }
        }
        let _ = x;
        counts.style = base;
        counts.render(b, r.right().saturating_sub(counts_width + 1), r.y, counts_width + 1, 0);
    });
    app.hits.rows = drawn;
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
    for (at, (cluster, width)) in grapheme_offsets(text).collect::<Vec<_>>().into_iter().rev() {
        if used + usize::from(width) > keep_end {
            break;
        }
        used += usize::from(width);
        end_at = at;
        let _ = cluster;
    }
    format!("{start}…{}", &text[end_at..])
}

/// Line and column of a finding, one-based, if its file can be read.
fn position(app: &mut App, path: &str, offset: u32) -> Option<(u32, u32)> {
    let source = app.source(path, false)?;
    let p = source.lines.position(&source.text, offset);
    Some((p.line + 1, p.column_utf8 + 1))
}

fn draw_findings(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let len = app.model.selected_row().map_or(0, |r| r.items.len());
    let title = match app.model.selected_row() {
        Some(row) if app.model.group() != super::model::Group::File => format!("Findings · {}", row.label),
        _ => "Findings".to_owned(),
    };
    let block = pane(app, Pane::Findings, Line::raw(title), Line::styled(group_digits(len), theme.muted()));
    let inner = block.render(buffer, area);
    app.hits.findings = inner;
    if len == 0 {
        return;
    }
    let focused = app.focus == Pane::Findings;
    let by_file = app.model.group() == super::model::Group::File;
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
    theme: &super::theme::Theme,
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
    let severity = theme.severity(f.severity);
    let mark = match f.severity {
        Severity::Error => "●",
        Severity::Warning => "▲",
        Severity::Note => "◆",
    };
    line.push(mark, base.fg(severity));
    line.push(if item.fresh { "+" } else { " " }, base.fg(theme.accent).bold());
    let rule = f.rule.strip_prefix("tx0/").unwrap_or(&f.rule);
    let rule = rule.split_once(':').map_or(rule, |(_, name)| name);
    line.push(format!("{rule} "), base.fg(theme.ink).bold());
    line.push(f.message.as_str(), base.fg(theme.muted));
    line
}

fn draw_detail(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let Some(index) = app.model.selected_index() else {
        let block = pane(app, Pane::Detail, Line::raw("Source"), Line::default());
        let inner = block.render(buffer, area);
        app.hits.detail = inner;
        app.hits.tabs.clear();
        let text = if app.status.timing.is_none() { "checking the tree" } else { "nothing selected" };
        buffer.set_str(inner.x + 1, inner.y, text, theme.muted(), inner.width.saturating_sub(1));
        return;
    };
    let item = app.model.items[index].clone();
    let (source_area, card_area) = if area.height >= 24 {
        let parts = area.split(Direction::Vertical, &[Constraint::Percent(55), Constraint::Fill(1)]);
        (parts[0], parts[1])
    } else {
        let parts = area.split(Direction::Vertical, &[Constraint::Percent(60), Constraint::Fill(1)]);
        (parts[0], parts[1])
    };
    let place = position(app, &item.finding.path, item.finding.span.start)
        .map_or_else(String::new, |(l, c)| format!(":{l}:{c}"));
    let title = Line::raw(format!("{}{place}", item.finding.path));
    let id = Line::styled(item.id.clone(), theme.muted());
    let block = pane(app, Pane::Detail, title, id);
    let inner = block.render(buffer, source_area);
    app.hits.detail = inner;
    draw_source(app, buffer, inner, &item);

    let border = theme.border(app.focus == Pane::Detail);
    let block = Block::new(Borders::Rounded).border_style(border).style(theme.panel());
    let inner = block.render(buffer, card_area);
    let (tab_row, body) = inner.take_top(1);
    let fix_title = match item.finding.fix.as_ref().map(|f| f.applicability) {
        Some(Applicability::Safe) => "Fix · safe",
        Some(Applicability::Unsafe) => "Fix · unsafe",
        Some(Applicability::Suggestion) => "Fix · suggestion",
        None => "Fix · none",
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
        tabs(buffer, tab_area, &["Rule", fix_title, "Details"], selected, tab_style, tab_selected);
    let body = Rect { x: body.x + 1, width: body.width.saturating_sub(2), ..body };
    let width = usize::from(body.width);
    let lines: Vec<Line<'static>> = match app.tab {
        Tab::Rule => rule_lines(app, &item).iter().flat_map(|l| wrap_line(l, width)).collect(),
        Tab::Fix => fix_lines(app, &item),
        Tab::Details => detail_lines(app, &item).iter().flat_map(|l| wrap_line(l, width)).collect(),
    };
    let max_scroll = lines.len().saturating_sub(usize::from(body.height));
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
    theme: super::theme::Theme,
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
        buffer.set_str(area.x + 1, area.y, "the file cannot be read", theme.muted(), area.width);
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

fn rule_lines(app: &mut App, item: &Item) -> Vec<Line<'static>> {
    let theme = app.theme;
    let card = app.card(&item.finding.rule).to_owned();
    let mut out = Vec::new();
    for (i, text) in card.lines().enumerate() {
        if i == 0 {
            out.push(Line::styled(text.to_owned(), Style::DEFAULT.fg(theme.ink).bold()));
            continue;
        }
        match text.split_once(": ") {
            Some((key, value))
                if !key.contains(' ') || key.starts_with("configure") || key.starts_with("suppress") =>
            {
                let mut line = Line::default();
                line.push(format!("{key}: "), Style::DEFAULT.fg(theme.muted));
                line.push(value.to_owned(), Style::DEFAULT.fg(theme.ink));
                out.push(line);
            }
            _ => out.push(Line::styled(text.to_owned(), Style::DEFAULT.fg(theme.ink))),
        }
    }
    out
}

fn fix_lines(app: &mut App, item: &Item) -> Vec<Line<'static>> {
    let theme = app.theme;
    let Some(fix) = &item.finding.fix else {
        return vec![Line::styled(
            "This finding has no automatic fix. The rule (1) says what to do.".to_owned(),
            Style::DEFAULT.fg(theme.muted),
        )];
    };
    let mut out = Vec::new();
    let how = match fix.applicability {
        Applicability::Safe => "safe: keeps behaviour; f applies it",
        Applicability::Unsafe => "unsafe: may change behaviour; f asks first",
        Applicability::Suggestion => "suggestion: a direction to complete by hand",
    };
    let mut head = Line::default();
    head.push(fix.description.clone(), Style::DEFAULT.fg(theme.ink).bold());
    out.push(head);
    out.push(Line::styled(how.to_owned(), Style::DEFAULT.fg(theme.muted)));
    out.push(Line::default());
    let path = item.finding.path.clone();
    let diff =
        app.source(&path, false).and_then(|s| edit_hunks(&s.text, &fix.edits, 2).ok()).unwrap_or_default();
    for text in diff.lines() {
        let style = if text.starts_with("@@") {
            Style::DEFAULT.fg(theme.accent)
        } else if text.starts_with('+') {
            Style::DEFAULT.fg(theme.added)
        } else if text.starts_with('-') {
            Style::DEFAULT.fg(theme.removed)
        } else {
            Style::DEFAULT.fg(theme.muted)
        };
        out.push(Line::styled(expand(text), style));
    }
    out
}

fn detail_lines(app: &mut App, item: &Item) -> Vec<Line<'static>> {
    let theme = app.theme;
    let f = &item.finding;
    let place = position(app, &f.path, f.span.start).map_or_else(String::new, |(l, c)| format!(":{l}:{c}"));
    let field = |key: &str, value: String| {
        let mut line = Line::default();
        line.push(format!("{key:<9}"), Style::DEFAULT.fg(theme.muted));
        line.push(value, Style::DEFAULT.fg(theme.ink));
        line
    };
    let mut out = vec![
        Line::styled(f.message.clone(), Style::DEFAULT.fg(theme.severity(f.severity)).bold()),
        Line::default(),
        field("id", item.id.clone()),
        field("rule", f.rule.clone()),
        field("level", f.severity.as_str().to_owned()),
        field("tier", item.tier.as_str().to_owned()),
        field("where", format!("{}{place}", f.path)),
        field("status", if item.fresh { "new".to_owned() } else { "existing".to_owned() }),
    ];
    for label in &f.labels {
        let at =
            position(app, &f.path, label.span.start).map_or_else(String::new, |(l, c)| format!(" ({l}:{c})"));
        out.push(field("label", format!("{}{at}", label.message)));
    }
    for note in &f.notes {
        out.push(field("note", note.clone()));
    }
    let mut hint = String::new();
    let _ = write!(hint, "s suppresses it with a reason; y copies the id");
    out.push(Line::default());
    out.push(Line::styled(hint, Style::DEFAULT.fg(theme.muted)));
    out
}

fn draw_prompt(app: &App, buffer: &mut Buffer, area: Rect) -> Option<(u16, u16)> {
    let theme = app.theme;
    let style = Style::DEFAULT.fg(theme.ink).bg(theme.surface);
    let prompt = Style::DEFAULT.fg(theme.accent).bg(theme.surface).bold();
    match &app.mode {
        Mode::Search(line) => Some(line.render(buffer, area, " / ", prompt, style)),
        Mode::Reason(line) => Some(line.render(buffer, area, " reason for the suppression: ", prompt, style)),
        Mode::Confirm => {
            buffer.fill(area, style);
            let mut text = Line::default();
            text.push(" apply an unsafe fix? ", Style::DEFAULT.fg(theme.warning).bold());
            text.push("it may change behaviour; see the diff.  ", style.fg(theme.muted));
            text.push("y", prompt);
            text.push(" applies, any other key cancels", style.fg(theme.muted));
            text.render(buffer, area.x, area.y, area.width, 0);
            None
        }
        _ => None,
    }
}

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

fn draw_status(app: &App, buffer: &mut Buffer, area: Rect) {
    let theme = app.theme;
    let bar = Style::DEFAULT.fg(theme.muted).bg(theme.surface);
    let mut left = Line::default();
    if let Some(error) = &app.status.failed {
        left.push(format!(" {error}"), bar.fg(theme.error).bold());
    } else if let Some((note, at)) = &app.status.note
        && at.elapsed() < super::NOTE
    {
        left.push(format!(" {note}"), bar.fg(theme.ink));
    } else {
        for (key, what) in
            [("?", "keys"), ("/", "search"), ("f", "fix"), ("s", "suppress"), ("e", "edit"), ("q", "quit")]
        {
            left.push(format!(" {key}"), bar.fg(theme.ink).bold());
            left.push(format!(" {what} "), bar);
        }
    }
    let mut right = Line::default();
    if let Some((what, since)) = app.status.busy {
        let frame = (since.elapsed().as_millis() / 80) as usize % SPINNER.len();
        right.push(format!("{} {what}  ", SPINNER[frame]), bar.fg(theme.accent));
    }
    if let Some(timing) = app.status.timing {
        right.push(format!("check {} ", millis(timing.millis)), bar.fg(theme.ink));
        let files = if timing.files == 1 {
            "1 file".to_owned()
        } else {
            format!("{} files", group_digits(timing.files))
        };
        right.push(format!("· {files}, {} cached ", group_digits(timing.cached)), bar);
    }
    if app.show_timings
        && let Some(frame) = app.status.frame
    {
        right.push(format!("· frame {:.2} ms {} B ", frame.as_secs_f64() * 1000.0, app.status.bytes), bar);
    }
    status_bar(buffer, area, &left, &right, bar);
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
