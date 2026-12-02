//! The commands as a person sees them in a terminal: `tx0 check` with its line of progress,
//! and `tx0 watch` with its views and keys, driven through a pseudo-terminal and read by a
//! terminal emulator. Outside a terminal, and with `CI` set, the output must stay the plain
//! one, byte for byte.

#![cfg(unix)]

mod common;

use std::time::{Duration, Instant};

use common::{Project, Run};
use tx0_sys::pty::Pty;
use tx0_tui::Screen;

const COLS: u16 = 100;
const ROWS: u16 = 30;

/// The variables CI services set, any of which turns the notice of a newer version off.
const CI_VARIABLES: [&str; 14] = [
    "CI",
    "CONTINUOUS_INTEGRATION",
    "BUILD_NUMBER",
    "RUN_ID",
    "GITHUB_ACTIONS",
    "GITLAB_CI",
    "BUILDKITE",
    "CIRCLECI",
    "TRAVIS",
    "JENKINS_URL",
    "TF_BUILD",
    "TEAMCITY_VERSION",
    "BITBUCKET_BUILD_NUMBER",
    "CODEBUILD_BUILD_ID",
];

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
            .env("EDITOR", "true")
            // No request for the latest version leaves a test; the test of the notice
            // turns this off.
            .env("TX0_NO_UPDATE_CHECK", "1");
        // Nothing from the CI the tests may run in: a person's terminal, where the notice
        // of a newer version shows.
        for name in CI_VARIABLES {
            command.env_remove(name);
        }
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
        let mut term = Term::start(&project, &["check"], &[env]);
        term.finish();
        assert_eq!(term.raw().replace("\r\n", "\n"), piped.stdout, "{env:?}");
        // Progress there, shown at once here, is plain lines of their own before the report.
        let mut term = Term::start(&project, &["check"], &[env, ("TX0_PROGRESS_DELAY", "0")]);
        term.finish();
        let raw = term.raw().replace("\r\n", "\n");
        assert!(!raw.contains('\x1b') && raw.starts_with("tx0: checking"), "{env:?}: {raw:?}");
        let report: String = raw.split_inclusive('\n').filter(|line| !line.starts_with("tx0: ")).collect();
        assert_eq!(report, piped.stdout, "{env:?}");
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

/// The arguments and environment of one run.
type Case<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)]);

/// A cache that knows of a newer version, from a request made a moment ago, so no request
/// is made.
fn knows_of_a_newer_version(project: &Project) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::create_dir_all(project.cache()).unwrap();
    std::fs::write(project.cache().join("update-check"), format!("checked {now}\nlatest 999.0.0\n")).unwrap();
}

#[test]
fn check_on_a_terminal_ends_with_a_newer_version_from_the_cache() {
    let project = project(3);
    knows_of_a_newer_version(&project);
    let on = [("TX0_NO_UPDATE_CHECK", "")];
    let mut term = Term::start(&project, &["check"], &on);
    term.finish();
    let notice = format!("tx0 999.0.0 is available (you have {}). Update: ", env!("CARGO_PKG_VERSION"));
    assert!(term.text().contains(&notice), "{}", term.text());
    assert!(term.text().contains("app/greet.py\n"), "{}", term.text());
    // Not in a machine format, with the switches, in CI, or in a pipe.
    let quiet: [Case<'_>; 6] = [
        (&["check", "--format", "json"], &on),
        (&["check", "--format", "agent"], &on),
        (&["check"], &[("TX0_NO_UPDATE_CHECK", "1")]),
        (&["check"], &[("TX0_NO_UPDATE_CHECK", ""), ("DO_NOT_TRACK", "1")]),
        (&["check"], &[("TX0_NO_UPDATE_CHECK", ""), ("CI", "true")]),
        (&["check"], &[("TX0_NO_UPDATE_CHECK", ""), ("GITHUB_ACTIONS", "true")]),
    ];
    for (args, env) in quiet {
        let mut term = Term::start(&project, args, env);
        term.finish();
        assert!(!term.raw().contains("is available"), "{args:?} {env:?}: {}", term.raw());
    }
    let piped =
        project.command().args(["check"]).env("TX0_NO_UPDATE_CHECK", "").env_remove("CI").output().unwrap();
    assert!(!String::from_utf8_lossy(&piped.stderr).contains("is available"));
    // Nor with `update_check = false` in tx0.toml.
    project.write(
        "tx0.toml",
        "update_check = false\n[rules]\n\"tx0/python:fstring-without-placeholders\" = \"warning\"\n",
    );
    let mut term = Term::start(&project, &["check"], &on);
    term.finish();
    assert!(!term.raw().contains("is available"), "{}", term.raw());
    assert!(term.text().contains("app/greet.py\n"), "the key is known: {}", term.text());
}

#[test]
fn watch_logs_what_came_and_went_and_answers_keys() {
    let project = project(3);
    let mut term = Term::start(&project, &["watch"], &[]);
    term.wait_for(&["watching 5 files", "q quit", "app/greet.py:1:5"]);
    // `f` applies safe fixes, which only rules of tier default have: an invalid escape.
    project.write("app/other.py", "y = \"\\d\"\n");
    term.wait_for(&["app/other.py  ", "+ ", "app/other.py:1:"]);
    project.write("app/greet.py", "x = \"hello\"\n");
    term.wait_for(&["- ", "app/greet.py  "]);
    term.press("r");
    term.wait_for(&["whole tree"]);
    term.press("f");
    term.wait_for(&["applied 1 fix in 1 file"]);
    assert_eq!(project.read("app/other.py"), "y = \"\\\\d\"\n");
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

#[test]
fn check_never_goes_quiet_on_a_terminal() {
    // Large enough that the check takes several frames.
    let project = project(6_000);
    let mut term = Term::start(&project, &["check", "--no-cache"], &[("TX0_PROGRESS_DELAY", "0")]);
    let started = Instant::now();
    let (mut first, mut last, mut longest) = (None, Instant::now(), Duration::ZERO);
    loop {
        let bytes = term.pty.read(Duration::from_millis(20)).unwrap();
        if !bytes.is_empty() {
            let now = Instant::now();
            first.get_or_insert(now - started);
            longest = longest.max(now - last);
            last = now;
            term.screen.feed(&bytes);
            term.output.extend_from_slice(&bytes);
        }
        if term.pty.try_wait().unwrap().is_some() {
            term.pump(Duration::from_millis(50));
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(120), "the check did not end");
    }
    let raw = term.raw();
    // Frames come every 80 ms; a busy machine may delay one, never by seconds.
    assert!(longest < Duration::from_secs(2), "{longest:?} without output: {raw:?}");
    assert!(first.is_some_and(|f| f < Duration::from_secs(2)), "{first:?}");
    // What the phases say is tested with the frames; a check here may end within a frame.
    assert!(raw.contains("checking"), "{raw:?}");
    // The Python files and tx0.toml, which is checked for secrets.
    assert!(term.text().contains("6 002 files checked in"), "{}", term.text());
}

#[test]
fn outside_a_terminal_progress_is_a_plain_line_or_nothing() {
    let project = project(3);
    // A first run fills the cache, so the runs compared all read from it.
    project.tx0(&["check"]);
    let quiet = project.tx0(&["check"]);
    // Shortened from seconds to nothing, so that every run shows its plain line.
    let run = |args: &[&str]| -> Run {
        project.command().args(args).env("TX0_PROGRESS_DELAY", "0").output().unwrap().into()
    };
    let plain = run(&["check"]);
    assert_eq!(plain.stdout, quiet.stdout, "the report does not change");
    assert!(plain.stderr.starts_with("tx0: "), "{:?}", plain.stderr);
    assert!(!plain.stderr.contains('\x1b') && !plain.stderr.contains('\r'), "{:?}", plain.stderr);
    for format in ["json", "sarif", "agent"] {
        let machine = run(&["check", "--format", format]);
        assert_eq!(machine.stdout, project.tx0(&["check", "--format", format]).stdout, "{format}");
    }
    assert_eq!(run(&["check", "--quiet"]).stderr, "", "--quiet shows nothing");
    assert_eq!(run(&["check", "-q"]).stderr, "");
    // The hook of a coding agent prints its findings and nothing else.
    let hook = run(&["hook", "app/greet.py"]);
    assert!(!hook.stderr.starts_with("tx0: ") && !hook.stderr.contains("checking,"), "{:?}", hook.stderr);
}

#[test]
fn watch_says_what_it_does_from_the_start() {
    let project = project(2_000);
    let mut term = Term::start(&project, &["watch"], &[]);
    // Something is on the screen at once, and it says what happens.
    let started = Instant::now();
    while term.text().trim().is_empty() {
        assert!(started.elapsed() < Duration::from_secs(5), "nothing on the screen");
        term.pump(Duration::from_millis(20));
    }
    let shown = term.text();
    let doing = ["reading the tree", "waiting for the index", "checking", "cross-file pass", "watching"];
    assert!(doing.iter().any(|d| shown.contains(d)), "{shown}");
    term.wait_for(&["watching 2 002 files"]);
    term.press("q");
    assert!(term.finish());
}

/// `tx0 fix` on a terminal: the diff in color with `--diff`, a check mark per file, what was
/// not fixed and why, the totals, and a hint after a dry run; the file is untouched by a dry
/// run and fixed by a real one.
#[test]
fn fix_on_a_terminal_shows_the_diff_in_color_and_what_was_not_fixed() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("p.go", go);

    // The fix is of a rule outside tier default, so unsafe.
    let mut dry = Term::start(&project, &["fix", "--dry-run", "--unsafe"], &[]);
    assert!(dry.finish(), "{}", dry.raw());
    let text = dry.text();
    assert!(text.contains("✔ would fix 1 finding in p.go"), "{text}");
    assert!(text.contains("1 fix would be applied in 1 file"), "{text}");
    assert!(text.contains("`tx0 fix --dry-run --diff` shows the changes"), "{text}");
    assert_eq!(project.read("p.go"), go, "a dry run changes nothing");

    let mut diff = Term::start(&project, &["fix", "--dry-run", "--diff", "--unsafe"], &[]);
    assert!(diff.finish(), "{}", diff.raw());
    let raw = diff.raw();
    assert!(raw.contains("\x1b[31m-") && raw.contains("break"), "the removed line in red: {raw:?}");
    assert!(diff.text().contains("+++ b/p.go"), "{}", diff.text());
    assert!(!diff.text().contains("shows the changes"), "no hint when the diff is shown");

    // An id that has no fix is named with the reason; with nothing applied the run fails.
    let mut unknown = Term::start(&project, &["fix", "NOSUCHID"], &[]);
    assert!(!unknown.finish(), "{}", unknown.raw());
    let text = unknown.text();
    assert!(text.contains("NOSUCHID"), "{text}");

    let mut real = Term::start(&project, &["fix", "--unsafe"], &[]);
    assert!(real.finish(), "{}", real.raw());
    assert!(real.text().contains("✔ fixed 1 finding in p.go"), "{}", real.text());
    assert_eq!(project.read("p.go"), go.replace("\t\tbreak\n", ""));
}
