//! `tx0 ui` driven through a pseudo-terminal: keys go in, and the output is read by a
//! terminal emulator whose screen the tests look at, as a person would.

#![cfg(unix)]

mod common;

use std::time::{Duration, Instant};

use common::Project;
use tx0_sys::pty::Pty;
use tx0_tui::Screen;

const COLS: u16 = 132;
const ROWS: u16 = 36;

struct Ui {
    pty: Pty,
    screen: Screen,
    output: Vec<u8>,
}

impl Ui {
    fn start(project: &Project, args: &[&str]) -> Self {
        Self::start_with(project, args, &[])
    }

    fn start_with(project: &Project, args: &[&str], env: &[(&str, &str)]) -> Self {
        let mut command = project.command();
        command
            .arg("ui")
            .args(args)
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env_remove("NO_COLOR")
            .env_remove("TX0_UI_POLL");
        for (name, value) in env {
            command.env(name, value);
        }
        let pty = Pty::spawn(&mut command, COLS, ROWS).unwrap();
        Self { pty, screen: Screen::new(COLS, ROWS), output: Vec::new() }
    }

    /// Clicks the first place on the screen that shows `text`, as a terminal reports a
    /// press and a release of the left button.
    fn click(&mut self, text: &str) {
        self.wait_for(&[text]);
        let screen = self.text();
        let (column, row) = screen
            .lines()
            .enumerate()
            .find_map(|(y, line)| line.find(text).map(|at| (line[..at].chars().count() + 2, y + 1)))
            .expect("the text is on the screen");
        self.press(&format!("\x1b[<0;{column};{row}M\x1b[<0;{column};{row}m"));
    }

    fn pump(&mut self, timeout: Duration) {
        let bytes = self.pty.read(timeout).unwrap();
        self.screen.feed(&bytes);
        self.output.extend_from_slice(&bytes);
    }

    /// The last output, readable, for failure messages.
    fn tail(&self) -> String {
        let tail = &self.output[self.output.len().saturating_sub(600)..];
        String::from_utf8_lossy(tail).replace('\x1b', "␛")
    }

    fn text(&self) -> String {
        self.screen.to_text()
    }

    /// Waits until the screen shows all of `wanted`.
    fn wait_for(&mut self, wanted: &[&str]) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let text = self.text();
            if wanted.iter().all(|w| text.contains(w)) {
                return;
            }
            if Instant::now() >= deadline {
                self.keep("failed");
                panic!("the screen never showed {wanted:?}:\n{text}\n{}", self.tail());
            }
            self.pump(Duration::from_millis(100));
        }
    }

    /// Waits until the screen no longer shows `gone`.
    fn wait_without(&mut self, gone: &str) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while self.text().contains(gone) {
            assert!(Instant::now() < deadline, "the screen still shows {gone:?}:\n{}", self.text());
            self.pump(Duration::from_millis(100));
        }
    }

    /// Sends keys and gives the program a moment to draw.
    fn press(&mut self, keys: &str) {
        self.pty.write(keys.as_bytes()).unwrap();
        self.pump(Duration::from_millis(150));
    }

    /// Saves the screen as text when `TX0_UI_SCREENS` names a directory.
    fn keep(&self, name: &str) {
        if let Some(dir) = std::env::var_os("TX0_UI_SCREENS") {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(format!("{name}.txt")), self.text()).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(format!("{name}.raw")), &self.output).unwrap();
        }
    }

    fn quit(mut self) {
        self.pty.write(b"q").unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            self.pump(Duration::from_millis(100));
            if let Some(status) = self.pty.try_wait().unwrap() {
                self.pump(Duration::from_millis(50));
                assert!(status.success(), "tx0 ui ended with {status}:\n{}", self.text());
                break;
            }
            assert!(Instant::now() < deadline, "tx0 ui did not quit");
        }
        assert!(!self.screen.alternate(), "the alternate screen is left");
        assert!(self.screen.cursor_visible(), "the cursor is shown again");
        let tail =
            String::from_utf8_lossy(&self.output[self.output.len().saturating_sub(200)..]).into_owned();
        assert!(
            tail.contains("\x1b[?1000l") && tail.contains("\x1b[?2004l"),
            "mouse and paste are turned off: {tail:?}"
        );
    }
}

fn project() -> Project {
    let project = Project::new();
    project.write("tx0.toml", "tier = \"strict\"\n");
    project.write("main.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n");
    project.write(
        "p.go",
        "package p\n\nfunc f(x int, ok bool) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\tif ok == true {\n\t\treturn 1\n\t}\n\treturn x\n}\n",
    );
    project
}

#[test]
fn browsing_fixing_suppressing_and_following_changes() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["main.go", "p.go", "Checked "]);
    ui.wait_for(&["self-assignment", "is assigned to itself"]);
    ui.keep("start");

    // The help overlay comes and goes.
    ui.press("?");
    ui.wait_for(&["All keys", "apply the fix"]);
    ui.keep("help");
    ui.press("\x1b");
    ui.wait_without("apply the fix");

    // Searching narrows the rows to p.go; its first finding has a safe fix.
    ui.press("/p.go");
    ui.wait_without("main.go");
    ui.press("\r\t");
    ui.wait_for(&["redundant-break"]);
    ui.press("2");
    ui.wait_for(&["Fix: safe"]);
    ui.keep("fix");
    ui.press("f");
    let deadline = Instant::now() + Duration::from_secs(30);
    while project.read("p.go").contains("break") {
        assert!(Instant::now() < deadline, "the fix was not applied:\n{}", ui.text());
        ui.pump(Duration::from_millis(100));
    }
    ui.wait_without("redundant-break");

    // The unsafe fix asks first.
    ui.wait_for(&["== true"]);
    ui.press("f");
    ui.wait_for(&["Apply the fix to p.go?"]);
    ui.keep("confirm");
    ui.press("y");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !project.read("p.go").contains("if ok {") {
        assert!(Instant::now() < deadline, "the unsafe fix was not applied:\n{}", ui.text());
        ui.pump(Duration::from_millis(100));
    }

    // Back to all files, then suppress the finding in main.go with a reason.
    ui.press("\x1b\x1b\x1b");
    ui.wait_for(&["main.go"]);
    ui.press("gls");
    ui.wait_for(&["Why is this finding fine here?"]);
    ui.press("intended for the test\r");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !project
        .read("main.go")
        .contains("tx0: ignore[tx0/go:self-assignment] reason=\"intended for the test\"")
    {
        assert!(Instant::now() < deadline, "no suppression was written:\n{}", ui.text());
        ui.pump(Duration::from_millis(100));
    }
    ui.wait_for(&["Suppressed"]);

    // A new file with a finding shows up without asking.
    project.write("added.go", "package main\n\nfunc g() {\n\ty := 2\n\ty = y\n\t_ = y\n}\n");
    ui.wait_for(&["added.go"]);
    ui.keep("live");
    ui.quit();
}

#[test]
fn groups_filters_and_mouse() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["main.go", "p.go", "Checked "]);
    ui.press("o");
    ui.wait_for(&["Rules", "go:self-assignment"]);
    ui.keep("rules");
    ui.press("L");
    ui.wait_for(&["Level: warnings and errors"]);
    ui.press("L");
    ui.press("L");
    ui.press("ooooo");
    ui.wait_for(&["Files"]);
    // A click on the second row selects it.
    let text = ui.text();
    let row = text.lines().position(|l| l.contains("p.go") && l.starts_with('│')).expect("p.go is listed");
    let column = text.lines().nth(row).unwrap().find("p.go").unwrap();
    ui.press(&format!("\x1b[<0;{};{}M\x1b[<0;{};{}m", column + 1, row + 1, column + 1, row + 1));
    ui.wait_for(&["p.go, line"]);
    // A smaller window draws again.
    ui.pty.resize(90, 30).unwrap();
    ui.screen.resize(90, 30);
    ui.pump(Duration::from_millis(300));
    ui.wait_for(&["Files", "Findings"]);
    ui.keep("narrow");
    ui.quit();
}

#[test]
fn help_and_errors_without_a_terminal() {
    let project = project();
    let run = project.tx0(&["ui", "--help"]);
    assert_eq!(run.code, Some(0));
    assert!(run.stdout.starts_with("usage: tx0 ui"), "{}", run.stdout);
    assert!(run.stdout.contains("suppress"), "{}", run.stdout);
    let run = project.tx0(&["ui"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(run.stderr.contains("needs a terminal"), "{}", run.stderr);
}

#[test]
fn first_run_hint_palette_chips_and_buttons() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["Welcome to tx0 ui", "press the key in brackets", "Checked "]);
    ui.keep("first-run");
    ui.press("\r");
    ui.wait_without("Welcome to tx0 ui");
    ui.wait_for(&["[s] Suppress…", "[:] All actions", "watching for changes"]);

    // The palette lists every action with its key and finds them by name.
    ui.press(":");
    ui.wait_for(&["All actions", "Suppress this finding, with a reason", "[s]"]);
    ui.keep("palette");
    ui.press("group rule");
    ui.wait_for(&["Group by rule"]);
    ui.press("\r");
    ui.wait_for(&["Rules", "Rules that found something"]);

    // A chip opens its menu; a choice there filters, and the empty state says so.
    ui.click("[L] Level: all ▾");
    ui.wait_for(&["Show findings of level", "Show errors only"]);
    ui.keep("menu");
    ui.click("Show errors only");
    ui.wait_for(&["No findings match the", "[x] Clear filters"]);
    ui.keep("filtered");
    ui.click("[x] Clear filters");
    ui.wait_without("No findings match the");

    // The button of a safe fix applies it.
    ui.press("ooooo");
    ui.wait_for(&["Files with findings"]);
    ui.press("/p.go\r\t");
    ui.wait_for(&["[f] Apply fix (safe)"]);
    ui.keep("buttons");
    ui.click("[f] Apply fix (safe)");
    let deadline = Instant::now() + Duration::from_secs(30);
    while project.read("p.go").contains("break") {
        assert!(Instant::now() < deadline, "the fix was not applied:\n{}", ui.text());
        ui.pump(Duration::from_millis(100));
    }
    ui.wait_for(&["Fixed "]);
    ui.quit();

    // The hint was read: it does not come again.
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["Checked ", "[:] All actions"]);
    assert!(!ui.text().contains("Welcome to tx0 ui"), "{}", ui.text());
    ui.quit();
}

#[test]
fn tx0_toml_and_the_baseline_are_read_again() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["3 findings in 2 files", "watching for changes"]);
    ui.press("\r");
    // Turning a rule off in tx0.toml takes its findings away at once.
    project.write("tx0.toml", "tier = \"strict\"\n\n[rules]\n\"tx0/go:self-assignment\" = \"off\"\n");
    ui.wait_for(&["2 findings in 1 file"]);
    // A tx0.toml with an error is reported, and the last good settings stay.
    project.write("tx0.toml", "tier = \"stricter\"\n");
    ui.wait_for(&["tx0.toml has an error"]);
    ui.keep("config-error");
    assert!(ui.text().contains("2 findings in 1 file"), "{}", ui.text());
    // r reads it again too, here after a change the watcher may not have reported yet.
    project.write("tx0.toml", "tier = \"strict\"\n");
    ui.press("r");
    ui.wait_for(&["3 findings in 2 files"]);
    ui.quit();

    // A finding is new until a baseline that has it is written.
    project.tx0(&["check", "--delta"]);
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["3 findings in 2 files", "watching for changes"]);
    project.write("added.go", "package main\n\nfunc g() {\n\ty := 2\n\ty = y\n\t_ = y\n}\n");
    ui.wait_for(&["4 findings in 3 files", "1 new"]);
    project.tx0(&["baseline"]);
    ui.wait_without("1 new");
    ui.quit();
}

#[test]
fn without_watching_the_files_are_polled_and_it_says_so() {
    let project = project();
    let mut ui = Ui::start_with(&project, &[], &[("TX0_UI_POLL", "1")]);
    ui.wait_for(&["looking for changes every 2 s", "File watching is not available"]);
    ui.press("\r");
    ui.keep("polling");
    project.write("added.go", "package main\n\nfunc g() {\n\ty := 2\n\ty = y\n\t_ = y\n}\n");
    ui.wait_for(&["added.go"]);
    ui.quit();
}

#[test]
fn empty_states_say_what_to_do() {
    let project = Project::new();
    project.write("README.md", "# nothing to check\n");
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["No files tx0 can check here.", "Supported languages: C,"]);
    ui.press("\r");
    ui.keep("no-files");
    ui.quit();

    let project = Project::new();
    project.write("main.go", "package main\n\nfunc main() {}\n");
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["No findings.", "tx0 is watching your files;"]);
    ui.press("\r");
    ui.keep("no-findings");
    ui.quit();
}
