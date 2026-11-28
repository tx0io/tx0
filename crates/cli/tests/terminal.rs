//! The commands as a person sees them in a terminal: `tx0 check` with its line of progress,
//! and `tx0 watch` with its views and keys, driven through a pseudo-terminal and read by a
//! terminal emulator. Outside a terminal, and with `CI` set, the output must stay the plain
//! one, byte for byte.

#![cfg(unix)]

mod common;

use std::time::{Duration, Instant};

use common::Project;
use tx0_sys::pty::Pty;
use tx0_tui::Screen;

const COLS: u16 = 100;
const ROWS: u16 = 30;

struct Term {
    pty: Pty,
    screen: Screen,
    output: Vec<u8>,
}

impl Term {
    fn start(project: &Project, args: &[&str], env: &[(&str, &str)]) -> Self {
        let mut command = project.command();
        command
            .args(args)
            .env("TERM", "xterm-256color")
            .env_remove("NO_COLOR")
            .env_remove("CI")
            .env_remove("CLICOLOR_FORCE")
            .env("FORCE_HYPERLINK", "0")
            .env("EDITOR", "true");
        for (name, value) in env {
            command.env(name, value);
        }
        let pty = Pty::spawn(&mut command, COLS, ROWS).unwrap();
        Self { pty, screen: Screen::new(COLS, ROWS), output: Vec::new() }
    }

    fn pump(&mut self, timeout: Duration) {
        let bytes = self.pty.read(timeout).unwrap();
        self.screen.feed(&bytes);
        self.output.extend_from_slice(&bytes);
    }

    fn text(&self) -> String {
        self.screen.to_text()
    }

    fn raw(&self) -> String {
        String::from_utf8_lossy(&self.output).into_owned()
    }

    fn wait_for(&mut self, wanted: &[&str]) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let text = self.text();
            if wanted.iter().all(|w| text.contains(w)) {
                return;
            }
            assert!(Instant::now() < deadline, "the screen never showed {wanted:?}:\n{text}");
            self.pump(Duration::from_millis(100));
        }
    }

    fn press(&mut self, keys: &str) {
        self.pty.write(keys.as_bytes()).unwrap();
        self.pump(Duration::from_millis(150));
    }

    /// Reads until the program ends and returns whether it succeeded.
    fn finish(&mut self) -> bool {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            self.pump(Duration::from_millis(100));
            if let Some(status) = self.pty.try_wait().unwrap() {
                self.pump(Duration::from_millis(50));
                return status.success();
            }
            assert!(Instant::now() < deadline, "the program did not end:\n{}", self.text());
        }
    }
}

/// A tree with one finding that has a safe fix, and many clean files, so that a check takes
/// long enough for a line of progress.
fn project(clean: usize) -> Project {
    let project = Project::new();
    project.write("tx0.toml", "[rules]\n\"tx0/python:fstring-without-placeholders\" = \"warning\"\n");
    project.write("app/greet.py", "x = f\"hello\"\n");
    for i in 0..clean {
        project.write(&format!("lib/m{i:04}.py"), format!("def f{i}(a):\n    return a + {i}\n"));
    }
    project
}

#[test]
fn check_shows_progress_then_findings_under_their_file() {
    let project = project(400);
    let mut term = Term::start(&project, &["check"], &[("TX0_PROGRESS_DELAY", "0")]);
    let ok = term.finish();
    assert!(!ok, "the finding fails the gate");
    let raw = term.raw();
    assert!(raw.contains("checking"), "a line of progress was drawn: {raw:?}");
    // The line is cleared before the report, so it is not on the screen at the end.
    let text = term.text();
    assert!(!text.contains("checking"), "{text}");
    assert!(text.contains("app/greet.py\n"), "{text}");
    assert!(text.contains("tx0/python:"), "{text}");
    assert!(text.contains("▲ 1 warning  in 1 file"), "{text}");
    // The Python files and tx0.toml, which is checked for secrets.
    assert!(text.contains("402 files checked in"), "{text}");
    assert!(raw.contains("\x1b[1m"), "colors are on");
}

#[test]
fn check_on_a_terminal_follows_no_color_and_the_color_option() {
    let project = project(3);
    for (args, env) in [(vec!["check"], vec![("NO_COLOR", "1")]), (vec!["check", "--color", "never"], vec![])]
    {
        let mut term = Term::start(&project, &args, &env);
        term.finish();
        let raw = term.raw();
        assert!(!raw.contains("\x1b[1m") && !raw.contains("\x1b[3"), "{args:?} {env:?}: {raw:?}");
        assert!(term.text().contains("app/greet.py\n"), "{}", term.text());
    }
}

#[test]
fn check_in_ci_or_a_pipe_is_the_plain_report() {
    let project = project(3);
    // A first run fills the cache, so the runs compared all read from it.
    project.tx0(&["check"]);
    let piped = project.tx0(&["check"]);
    assert!(piped.stdout.starts_with("warning[") || piped.stdout.starts_with("note["), "{}", piped.stdout);
    for env in [("CI", "true"), ("TERM", "dumb")] {
        let mut term = Term::start(&project, &["check"], &[env, ("TX0_PROGRESS_DELAY", "0")]);
        term.finish();
        assert_eq!(term.raw().replace("\r\n", "\n"), piped.stdout, "{env:?}");
    }
    // Machine formats never change, also in a terminal.
    for format in ["json", "sarif", "agent"] {
        let piped = project.tx0(&["check", "--format", format]);
        let mut term = Term::start(&project, &["check", "--format", format], &[("TX0_PROGRESS_DELAY", "0")]);
        term.finish();
        assert_eq!(term.raw().replace("\r\n", "\n"), piped.stdout, "{format}");
    }
    // A forced color in a pipe gives the terminal layout, and only then.
    let forced = project.tx0(&["check", "--color", "always"]);
    assert!(forced.stdout.starts_with("\x1b[1mapp/greet.py"), "{:?}", forced.stdout);
}

#[test]
fn watch_logs_what_came_and_went_and_answers_keys() {
    let project = project(3);
    let mut term = Term::start(&project, &["watch"], &[]);
    term.wait_for(&["watching 5 files", "q quit", "app/greet.py:1:5"]);
    project.write("app/other.py", "y = f\"bye\"\n");
    term.wait_for(&["app/other.py  ", "+ ", "app/other.py:1:5"]);
    project.write("app/greet.py", "x = \"hello\"\n");
    term.wait_for(&["- ", "app/greet.py  "]);
    term.press("r");
    term.wait_for(&["whole tree"]);
    term.press("f");
    term.wait_for(&["applied 1 fix in 1 file"]);
    assert_eq!(project.read("app/other.py"), "y = \"bye\"\n");
    term.wait_for(&["✔ no findings"]);
    term.press("o");
    term.press("q");
    assert!(term.finish(), "{}", term.text());
}

#[test]
fn watch_live_shows_every_finding_on_its_own_screen() {
    let project = project(3);
    let mut term = Term::start(&project, &["watch", "--live"], &[]);
    term.wait_for(&["tx0 watch", "app/greet.py", "q quit", "watching 5 files"]);
    assert!(term.screen.alternate(), "the alternate screen is used");
    project.write("lib/new.py", "z = f\"new\"\n");
    term.wait_for(&["lib/new.py", "+ "]);
    term.press("c");
    term.press("q");
    assert!(term.finish());
    assert!(!term.screen.alternate(), "the alternate screen is left");
    assert!(term.screen.cursor_visible(), "the cursor is shown again");
}
