//! Widgets drawn into buffers and compared with golden text, and a frame sent through the
//! renderer into the emulated terminal.

use tx0_testkit::snapshot;
use tx0_tui::widgets::{
    Block, Borders, Help, HelpSection, InputLine, Line, ListState, Span, list, paragraph, status_bar, tabs,
};
use tx0_tui::{Buffer, Color, ColorMode, Constraint, Direction, Renderer, Screen, Style};

/// A screen of the shape of a findings browser: three panes, tabs, an input line and a
/// status bar.
fn browser(width: u16, height: u16) -> Buffer {
    let mut buffer = Buffer::new(width, height);
    let area = buffer.area();
    let (main, bottom) = area.take_bottom(2);
    let columns = main
        .split(Direction::Horizontal, &[Constraint::Length(22), Constraint::Fill(1), Constraint::Fill(2)]);

    let files = ["src/main.go", "src/server/handler.go", "lib/util.py", "web/app.ts", "中文/名前.go"];
    let inner = Block::new(Borders::Rounded).title("Files").title_right("5").render(&mut buffer, columns[0]);
    let mut state = ListState { selected: 1, offset: 0 };
    list(
        &mut buffer,
        inner,
        &mut state,
        files.len(),
        Style::DEFAULT,
        Style::DEFAULT,
        |b, row, i, selected| {
            let marker = if selected { "› " } else { "  " };
            let line =
                Line::new(vec![Span::raw(marker), Span::raw(files[i]), Span::raw(format!(" {}", i + 1))]);
            line.render(b, row.x, row.y, row.width, 0);
        },
    );

    let inner = Block::new(Borders::Rounded).title("Findings").render(&mut buffer, columns[1]);
    let mut state = ListState::default();
    list(&mut buffer, inner, &mut state, 10_000, Style::DEFAULT, Style::DEFAULT, |b, row, i, _| {
        b.set_str(row.x, row.y, &format!("{:>4}:2 warning unused-{i}", i * 7 + 1), Style::DEFAULT, row.width);
    });

    let inner = Block::new(Borders::Rounded).title("Source").render(&mut buffer, columns[2]);
    let (tab_row, body) = inner.take_top(1);
    tabs(&mut buffer, tab_row, &["Source", "Rule", "Fix"], 0, Style::DEFAULT, Style::DEFAULT.reverse());
    let code = [
        Line::new(vec![Span::raw(" 12 │ "), Span::raw("func f() {")]),
        Line::new(vec![Span::raw(" 13 │ "), Span::raw("\tx := 1")]),
        Line::new(vec![Span::raw("    │      "), Span::raw("^ x is never used")]),
        Line::new(vec![Span::raw(" 14 │ "), Span::raw("}")]),
    ];
    paragraph(&mut buffer, body, &code, 0, 0);

    let input = InputLine::new("unused on purpose");
    input.render(&mut buffer, bottom.row(0), "reason: ", Style::DEFAULT, Style::DEFAULT);
    status_bar(
        &mut buffer,
        bottom.row(1),
        &Line::raw(" 5 files  12 findings"),
        &Line::raw("check 3.1 ms "),
        Style::DEFAULT,
    );
    buffer
}

#[test]
fn findings_browser() {
    snapshot("browser-80x16", &browser(80, 16).to_text());
}

#[test]
fn narrow_terminals_clip_without_breaking_wide_text() {
    snapshot("browser-44x10", &browser(44, 10).to_text());
}

#[test]
fn help_overlay() {
    let mut buffer = browser(80, 16);
    let sections = [
        HelpSection {
            title: "Move",
            keys: &[("j k ↓ ↑", "next, previous"), ("tab", "next pane"), ("/", "search")],
        },
        HelpSection { title: "Act", keys: &[("f", "apply fix"), ("s", "suppress"), ("e", "open in editor")] },
    ];
    let help = Help {
        title: "Keys",
        sections: &sections,
        style: Style::DEFAULT,
        border_style: Style::DEFAULT,
        heading_style: Style::DEFAULT,
        key_style: Style::DEFAULT,
    };
    let area = buffer.area();
    help.render(&mut buffer, area);
    snapshot("help-80x16", &buffer.to_text());
}

/// What the renderer writes for a full frame, read back by the emulated terminal, is the
/// frame; and the next frame after a small change writes little.
#[test]
fn rendered_frames_reach_the_screen() {
    let mut renderer = Renderer::new(80, 16, ColorMode::TrueColor);
    let mut screen = Screen::new(80, 16);
    let mut frame = browser(80, 16);
    frame.patch_style(tx0_tui::Rect::new(1, 2, 20, 1), Style::DEFAULT.bg(Color::hex(0x001f_2de6)));
    let mut out = Vec::new();
    renderer.render(&frame, None, &mut out);
    screen.feed(&out);
    assert_eq!(screen.to_buffer(), frame);

    let mut next = frame.clone();
    next.set_str(66, 15, "2.4", Style::DEFAULT, 3);
    out.clear();
    renderer.render(&next, None, &mut out);
    assert_eq!(String::from_utf8_lossy(&out), "\x1b[?2026h\x1b[16;67H2.4\x1b[?2026l");
    screen.feed(&out);
    assert_eq!(screen.to_buffer(), next);
}
