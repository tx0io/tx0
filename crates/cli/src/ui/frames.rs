//! Frames of `tx0 ui` drawn from a known state with ratatui's test backend and compared with
//! golden text, keys and clicks on what the frames show, and the time a hundred thousand
//! findings take to count, group, search and draw.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tx0_config::Tier;
use tx0_diagnostics::{Applicability, Edit, Finding, Fix, Severity, Span};
use tx0_fingerprint::Fingerprint;
use tx0_testkit::snapshot;
use tx0_tui::ColorMode;

use super::app::{App, Confirm, Mode};
use super::engine::{Request, Timing, Update, Watch};
use super::theme::Theme;
use super::views::Kind;

const MAIN: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
const P: &str = "package p\n\nfunc f(x int, ok bool) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\tif ok == true {\n\t\treturn 1\n\t}\n\treturn x\n}\n";

/// A directory with the files the findings are in, under the system's temporary
/// directory, removed when dropped.
struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tx0-ui-{name}-{}", std::process::id())).join("shop");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.go"), MAIN).unwrap();
        std::fs::write(dir.join("p.go"), P).unwrap();
        std::fs::write(dir.join("tx0.toml"), "# The shop's settings.\ntier = \"strict\" # for now\n")
            .unwrap();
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

fn app_for(tree: &Tree, theme: Theme) -> (App, Receiver<Request>) {
    let (requests, incoming) = channel();
    let app = App::new(crate::check::checker(), theme, tree.0.clone(), Tier::Strict, requests);
    (app, incoming)
}

fn start(tree: &Tree, found: Vec<Finding>, files: usize) -> (App, Receiver<Request>) {
    let (mut app, incoming) = app_for(tree, Theme::new(true, ColorMode::TrueColor, true));
    load(&mut app, found, files);
    (app, incoming)
}

fn load(app: &mut App, found: Vec<Finding>, files: usize) {
    let ids: Vec<String> =
        ["40KHC6V09", "CHSTR2TCF", "B1MCM4JBQ"].iter().take(found.len()).map(|s| (*s).to_owned()).collect();
    let fresh = found.iter().map(|f| f.rule.ends_with("comparison")).collect();
    let timing = Timing { millis: 4.4, files: 2, cached: 0 };
    app.apply(Update::All { findings: found, ids, fresh, timing, files, tier: Tier::Strict });
    app.apply(Update::Watch(Watch::Watching));
}

/// Draws a frame and returns it as text, one line per row, without trailing spaces.
fn frame(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    app.tick(Instant::now() + Duration::from_secs(5));
    terminal.draw(|f| super::draw::draw(app, f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..height {
        let mut line = String::new();
        for x in 0..width {
            line.push_str(buffer[(x, y)].symbol());
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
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
    let event = |kind| MouseEvent { kind, column: x, row: y, modifiers: KeyModifiers::NONE };
    app.mouse(event(MouseEventKind::Down(MouseButton::Left)));
    app.mouse(event(MouseEventKind::Up(MouseButton::Left)));
}

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c {
            '\r' => KeyCode::Enter,
            '\x08' => KeyCode::Backspace,
            '\x1b' => KeyCode::Esc,
            '\t' => KeyCode::Tab,
            c => KeyCode::Char(c),
        };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
        app.tick(Instant::now() + Duration::from_secs(5));
    }
}

#[test]
fn the_overview_tells_the_story_and_the_first_run_explains_itself() {
    let tree = Tree::new("first");
    let (mut app, _requests) = start(&tree, findings(), 2);
    app.mode = Mode::Welcome;
    snapshot("ui/first-run-132x36", &frame(&mut app, 132, 36));
    // Enter answers the popup and does nothing else.
    press(&mut app, "\r");
    assert!(matches!(app.mode, Mode::Normal));
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/overview-132x36", &screen);
    for wanted in ["Security", "Reliability", "Maintainability", "Performance", "Top rules", "Top files"] {
        assert!(screen.contains(wanted), "{wanted}:\n{screen}");
    }
    snapshot("ui/overview-100x30", &frame(&mut app, 100, 30));
    snapshot("ui/overview-90x30", &frame(&mut app, 90, 30));
    snapshot("ui/overview-60x20", &frame(&mut app, 60, 20));
    let small = frame(&mut app, 50, 12);
    assert!(small.contains("tx0 ui needs 60x16"), "{small}");
}

#[test]
fn drilling_down_from_an_area_to_a_finding_and_back() {
    let tree = Tree::new("drill");
    let (mut app, _requests) = start(&tree, findings(), 2);
    // Style has two rules in one pack, so the list of its rules shows.
    press(&mut app, "5");
    assert_eq!(app.view().kind, Kind::Groups(super::model::Key::Rule));
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/area-rules-132x36", &screen);
    assert!(screen.contains("Overview › style/conventions"), "{screen}");
    // A rule with findings in one file goes straight to them.
    press(&mut app, "\r");
    assert_eq!(app.view().kind, Kind::Findings);
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/findings-132x36", &screen);
    press(&mut app, "\r");
    assert_eq!(app.view().kind, Kind::Detail);
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/detail-132x36", &screen);
    assert!(screen.contains("+ \t\t".trim()) || screen.contains("- "), "the fix shows as a diff:\n{screen}");
    // n goes to the next finding in the file, Esc back up, where the list follows.
    press(&mut app, "n");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("2 of 2 in the file"), "{screen}");
    press(&mut app, "\x1b");
    assert_eq!(app.view().kind, Kind::Findings);
    press(&mut app, "\x1b\x1b");
    assert_eq!(app.view().kind, Kind::Overview);
    // The crumbs take a click.
    press(&mut app, "5\r");
    let screen = frame(&mut app, 132, 36);
    click(&mut app, find(&screen, "Overview"));
    assert_eq!(app.stack.len(), 1);
    snapshot("ui/detail-100x30", &{
        press(&mut app, "5\r\r");
        frame(&mut app, 100, 30)
    });
}

#[test]
fn commands_complete_and_take_you_there() {
    let tree = Tree::new("command");
    let (mut app, requests) = start(&tree, findings(), 2);
    press(&mut app, ":");
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/command-132x36", &screen);
    press(&mut app, "ru\t");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains(":  rule"), "{screen}");
    press(&mut app, "selfas\t\r");
    assert_eq!(app.view().kind, Kind::Findings);
    assert!(frame(&mut app, 132, 36).contains("`x` is assigned to itself"));
    press(&mut app, ":file p.go\r");
    assert_eq!(app.view().kind, Kind::Findings);
    assert_eq!(app.view().len(), 2);
    press(&mut app, ":recheck\r");
    assert!(matches!(requests.try_recv(), Ok(Request::Rerun)));
    press(&mut app, ":nothing\r");
    assert!(frame(&mut app, 132, 36).contains("No command :nothing"));
    press(&mut app, ":new\r");
    assert!(app.model.filters.only_new);
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("Showing only new findings"), "{screen}");
    press(&mut app, "x");
    assert!(!app.model.filters.only_new);
}

#[test]
fn the_filter_narrows_lists_as_you_type() {
    let tree = Tree::new("filter");
    let (mut app, _requests) = start(&tree, findings(), 2);
    press(&mut app, "gf");
    assert_eq!(app.view().kind, Kind::Groups(super::model::Key::File));
    assert_eq!(app.view().len(), 2);
    press(&mut app, "/p.g");
    assert_eq!(app.view().len(), 1);
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/filter-132x36", &screen);
    press(&mut app, "\r");
    assert!(matches!(app.mode, Mode::Normal));
    assert!(frame(&mut app, 132, 36).contains("Files /p.g"));
    // Esc clears the filter first, then goes back.
    press(&mut app, "\x1b");
    assert_eq!(app.view().len(), 2);
    press(&mut app, "\x1b");
    assert_eq!(app.view().kind, Kind::Overview);
    // Findings are filtered by path, rule, message and id.
    press(&mut app, "gl/comparison");
    assert_eq!(app.view().len(), 1);
}

#[test]
fn prefix_keys_show_where_they_go_and_help_lists_every_key() {
    let tree = Tree::new("prefix");
    let (mut app, _requests) = start(&tree, findings(), 2);
    press(&mut app, "g");
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/which-key-132x36", &screen);
    press(&mut app, "s");
    assert_eq!(app.view().scope.area, Some(tx0_config::Area::Security));
    press(&mut app, "?");
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/help-132x36", &screen);
    assert!(screen.contains("apply the fix"), "{screen}");
    press(&mut app, "x");
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn fixes_apply_and_unsafe_ones_ask_with_the_diff() {
    let tree = Tree::new("fix");
    let (mut app, requests) = start(&tree, findings(), 2);
    press(&mut app, ":file p.go\r");
    press(&mut app, "f");
    match requests.try_recv() {
        Ok(Request::Fix { id, path, unsafe_too: false }) => {
            assert_eq!((id.as_str(), path.as_str()), ("CHSTR2TCF", "p.go"));
        }
        other => panic!("no safe fix was asked for: {other:?}"),
    }
    press(&mut app, "jf");
    assert!(matches!(app.mode, Mode::Confirm(Confirm::Fix { .. })));
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/confirm-fix-132x36", &screen);
    assert!(screen.contains("Apply the fix to p.go?"), "{screen}");
    press(&mut app, "\x1b");
    assert!(requests.try_recv().is_err(), "cancelled");
    // `y` is also "copy id": it does not confirm.
    press(&mut app, "fy");
    assert!(requests.try_recv().is_err(), "y does not apply");
    press(&mut app, "f\r");
    assert!(matches!(requests.try_recv(), Ok(Request::Fix { unsafe_too: true, .. })), "Enter applies");
    // Suppress asks for the reason; an empty one keeps the dialog open, so what is typed
    // next is the reason and not a command.
    press(&mut app, "s");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("Why is this finding fine here?"), "{screen}");
    press(&mut app, "\r");
    assert!(matches!(app.mode, Mode::Reason(_)), "the dialog stays open");
    press(&mut app, "generated\r");
    match requests.try_recv() {
        Ok(Request::Suppress { reason, .. }) => assert_eq!(reason, "generated"),
        other => panic!("no suppression: {other:?}"),
    }
}

#[test]
fn quick_actions_write_tx0_toml_after_showing_the_diff() {
    let tree = Tree::new("actions");
    let (mut app, requests) = start(&tree, findings(), 2);
    press(&mut app, ":file main.go\r");
    press(&mut app, "a");
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/actions-132x36", &screen);
    press(&mut app, "o");
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/confirm-config-132x36", &screen);
    assert!(screen.contains("+ paths = [\"main.go\"]"), "{screen}");
    press(&mut app, "\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert_eq!(
        text,
        "# The shop's settings.\ntier = \"strict\" # for now\n\n[[overrides]]\npaths = [\"main.go\"]\nrules = { \"tx0/go:self-assignment\" = \"off\" }\n"
    );
    assert!(matches!(requests.try_recv(), Ok(Request::Changed { .. })), "the change is checked at once");
    // Lowering the level for the project goes under [rules].
    press(&mut app, "an\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert!(text.ends_with("\n[rules]\n\"tx0/go:self-assignment\" = \"note\"\n"), "{text}");
}

#[test]
fn settings_show_where_values_come_from_and_change_tx0_toml() {
    let tree = Tree::new("settings");
    let (mut app, requests) = start(&tree, findings(), 2);
    press(&mut app, ",");
    assert_eq!(app.view().kind, Kind::Settings);
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/settings-132x36", &screen);
    assert!(screen.contains("tx0.toml:2"), "the tier comes from line 2:\n{screen}");
    // The tier is a choice from a menu.
    press(&mut app, "\r\r");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("recommended"), "{screen}");
    press(&mut app, "4\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert_eq!(text, "# The shop's settings.\ntier = \"all\" # for now\n");
    assert!(matches!(requests.try_recv(), Ok(Request::Changed { .. })));
    // The rule catalogue is searched with /, a rule turned off with space.
    press(&mut app, "/self-assignment go");
    press(&mut app, "\r");
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/settings-rules-132x36", &screen);
    press(&mut app, " ");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("+ \"tx0/go:self-assignment\" = \"off\""), "{screen}");
    press(&mut app, "\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert!(text.contains("[rules]\n\"tx0/go:self-assignment\" = \"off\"\n"), "{text}");
    // The card of a rule lists its level and parameters; a number is typed and written.
    press(&mut app, "\x1b/go:long-file\r\r");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("max_lines") && screen.contains("1000"), "{screen}");
    press(&mut app, "j\r\x08\x08\x08\x08400\r");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("+ \"tx0/go:long-file\" = { max_lines = 400 }"), "{screen}");
    press(&mut app, "\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert!(text.contains("\"tx0/go:long-file\" = { max_lines = 400 }\n"), "{text}");
    // A limit of the gate, then back to its default with delete.
    press(&mut app, "\x1b\x1b\x1bjjj\rj\r0\r\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert!(text.ends_with("\n[gate]\nerrors = 0\n"), "{text}");
    snapshot("ui/settings-gate-132x36", &frame(&mut app, 132, 36));
    press(&mut app, "D\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert!(text.ends_with("\n[gate]\n"), "{text}");
    // A value that would not read is refused before anything is written.
    press(&mut app, "j\r-1\r");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("Not changed"), "{screen}");
    assert!(std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap().ends_with("\n[gate]\n"));
}

#[test]
fn findings_group_by_theme_pack_and_depth_and_packs_are_set_in_the_settings() {
    use super::model::Key;
    let tree = Tree::new("packs");
    let (mut app, _requests) = start(&tree, findings(), 2);
    // A tile for each theme; its number opens it.
    let screen = frame(&mut app, 132, 36);
    for name in
        ["Security", "Reliability", "Performance", "Maintainability", "Style", "Accessibility", "Frameworks"]
    {
        assert!(screen.contains(name), "no tile for {name}:\n{screen}");
    }
    snapshot("ui/overview-themes-100x30", &frame(&mut app, 100, 30));
    press(&mut app, ":group theme\r");
    assert_eq!(app.view().kind, Kind::Groups(Key::Theme));
    snapshot("ui/groups-theme-132x36", &frame(&mut app, 132, 36));
    press(&mut app, ":group pack\r");
    assert_eq!(app.view().kind, Kind::Groups(Key::Pack));
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/groups-pack-132x36", &screen);
    assert!(screen.contains("reliability/logic") || screen.contains("style/conventions"), "{screen}");
    press(&mut app, ":group depth\r");
    assert_eq!(app.view().kind, Kind::Groups(Key::Depth));
    let screen = frame(&mut app, 132, 36);
    snapshot("ui/groups-depth-132x36", &screen);
    assert!(screen.contains("fast"), "{screen}");
    // :pack opens a theme by pack, or a pack by rule; :depth the rules of one depth.
    press(&mut app, ":pack style\r");
    assert_eq!(app.view().scope.theme, super::model::theme_index("style"));
    press(&mut app, ":pack style/conventions\r");
    assert_eq!(app.view().kind, Kind::Groups(Key::Rule));
    assert_eq!(app.view().scope.pack, Some(super::model::pack_index("style/conventions")));
    press(&mut app, ":depth deep\r");
    assert_eq!(app.view().scope.depth, Some(tx0_config::Depth::Deep));
    assert!(frame(&mut app, 132, 36).contains("depth deep"));
    press(&mut app, ":pack nothing\r");
    assert!(frame(&mut app, 132, 36).contains("No pack nothing"));
    // The settings list every pack with its tier and depth, and write the table form.
    press(&mut app, ":settings packs\r");
    let screen = frame(&mut app, 132, 36);
    // No snapshot: the counts of rules in it change with every rule added.
    assert!(screen.contains("profile") && screen.contains("injection"), "{screen}");
    // Down to security (all): Enter opens the menu of tier and depth.
    press(&mut app, "jjj\r");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("Tier and depth of security/*"), "{screen}");
    press(&mut app, "6\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert!(text.ends_with("\n[packs]\n\"security/*\" = \"all\"\n"), "{text}");
    press(&mut app, "\rd\r");
    let text = std::fs::read_to_string(tree.0.join("tx0.toml")).unwrap();
    assert!(text.ends_with("\"security/*\" = { tier = \"all\", depth = \"deep\" }\n"), "{text}");
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("all / deep"), "{screen}");
}

#[test]
fn empty_states_say_what_to_do() {
    let tree = Tree::new("empty");
    let (mut app, _requests) = start(&tree, Vec::new(), 2);
    let screen = frame(&mut app, 100, 24);
    snapshot("ui/no-findings-100x24", &screen);
    assert!(screen.contains("tx0 is watching your files;"), "{screen}");
    let (mut app, _requests) = start(&tree, Vec::new(), 0);
    let screen = frame(&mut app, 100, 24);
    snapshot("ui/no-files-100x24", &screen);
    assert!(screen.contains("No files tx0 can check here."), "{screen}");
    assert!(screen.contains("Supported languages: C,"), "{screen}");
    let (mut app, _requests) = start(&tree, findings(), 2);
    press(&mut app, "LL");
    let screen = frame(&mut app, 100, 24);
    snapshot("ui/filtered-empty-100x24", &screen);
    assert!(screen.contains("No findings match the filters."), "{screen}");
    press(&mut app, "x");
    assert!(!frame(&mut app, 100, 24).contains("No findings match"));
}

#[test]
fn checking_shows_progress_and_findings_as_they_come() {
    let tree = Tree::new("parts");
    let (mut app, _requests) = app_for(&tree, Theme::new(true, ColorMode::TrueColor, true));
    app.apply(Update::Busy("checking"));
    let mut found = findings();
    let later = found.split_off(1);
    app.apply(Update::Part {
        findings: found.clone(),
        ids: vec!["40KHC6V09".into()],
        fresh: vec![false],
        done: 1,
        of: 2,
    });
    assert_eq!(app.model.items.len(), 1);
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("checking 1/2 files"), "{screen}");
    app.apply(Update::Part {
        findings: later.clone(),
        ids: vec!["CHST".into(), "B1MC".into()],
        fresh: vec![false, false],
        done: 2,
        of: 2,
    });
    assert_eq!(app.model.items.len(), 3);
    found.extend(later);
    let timing = Timing { millis: 4.4, files: 2, cached: 0 };
    let ids = vec!["40KHC6V09".to_owned(), "CHSTR2TCF".to_owned(), "B1MCM4JBQ".to_owned()];
    app.apply(Update::All {
        findings: found,
        ids,
        fresh: vec![false; 3],
        timing,
        files: 2,
        tier: Tier::Strict,
    });
    assert!(app.status.busy.is_none());
    assert!(app.flash_until.is_none(), "the end of the first check flashes nothing");
    assert_eq!(app.model.items[2].id, "B1MCM4JBQ", "the ids of the whole check replace those of the parts");
    // A later change flashes what is new and counts it for the session.
    let mut more = findings();
    more.push(finding("main.go", MAIN, "tx0/go:self-assignment", "_ = x", "new one", None));
    let ids = (0..4).map(|i| format!("ID{i}")).collect();
    app.apply(Update::All {
        findings: more,
        ids,
        fresh: vec![false; 4],
        timing,
        files: 2,
        tier: Tier::Strict,
    });
    assert!(app.flash_until.is_some());
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("+1 −0 this session"), "{screen}");
}

#[test]
fn while_busy_the_status_says_what_the_engine_does() {
    use std::sync::Arc;
    use tx0_check::{Phase, Progress};
    let tree = Tree::new("busy");
    let (mut app, _requests) = app_for(&tree, Theme::new(true, ColorMode::TrueColor, true));
    let counts = Arc::new(Progress::default());
    app.status.counts = Some(Arc::clone(&counts));
    app.apply(Update::Busy("checking"));
    assert!(frame(&mut app, 132, 36).contains("checking"));
    counts.set_phase(Phase::Scanning);
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("waiting for the index: scanning the tree, 0 files"), "{screen}");
    snapshot("ui/busy-scanning-132x36", &screen);
    counts.plan(24_000);
    counts.set_phase(Phase::Analysing);
    counts.add_total(4_096);
    counts.add_done(1_200, 0);
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("checking 1,200/24,000 files"), "the planned total, not the batch: {screen}");
    snapshot("ui/busy-analysing-132x36", &screen);
    // Once the rate can be told, the time left is said as well.
    let now = Instant::now();
    app.status.clock = crate::progress::Clock::default();
    app.status.clock.note(&counts, now.checked_sub(Duration::from_secs(3)).unwrap());
    counts.add_done(1_200, 0);
    app.status.clock.note(&counts, now.checked_sub(Duration::from_secs(1)).unwrap());
    counts.add_done(1_200, 0);
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("checking 3,600/24,000 files · about "), "{screen}");
    assert!(screen.contains(" s left"), "{screen}");
    counts.set_phase(Phase::CrossFile);
    counts.set_step_total(9_000);
    counts.add_step(3_000);
    assert!(frame(&mut app, 132, 36).contains("cross-file pass 3,000/9,000 files"));
    // A change that turns out to need no check ends the busy state.
    app.apply(Update::Idle);
    assert!(app.status.busy.is_none());
    assert!(!frame(&mut app, 132, 36).contains("cross-file pass"));
    // A save whose findings stay the same still shows that it was checked.
    let timing = Timing { millis: 12.0, files: 1, cached: 0 };
    app.apply(Update::Files {
        replaced: vec![("main.go".into(), Vec::new(), Vec::new(), Vec::new())],
        timing,
    });
    assert!(frame(&mut app, 132, 36).contains("Checked main.go again in 12 ms."));
    // The check of a file a fix just changed leaves the note of the fix.
    app.status.note = None;
    app.apply(Update::Note("Fixed S4RMETK52 in main.go.".into()));
    app.apply(Update::Files {
        replaced: vec![("main.go".into(), Vec::new(), Vec::new(), Vec::new())],
        timing,
    });
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("Fixed S4RMETK52 in main.go.") && !screen.contains("again in"), "{screen}");
}

#[test]
fn a_reread_configuration_with_an_error_is_reported() {
    let tree = Tree::new("config");
    let (mut app, _requests) = start(&tree, findings(), 2);
    app.apply(Update::Config(Some("unknown key `tiers` at line 1 of tx0.toml".into())));
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("tx0.toml has an error; the last good settings stay"), "{screen}");
    app.apply(Update::Config(None));
    let screen = frame(&mut app, 132, 36);
    assert!(screen.contains("tx0.toml reads again"), "{screen}");
}

#[test]
fn ascii_and_no_color_terminals() {
    let tree = Tree::new("ascii");
    let (mut app, _requests) = app_for(&tree, Theme::new(true, ColorMode::None, false));
    load(&mut app, findings(), 2);
    let screen = frame(&mut app, 100, 30);
    snapshot("ui/overview-ascii-100x30", &screen);
    assert!(!screen.contains('╭') && !screen.contains('●'), "{screen}");
}

#[test]
fn clicks_select_open_and_drag_the_divider() {
    let tree = Tree::new("mouse");
    let (mut app, _requests) = start(&tree, findings(), 2);
    let screen = frame(&mut app, 132, 36);
    // A click on a tile selects it, a second opens it.
    let at = find(&screen, "Style");
    click(&mut app, at);
    click(&mut app, at);
    assert_eq!(app.view().scope.theme, super::model::theme_index("style"));
    let screen = frame(&mut app, 132, 36);
    // A click on a hint does what it says.
    click(&mut app, find(&screen, "<esc>"));
    assert_eq!(app.view().kind, Kind::Overview);
    press(&mut app, "gl");
    let screen = frame(&mut app, 132, 36);
    let row = find(&screen, "p.go:7");
    click(&mut app, row);
    assert_eq!(app.view().list.selected, 1);
    let divider = app.hits.divider.unwrap();
    let drag = |kind, column| MouseEvent { kind, column, row: 10, modifiers: KeyModifiers::NONE };
    app.mouse(drag(MouseEventKind::Down(MouseButton::Left), divider));
    app.mouse(drag(MouseEventKind::Drag(MouseButton::Left), 80));
    app.mouse(drag(MouseEventKind::Up(MouseButton::Left), 80));
    assert!(app.split > 55, "{}", app.split);
}

/// A hundred thousand findings in five thousand files under a hundred rules: counting,
/// grouping, searching and drawing stay within a frame, also in the test profile.
#[test]
fn a_hundred_thousand_findings_stay_fast() {
    let tree = Tree::new("perf");
    let (mut app, _requests) = app_for(&tree, Theme::new(true, ColorMode::TrueColor, true));
    let rules: Vec<String> =
        crate::check::checker().catalog().rules().take(100).map(|r| r.id.clone()).collect();
    let mut findings = Vec::with_capacity(100_000);
    for i in 0..100_000usize {
        let path = format!("src/module{:02}/file{:04}.go", i % 50, i % 5000);
        findings.push(Finding {
            rule: rules[i % rules.len()].clone(),
            severity: [Severity::Error, Severity::Warning, Severity::Note][i % 3],
            path,
            span: Span::new(0, 1),
            message: format!("synthetic finding number {i}"),
            labels: Vec::new(),
            notes: Vec::new(),
            fix: None,
            identity: Fingerprint::of("perf", &i),
        });
    }
    tx0_diagnostics::sort_findings(&mut findings);
    let ids: Vec<String> = (0..findings.len()).map(|i| format!("{i:09}")).collect();
    let fresh = (0..findings.len()).map(|i| i % 10 == 0).collect();
    let timing = Timing { millis: 1.0, files: 2000, cached: 0 };
    let started = Instant::now();
    app.apply(Update::All { findings, ids, fresh, timing, files: 2000, tier: Tier::All });
    let load = started.elapsed();
    let mut worst = Duration::ZERO;
    for keys in ["jjk", "gl", "GjjggjjG", "/", "number 9"] {
        worst = worst.max(measure(&mut app, keys));
    }
    // The search goes on in slices; each slice ends in a frame.
    let mut slices = 0;
    while app.view().searching() {
        worst = worst.max(measure(&mut app, ""));
        slices += 1;
        assert!(slices < 1000);
    }
    for keys in ["\r\x1bgogu", "jjj\r", "jj\x1b\x1bgf", "dLLLd"] {
        worst = worst.max(measure(&mut app, keys));
    }
    let mut times = app.input_latency.clone();
    times.sort_by(f64::total_cmp);
    let at = |share: usize| times[(times.len() - 1) * share / 100];
    eprintln!(
        "100k findings: load {load:?}; key to frame median {:.1} ms, 95th percentile {:.1} ms, worst {worst:?} over {} frames; {slices} search slices",
        at(50),
        at(95),
        times.len()
    );
    // The test profile is not optimized much; a release build is several times faster.
    assert!(worst < Duration::from_millis(250), "worst key to frame {worst:?}");
    assert!(load < Duration::from_secs(5), "load {load:?}");
    assert!(app.view().len() > 0);
}

/// The longest time from a key to its frame for `keys`, or for one frame without a key.
fn measure(app: &mut App, keys: &str) -> Duration {
    let mut terminal = Terminal::new(TestBackend::new(160, 48)).unwrap();
    let mut worst = Duration::ZERO;
    let mut frame = |app: &mut App, key: Option<char>| {
        let start = Instant::now();
        if let Some(c) = key {
            press_one(app, c);
        }
        app.tick(Instant::now() + Duration::from_millis(8));
        terminal.draw(|f| super::draw::draw(app, f)).unwrap();
        let took = start.elapsed();
        app.input_latency.push(took.as_secs_f64() * 1000.0);
        took
    };
    if keys.is_empty() {
        return frame(app, None);
    }
    for c in keys.chars() {
        worst = worst.max(frame(app, Some(c)));
    }
    worst
}

fn press_one(app: &mut App, c: char) {
    let code = match c {
        '\r' => KeyCode::Enter,
        '\x1b' => KeyCode::Esc,
        c => KeyCode::Char(c),
    };
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

#[test]
fn two_escapes_read_together_are_two_escapes() {
    use crossterm::event::Event;
    let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    let alt_esc = Event::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::ALT));
    assert_eq!(super::escapes_apart(alt_esc), [Event::Key(esc), Event::Key(esc)]);
    let alt_x = Event::Key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::ALT));
    assert_eq!(super::escapes_apart(alt_x.clone()), [alt_x]);
}
