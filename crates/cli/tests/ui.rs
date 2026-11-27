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
        let mut command = project.command();
        command
            .arg("ui")
            .args(args)
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env_remove("NO_COLOR");
        let pty = Pty::spawn(&mut command, COLS, ROWS).unwrap();
        Self { pty, screen: Screen::new(COLS, ROWS), output: Vec::new() }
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
    ui.wait_for(&["main.go", "p.go", "check "]);
    ui.wait_for(&["self-assignment", "is assigned to itself"]);
    ui.keep("start");

    // The help overlay comes and goes.
    ui.press("?");
    ui.wait_for(&["Keys", "apply the fix"]);
    ui.keep("help");
    ui.press("\x1b");
    ui.wait_without("apply the fix");

    // Searching narrows the rows to p.go; its first finding has a safe fix.
    ui.press("/p.go");
    ui.wait_without("main.go");
    ui.press("\r\t");
    ui.wait_for(&["redundant-break"]);
    ui.press("2");
    ui.wait_for(&["Fix · safe"]);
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
    ui.wait_for(&["apply an unsafe fix?"]);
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
    ui.wait_for(&["reason for the suppression"]);
    ui.press("intended for the test\r");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !project
        .read("main.go")
        .contains("tx0: ignore[tx0/go:self-assignment] reason=\"intended for the test\"")
    {
        assert!(Instant::now() < deadline, "no suppression was written:\n{}", ui.text());
        ui.pump(Duration::from_millis(100));
    }
    ui.wait_for(&["suppressed"]);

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
    ui.wait_for(&["main.go", "p.go", "check "]);
    ui.press("o");
    ui.wait_for(&["Rules", "go:self-assignment"]);
    ui.keep("rules");
    ui.press("L");
    ui.wait_for(&["warning and above"]);
    ui.press("L");
    ui.press("L");
    ui.press("ooooo");
    ui.wait_for(&["Files"]);
    // A click on the second row selects it.
    let text = ui.text();
    let row = text.lines().position(|l| l.contains("p.go") && l.starts_with('│')).expect("p.go is listed");
    let column = text.lines().nth(row).unwrap().find("p.go").unwrap();
    ui.press(&format!("\x1b[<0;{};{}M\x1b[<0;{};{}m", column + 1, row + 1, column + 1, row + 1));
    ui.wait_for(&["p.go:"]);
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
