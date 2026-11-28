//! Frames of `tx0 ui` drawn from a known state and compared with golden text, and clicks
//! on what the frames show: the action bar, the chips, their menus, the palette, the
//! first-run hint, the empty states and the confirmation of a fix.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use tx0_config::Tier;
use tx0_diagnostics::{Applicability, Edit, Finding, Fix, Severity, Span};
use tx0_fingerprint::Fingerprint;
use tx0_testkit::snapshot;
use tx0_tui::input::Button;
use tx0_tui::{Buffer, ColorMode, Event, Key, KeyCode, Mods, Mouse, MouseKind};

use super::engine::{Request, Timing, Update, Watch};
use super::theme::Theme;
use super::{App, Mode, view};

const MAIN: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
const P: &str = "package p\n\nfunc f(x int, ok bool) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\tif ok == true {\n\t\treturn 1\n\t}\n\treturn x\n}\n";

/// A directory with the two files the findings are in, under the system's temporary
/// directory, removed when dropped.
struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tx0-ui-{name}-{}", std::process::id())).join("shop");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.go"), MAIN).unwrap();
        std::fs::write(dir.join("p.go"), P).unwrap();
        Self(dir)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap_or(&self.0));
    }
}

fn span_of(text: &str, needle: &str) -> Span {
    let start = text.find(needle).unwrap() as u32;
    Span::new(start, start + needle.len() as u32)
}

fn finding(path: &str, text: &str, rule: &str, needle: &str, message: &str, fix: Option<Fix>) -> Finding {
    Finding {
        rule: rule.into(),
        severity: Severity::Warning,
        path: path.into(),
        span: span_of(text, needle),
        message: message.into(),
        labels: Vec::new(),
        notes: Vec::new(),
        fix,
        identity: Fingerprint::of("test", &(path, needle)),
    }
}

fn findings() -> Vec<Finding> {
    let brk = span_of(P, "\t\tbreak\n");
    let cmp = span_of(P, "ok == true");
    vec![
        finding("main.go", MAIN, "tx0/go:self-assignment", "x = x", "`x` is assigned to itself", None),
        finding(
            "p.go",
            P,
            "tx0/go:redundant-break",
            "break",
            "this `break` is redundant: a case ends by itself",
            Some(Fix {
                description: "remove the `break`".into(),
                applicability: Applicability::Safe,
                edits: vec![Edit { span: brk, replacement: String::new() }],
            }),
        ),
        finding(
            "p.go",
            P,
            "tx0/go:bool-literal-comparison",
            "ok == true",
            "the comparison with `true` can be left out",
            Some(Fix {
                description: "write `ok`".into(),
                applicability: Applicability::Unsafe,
                edits: vec![Edit { span: cmp, replacement: "ok".into() }],
            }),
        ),
    ]
}

fn start(tree: &Tree, found: Vec<Finding>, files: usize) -> (App, Receiver<Request>) {
    let (requests, incoming) = channel();
    let theme = Theme::new(true, ColorMode::TrueColor);
    let mut app = App::new(crate::check::checker(), theme, tree.0.clone(), Tier::Strict, requests);
    let ids: Vec<String> =
        ["40KHC6V09", "CHSTR2TCF", "B1MCM4JBQ"].iter().take(found.len()).map(|s| (*s).to_owned()).collect();
    let fresh = found.iter().map(|f| f.rule.ends_with("comparison")).collect();
    let timing = Timing { millis: 4.4, files: 2, cached: 0 };
    app.apply(Update::All { findings: found, ids, fresh, timing, files, tier: Tier::Strict });
    app.apply(Update::Watch(Watch::Watching));
    (app, incoming)
}

fn frame(app: &mut App, width: u16, height: u16) -> String {
    let mut buffer = Buffer::new(width, height);
    view::draw(app, &mut buffer);
    buffer.to_text()
}

/// The cell where `text` starts on the screen.
fn find(screen: &str, text: &str) -> (u16, u16) {
    for (y, line) in screen.lines().enumerate() {
        if let Some(at) = line.find(text) {
            return (line[..at].chars().count() as u16, y as u16);
        }
    }
    panic!("the screen does not show {text:?}:\n{screen}");
}

fn click(app: &mut App, (x, y): (u16, u16)) {
    app.handle(&Event::Mouse(Mouse { kind: MouseKind::Down(Button::Left), x, y, mods: Mods::NONE }));
}

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c {
            '\r' => KeyCode::Enter,
            '\x1b' => KeyCode::Esc,
            c => KeyCode::Char(c),
        };
        app.handle(&Event::Key(Key::plain(code)));
    }
}

#[test]
fn the_first_frame_explains_itself() {
    let tree = Tree::new("first");
    let (mut app, _requests) = start(&tree, findings(), 2);
    app.hint = true;
    snapshot("ui/first-run-132x36", &frame(&mut app, 132, 36));
    // Any key hides the hint; Enter does nothing else.
    press(&mut app, "\r");
    assert!(!app.hint);
    snapshot("ui/start-132x36", &frame(&mut app, 132, 36));
    snapshot("ui/start-90x30", &frame(&mut app, 90, 30));
    snapshot("ui/start-60x24", &frame(&mut app, 60, 24));
}

#[test]
fn the_action_bar_follows_the_selection_and_its_buttons_click() {
    let tree = Tree::new("bar");
    let (mut app, requests) = start(&tree, findings(), 2);
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("[s] Suppress…"), "{screen}");
    assert!(!screen.contains("Apply fix"), "the selected finding has no fix:\n{screen}");
    // The next finding has a safe fix, which a click on its button applies.
    press(&mut app, "n");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("[f] Apply fix (safe)"), "{screen}");
    snapshot("ui/safe-fix-132x36", &screen);
    click(&mut app, find(&screen, "[f] Apply fix (safe)"));
    match requests.try_recv() {
        Ok(Request::Fix { id, path, unsafe_too: false }) => {
            assert_eq!((id.as_str(), path.as_str()), ("CHSTR2TCF", "p.go"));
        }
        other => panic!("no safe fix was asked for: {other:?}"),
    }
    // A fix that may change behaviour asks first, in a sentence, with Apply as the default.
    press(&mut app, "n");
    let screen = frame(&mut app, 132, 36);
    click(&mut app, find(&screen, "[f] Apply fix (may change behaviour)"));
    assert!(matches!(app.mode, Mode::Confirm));
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/confirm-132x36", &screen);
    click(&mut app, find(&screen, "[Esc] Cancel"));
    assert!(matches!(app.mode, Mode::Normal) && requests.try_recv().is_err(), "cancelled");
    press(&mut app, "f\r");
    assert!(matches!(requests.try_recv(), Ok(Request::Fix { unsafe_too: true, .. })), "Enter applies");
    // Suppress asks for the reason in a sentence.
    let screen = frame(&mut app, 132, 36);
    click(&mut app, find(&screen, "[s] Suppress…"));
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("Why is this finding fine here?"), "{screen}");
    assert!(screen.contains("[Enter] Write the suppression comment"), "{screen}");
}

#[test]
fn chips_open_menus_and_filters_say_what_they_hide() {
    let tree = Tree::new("chips");
    let (mut app, _requests) = start(&tree, findings(), 2);
    let screen = frame(&mut app, 132, 36);
    click(&mut app, find(&screen, "[L] Level: all ▾"));
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/level-menu-132x36", &screen);
    click(&mut app, find(&screen, "Show errors only"));
    assert_eq!(app.model.filters.level, Some(Severity::Error));
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/filtered-empty-132x36", &screen);
    assert!(screen.contains("No findings match the"), "{screen}");
    // The empty state's own button clears the filters.
    let chip = find(&screen, "[x] Clear filters");
    let button = screen.lines().enumerate().skip(usize::from(chip.1) + 1).find_map(|(y, line)| {
        line.find("[x] Clear filters").map(|at| (line[..at].chars().count() as u16, y as u16))
    });
    click(&mut app, button.expect("the empty state has a button"));
    assert_eq!(app.model.filters.level, None);
    // The group chip's menu marks the grouping in effect.
    let screen = frame(&mut app, 132, 36);
    click(&mut app, find(&screen, "[o] Group: files ▾"));
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("✓ Group by file"), "{screen}");
    press(&mut app, "j\r");
    assert_eq!(app.model.group(), super::model::Group::Rule);
}

#[test]
fn the_palette_finds_every_action_by_name() {
    let tree = Tree::new("palette");
    let (mut app, requests) = start(&tree, findings(), 2);
    press(&mut app, ":");
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/palette-132x36", &screen);
    for wanted in ["All actions", "Suppress this finding, with a reason", "[s]", "Quit tx0 ui", "[q]"] {
        assert!(screen.contains(wanted), "{wanted}:\n{screen}");
    }
    press(&mut app, "group rule");
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/palette-search-132x36", &screen);
    press(&mut app, "\r");
    assert_eq!(app.model.group(), super::model::Group::Rule);
    // Ctrl-P opens it too, and a click on an entry runs it.
    app.handle(&Event::Key(Key::new(KeyCode::Char('p'), Mods::CTRL)));
    press(&mut app, "again");
    let screen = frame(&mut app, 132, 36);
    click(&mut app, find(&screen, "Check everything again"));
    assert!(matches!(requests.try_recv(), Ok(Request::Rerun)));
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn empty_states_say_what_to_do() {
    let tree = Tree::new("empty");
    let (mut app, _requests) = start(&tree, Vec::new(), 2);
    let screen = frame(&mut app, 100, 24);
    snapshot("ui/no-findings-100x24", &screen);
    assert!(screen.contains("tx0 is watching your files;"), "{screen}");
    app.apply(Update::Watch(Watch::Polling("TX0_UI_POLL is set".into())));
    let screen = frame(&mut app, 100, 24);
    assert!(screen.contains("tx0 looks at your files every 2"), "{screen}");
    assert!(screen.contains("looking for changes every 2 s"), "{screen}");
    let (mut app, _requests) = start(&tree, Vec::new(), 0);
    let screen = frame(&mut app, 100, 24);
    snapshot("ui/no-files-100x24", &screen);
    assert!(screen.contains("No files tx0 can check here."), "{screen}");
    assert!(screen.contains("Supported languages: C,"), "{screen}");
}

#[test]
fn a_reread_configuration_with_an_error_is_reported() {
    let tree = Tree::new("config");
    let (mut app, _requests) = start(&tree, findings(), 2);
    app.apply(Update::Config(Some("unknown key `tiers` at line 1 of tx0.toml".into())));
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("tx0.toml has an error, so its last good settings stay in use"), "{screen}");
    app.apply(Update::Config(None));
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("tx0.toml reads again"), "{screen}");
}

#[test]
fn the_first_check_shows_findings_as_they_come_and_flashes_none() {
    let tree = Tree::new("parts");
    let (requests, _incoming) = channel();
    let theme = Theme::new(true, ColorMode::TrueColor);
    let mut app = App::new(crate::check::checker(), theme, tree.0.clone(), Tier::Strict, requests);
    app.apply(Update::Busy("checking"));
    let mut found = findings();
    let later = found.split_off(1);
    app.apply(Update::Part { findings: found.clone(), ids: vec!["40KHC6V09".into()], fresh: vec![false] });
    assert_eq!(app.model.items.len(), 1);
    assert!(frame(&mut app, 132, 36).contains("`x` is assigned to itself"));
    let part_ids = vec!["CHST".into(), "B1MC".into()];
    app.apply(Update::Part { findings: later.clone(), ids: part_ids, fresh: vec![false, false] });
    assert_eq!(app.model.items.len(), 3);
    assert!(app.status.busy.is_some(), "still checking");
    found.extend(later);
    let timing = Timing { millis: 4.4, files: 2, cached: 0 };
    let ids = vec!["40KHC6V09".to_owned(), "CHSTR2TCF".to_owned(), "B1MCM4JBQ".to_owned()];
    let fresh = vec![false; 3];
    app.apply(Update::All { findings: found, ids, fresh, timing, files: 2, tier: Tier::Strict });
    assert_eq!(app.model.items.len(), 3);
    assert!(app.status.busy.is_none());
    assert!(app.flash_until.is_none(), "the end of the first check flashes nothing");
    assert_eq!(app.model.items[2].id, "B1MCM4JBQ", "the ids of the whole check replace those of the parts");
}
