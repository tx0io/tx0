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

    /// Waits until the screen is `done`.
    fn wait_until(&mut self, what: &str, done: impl Fn(&str) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(&self.text()) {
            assert!(Instant::now() < deadline, "the screen never showed {what}:\n{}", self.text());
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
    project.write("tx0.toml", format!("# Settings of the test project.\n{}", common::ALL_TIER));
    project.write("main.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n");
    project.write(
        "p.go",
        "package p\n\nfunc f(x int, ok bool) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\tif ok == true {\n\t\treturn 1\n\t}\n\treturn x\n}\n",
    );
    project
}

/// Waits until `path` in the project passes `done`.
fn wait_file(ui: &mut Ui, project: &Project, path: &str, what: &str, done: impl Fn(&str) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !done(&project.read(path)) {
        assert!(Instant::now() < deadline, "{what}:\n{}\n{}", project.read(path), ui.text());
        ui.pump(Duration::from_millis(100));
    }
}

/// Does `act` until `path` is `done`, giving each try 10 seconds and all of them two
/// minutes. Under load a key can reach the program while a check started by an earlier
/// change redraws the list or turns the change down because the file moved on; the next
/// try starts again from the finding's file.
fn act_until_file(
    ui: &mut Ui,
    project: &Project,
    path: &str,
    what: &str,
    mut act: impl FnMut(&mut Ui, bool),
    done: impl Fn(&str) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut again = false;
    loop {
        act(ui, again);
        let tried = Instant::now() + Duration::from_secs(10);
        while Instant::now() < tried {
            if done(&project.read(path)) {
                return;
            }
            ui.pump(Duration::from_millis(100));
        }
        assert!(Instant::now() < deadline, "{what}:\n{}\n{}", project.read(path), ui.text());
        again = true;
    }
}

#[test]
fn first_run_overview_drilling_down_and_filtering() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["Welcome to tx0 ui", "Checked "]);
    ui.keep("first-run");
    ui.press("\r");
    ui.wait_without("Welcome to tx0 ui");
    ui.wait_for(&["Security", "Reliability", "Maintainability", "Top rules", "3 findings in 2 files"]);
    ui.keep("overview");

    // The help comes and goes.
    ui.press("?");
    ui.wait_for(&["All keys", "apply the fix"]);
    ui.press("\x1b");
    ui.wait_without("All keys");

    // Style, then the rules of its one pack, then a finding in its code.
    ui.press("5");
    ui.wait_for(&["style/conventions rules", "go:redundant-break", "Overview › style/conventions"]);
    ui.keep("area");
    ui.press("\r");
    ui.wait_for(&["Code", "this `break` is redundant"]);
    ui.press("\r");
    // The fix of a rule outside tier default may change behaviour.
    ui.wait_for(&["1 of 2 in the file", "fix (may change behaviour): remove the `break`"]);
    ui.keep("detail");
    ui.press("n");
    ui.wait_for(&["2 of 2 in the file"]);
    // Each Esc on its own, after the screen of the one before: two read at once are
    // Alt-Esc, and output such as the status line can end `press` before the key was read.
    ui.press("\x1b");
    ui.wait_without("2 of 2 in the file");
    ui.press("\x1b");
    ui.wait_for(&["Overview › style/conventions"]);
    ui.wait_without("this `break` is redundant");
    ui.press("\x1b");
    ui.wait_for(&["Top rules"]);

    // All files, filtered as you type.
    ui.press("gf");
    ui.wait_for(&["Files", "main.go", "p.go"]);
    ui.press("/p.g");
    ui.wait_without("main.go");
    ui.keep("filter");
    ui.press("\x1b");
    ui.wait_for(&["main.go"]);

    // Commands complete with tab.
    ui.press(":ru\t");
    ui.wait_for(&["go:self-assignment"]);
    ui.press("self\t\r");
    ui.wait_for(&["`x` is assigned to itself", "main.go"]);
    ui.quit();

    // The popup was read: it does not come again.
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["Checked ", "Top rules"]);
    assert!(!ui.text().contains("Welcome to tx0 ui"), "{}", ui.text());
    ui.quit();
}

#[test]
fn fixing_suppressing_and_following_changes() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["Welcome to tx0 ui", "Checked "]);
    ui.press("\r");

    // The safe fix applies at once: only rules of tier default have safe fixes.
    ui.press(":file main.go\r");
    ui.wait_for(&["`x` is assigned to itself"]);
    let fixed = |ui: &mut Ui, again: bool| {
        if again {
            ui.press("\x1b");
            ui.press(":file main.go\r");
        }
        ui.press("f");
    };
    act_until_file(&mut ui, &project, "main.go", "the fix was not applied", fixed, |text| {
        !text.contains("x = x")
    });
    // The note goes after a few seconds; the count of the session stays.
    ui.wait_until("the fix in the status", |text| {
        text.contains("Fixed ") || text.contains("−1 this session")
    });

    // The unsafe fix asks first and shows the diff.
    let confirmed = |ui: &mut Ui, again: bool| {
        if again {
            ui.press("\x1b");
        }
        ui.press(":file p.go\r");
        ui.wait_for(&["redundant-break"]);
        ui.press("f");
        ui.wait_for(&["Apply the fix to p.go?", "break"]);
        ui.keep("confirm");
        ui.press("y");
    };
    act_until_file(&mut ui, &project, "p.go", "the unsafe fix was not applied", confirmed, |text| {
        !text.contains("break")
    });

    // Suppress the other finding in p.go with a reason.
    let suppressed = |ui: &mut Ui, again: bool| {
        if again {
            ui.press("\x1b");
        }
        ui.press(":file p.go\r");
        ui.wait_for(&["bool-literal-comparison"]);
        ui.press("s");
        ui.wait_for(&["Why is this finding fine here?"]);
        ui.press("intended for the test\r");
    };
    act_until_file(&mut ui, &project, "p.go", "no suppression was written", suppressed, |text| {
        text.contains("tx0: ignore[tx0/go:bool-literal-comparison] reason=\"intended for the test\"")
    });
    ui.wait_until("the suppression on the screen", |text| {
        text.contains("Suppressed") || !text.contains("bool-literal-comparison")
    });

    // A new file with a finding shows up without asking.
    ui.press("go");
    project.write("added.go", "package main\n\nfunc g() {\n\ty := 2\n\ty = y\n\t_ = y\n}\n");
    ui.wait_for(&["added.go", "+1"]);
    ui.keep("live");
    ui.quit();
}

#[test]
fn quick_actions_and_settings_write_tx0_toml() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["Welcome to tx0 ui", "Checked "]);
    ui.press("\r");
    ui.wait_for(&["3 findings in 2 files"]);

    // Turn the rule off for main.go from the finding; the diff shows first.
    ui.press(":file main.go\r");
    ui.wait_for(&["`x` is assigned to itself"]);
    ui.press("a");
    ui.wait_for(&["Turn go:self-assignment off in main.go"]);
    ui.press("o");
    ui.wait_for(&["Change tx0.toml?", "paths = [\"main.go\"]"]);
    ui.keep("config-diff");
    ui.press("\r");
    wait_file(&mut ui, &project, "tx0.toml", "the override was not written", |text| {
        text == format!(
            "# Settings of the test project.\n{}\n[[overrides]]\npaths = [\"main.go\"]\nrules = {{ \"tx0/go:self-assignment\" = \"off\" }}\n",
            common::ALL_TIER
        )
    });
    ui.wait_for(&["2 findings in 1 file"]);

    // The settings change the tier; the comment stays.
    ui.press(",");
    ui.wait_for(&["General", "tier", "tx0.toml:2"]);
    ui.keep("settings");
    ui.press("\r\r");
    ui.wait_for(&["recommended"]);
    ui.press("1\r");
    wait_file(&mut ui, &project, "tx0.toml", "the tier was not written", |text| {
        text.starts_with("# Settings of the test project.\ntier = \"default\"\n")
    });
    // At tier default, the style rules are off.
    ui.wait_for(&["0 findings"]);
    ui.quit();
}

#[test]
fn mouse_resize_and_groups() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["Welcome to tx0 ui", "Checked "]);
    ui.press("\r");
    ui.wait_for(&["Top rules"]);
    // A click on a tile and another open the area.
    ui.click("Style");
    ui.click("Style");
    ui.wait_for(&["style/conventions rules"]);
    // o groups the list differently.
    ui.press("o");
    ui.wait_for(&["Grouped by file"]);
    // A click on a crumb goes back.
    ui.click("Overview");
    ui.wait_for(&["Top rules"]);
    ui.press("gl");
    ui.wait_for(&["Findings"]);
    ui.click("p.go:7");
    ui.wait_for(&["Code ─ p.go:7"]);
    // A smaller window draws again.
    ui.pty.resize(90, 30).unwrap();
    ui.screen.resize(90, 30);
    ui.pump(Duration::from_millis(300));
    ui.wait_for(&["Findings", "Code"]);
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
fn tx0_toml_and_the_baseline_are_read_again() {
    let project = project();
    let mut ui = Ui::start(&project, &[]);
    ui.wait_for(&["3 findings in 2 files", "watching for changes"]);
    ui.press("\r");
    // Turning a rule off in tx0.toml takes its findings away at once.
    project.write("tx0.toml", format!("{}\"tx0/go:self-assignment\" = \"off\"\n", common::ALL_TIER));
    ui.wait_for(&["2 findings in 1 file"]);
    // A tx0.toml with an error is reported, and the last good settings stay.
    project.write("tx0.toml", "tier = \"stricter\"\n");
    ui.wait_for(&["tx0.toml has an error"]);
    ui.keep("config-error");
    assert!(ui.text().contains("2 findings in 1 file"), "{}", ui.text());
    // r reads it again too, here after a change the watcher may not have reported yet.
    project.write("tx0.toml", common::ALL_TIER);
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
    ui.wait_for(&["looking for changes every 2 s"]);
    ui.press("\r");
    ui.keep("polling");
    project.write("added.go", "package main\n\nfunc g() {\n\ty := 2\n\ty = y\n\t_ = y\n}\n");
    ui.wait_for(&["added.go"]);
    ui.quit();
}

#[test]
fn empty_states_say_what_to_do() {
    let project = Project::new();
    // Every text file is checked for secrets, so the one file here is an image.
    project.write("logo.png", "not really an image\n");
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

/// Frame times and the time from a key to its frame on a large tree, for a release build:
///
/// ```text
/// TX0_UI_BENCH_TREE=dir TX0_UI_BENCH_CACHE=dir cargo test --release --test ui -- --ignored large_tree
/// ```
///
/// It checks the tree at tier `all`, moves through the views, types filters and prints what
/// `--timings` reports when the interface ends.
#[test]
#[ignore = "needs a large tree in TX0_UI_BENCH_TREE and a release build"]
fn large_tree_latency() {
    let (Some(tree), Some(cache)) =
        (std::env::var_os("TX0_UI_BENCH_TREE"), std::env::var_os("TX0_UI_BENCH_CACHE"))
    else {
        eprintln!("TX0_UI_BENCH_TREE and TX0_UI_BENCH_CACHE are not set");
        return;
    };
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_tx0"));
    command
        .args(["--timings", "ui", "--tier", "all"])
        .current_dir(&tree)
        .env("TX0_CACHE", &cache)
        .env("TX0_NO_UPDATE_CHECK", "1")
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor")
        .env_remove("NO_COLOR");
    let pty = Pty::spawn(&mut command, 160, 48).unwrap();
    let mut ui = Ui { pty, screen: Screen::new(160, 48), output: Vec::new() };
    let deadline = Instant::now() + Duration::from_mins(30);
    while !ui.text().contains("Checked ") {
        assert!(Instant::now() < deadline, "the check did not end:\n{}", ui.text());
        ui.pump(Duration::from_millis(500));
    }
    ui.press("\r");
    ui.keep("large-overview");
    let slow = |ui: &mut Ui, keys: &str| {
        for c in keys.chars() {
            ui.press(&c.to_string());
        }
    };
    slow(&mut ui, "jjjjjjjjjj\tjjjjjjjjjj");
    slow(&mut ui, "1\r");
    ui.keep("large-rule");
    slow(&mut ui, "jjjj\x1b");
    ui.press("\x1b");
    slow(&mut ui, "gl");
    ui.wait_for(&["Findings"]);
    ui.keep("large-findings");
    slow(&mut ui, "jjjjjjjjjjjjjjjjjjjjGggjjjj");
    slow(&mut ui, "\x04\x04\x04\x04\x15\x15");
    slow(&mut ui, "/drivers net");
    let deadline = Instant::now() + Duration::from_secs(60);
    while ui.text().contains("searching") {
        assert!(Instant::now() < deadline, "the search did not end");
        ui.pump(Duration::from_millis(100));
    }
    ui.keep("large-filter");
    slow(&mut ui, "\rjjjj\r");
    ui.keep("large-detail");
    slow(&mut ui, "nnnnNN");
    ui.press("\x1b");
    ui.press("\x1b");
    slow(&mut ui, "gfjjjjjjjjjj/usb");
    ui.press("\x1b");
    slow(&mut ui, "gujjj\r");
    ui.press("\x1b");
    slow(&mut ui, "gogsgrgmgp");
    slow(&mut ui, "ddLLLFF");
    ui.pty.write(b"q").unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while ui.pty.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "tx0 ui did not quit");
        ui.pump(Duration::from_millis(100));
    }
    ui.pump(Duration::from_millis(200));
    let text = ui.text();
    let wanted = ["frames:", "input to frame:", "slowest", "updates", "findings:", "peak memory"];
    let report: Vec<&str> = text.lines().filter(|l| wanted.iter().any(|p| l.starts_with(p))).collect();
    eprintln!("{}", report.join("\n"));
    assert!(report.iter().any(|l| l.starts_with("input to frame:")), "{text}");
}
