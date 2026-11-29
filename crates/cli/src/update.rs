//! Looking for a newer release of tx0, for the commands a person runs in a terminal.
//!
//! At most once a day, `tx0 check`, `tx0 ui`, `tx0 watch` and the other commands a person
//! reads in a terminal ask `https://tx0.io/latest.json` for the version of the latest
//! release. The request is a plain GET with `User-Agent: tx0/<version>`; nothing about the
//! machine or the code is sent. It runs on a thread of its own and is not waited for: the
//! command never takes longer and never fails because of it. The answer is kept in the cache
//! directory, and the next run that finds a newer version there prints one line on standard
//! error when it is done.
//!
//! Nothing is asked when the output is not a terminal, in a machine format, in continuous
//! integration, for hooks, servers and the daemon, with `update_check = false` in `tx0.toml`
//! (of the project or in the configuration directory), with `TX0_NO_UPDATE_CHECK` or with
//! `DO_NOT_TRACK`.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, SystemTime};

use crate::Context;
use crate::console::Console;

/// Where the version of the latest release is published.
pub const URL: &str = "https://tx0.io/latest.json";
/// The running version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long an answer is used before the next request.
const INTERVAL: u64 = 24 * 60 * 60;
/// How long the request may wait for the server.
const TIMEOUT: Duration = Duration::from_secs(2);
/// The file in the cache directory.
const FILE: &str = "update-check";
/// The largest answer that is read as a version.
const MAX_ANSWER: usize = 4096;

/// The commands that look: those a person runs and reads in a terminal. Hooks, servers, the
/// daemon and the commands made for CI never do.
const COMMANDS: [&str; 7] = ["check", "fix", "status", "tree", "metrics", "ui", "watch"];

/// Variables that continuous integration services set.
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

/// A look for a newer version, started before a command runs.
#[derive(Debug)]
pub struct Check {
    /// The latest version as the cache knew it when the command started.
    known: Option<String>,
    /// The answer of the request made by this run, if one was made.
    answer: Option<Receiver<Option<String>>>,
}

impl Check {
    /// The latest version known now: the answer of this run's request if it has come, else
    /// what the cache held.
    fn latest(&self) -> Option<String> {
        match self.answer.as_ref().map(Receiver::try_recv) {
            Some(Ok(Some(version))) => Some(version),
            _ => self.known.clone(),
        }
    }

    /// The line to print when the command is done, if a newer version is known.
    #[must_use]
    pub fn notice(&self) -> Option<String> {
        notice(&self.latest()?, VERSION, &how_to_update(env::current_exe().ok().as_deref()))
    }

    /// Prints the notice, if any, on standard error.
    pub fn finish(self) {
        if let Some(line) = self.notice() {
            eprintln!("{line}");
        }
    }

    /// Waits for this run's request, for tests.
    #[cfg(test)]
    fn wait(&self) -> Option<String> {
        let answer = self.answer.as_ref()?.recv_timeout(Duration::from_secs(10)).ok().flatten();
        answer.or_else(|| self.known.clone())
    }
}

/// Starts a look for a newer version if `args` is a command a person reads in a terminal and
/// nothing turns it off. Returns `None` at once otherwise; the work is a few comparisons of
/// strings for the commands that never look.
#[must_use]
pub fn start(args: &[String], context: &Context) -> Option<Check> {
    let var = |name: &str| env::var(name).ok();
    if !wanted(args, &context.console, &var) {
        return None;
    }
    let user = crate::remote::config_dir().join(crate::check::CONFIG_FILE);
    if turned_off(&user) || project_config(args).is_some_and(|path| turned_off(&path)) {
        return None;
    }
    Some(begin(&context.cache.join(FILE), now(), || fetch(URL)))
}

/// Whether the command line, the terminal and the environment allow a look.
fn wanted(args: &[String], console: &Console, var: &dyn Fn(&str) -> Option<String>) -> bool {
    let Some(command) = args.first() else { return false };
    if !COMMANDS.contains(&command.as_str()) {
        return false;
    }
    let set = |name: &str| var(name).is_some_and(|v| !v.is_empty() && v != "0" && v != "false");
    if set("TX0_NO_UPDATE_CHECK") || set("DO_NOT_TRACK") || CI_VARIABLES.iter().any(|name| set(name)) {
        return false;
    }
    if !console.stdout_tty || !console.stderr_tty || console.dumb || console.ci || console.quiet {
        return false;
    }
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if words.iter().any(|w| matches!(*w, "--quiet" | "-q" | "--help" | "-h")) {
        return false;
    }
    match words.iter().position(|w| *w == "--format") {
        Some(i) => words.get(i + 1) == Some(&"human"),
        None => true,
    }
}

/// The `tx0.toml` of the tree the command works on, found as the command finds it.
fn project_config(args: &[String]) -> Option<PathBuf> {
    let mut root = None;
    let mut first = None;
    let mut words = args.iter().skip(1).map(String::as_str);
    while let Some(word) = words.next() {
        if word == "--root" {
            root = words.next();
        } else if crate::daemon::WITH_VALUE.contains(&word) {
            words.next();
        } else if !word.starts_with('-') && first.is_none() {
            first = Some(word);
        }
    }
    let paths: Vec<&str> = first.into_iter().collect();
    let target = crate::Target::find(&paths, root).ok()?;
    Some(target.root.join(crate::check::CONFIG_FILE))
}

/// Whether `path` says `update_check = false`. A missing or broken file says nothing.
fn turned_off(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else { return false };
    let Ok(document) = tx0_toml::parse(&text) else { return false };
    let Ok(Some(item)) = document.root().optional("update_check") else { return false };
    item.as_bool() == Ok(false)
}

/// Seconds since 1970.
fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What the cache file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Cached {
    /// When the last request was made, in seconds since 1970.
    checked: u64,
    latest: Option<String>,
}

impl Cached {
    fn read(path: &Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        let mut cached = Self::default();
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("checked", value)) => cached.checked = value.trim().parse().ok()?,
                Some(("latest", value)) => {
                    cached.latest = parse_version(value.trim()).map(|_| value.trim().to_owned());
                }
                _ => {}
            }
        }
        Some(cached)
    }

    fn write(&self, path: &Path) {
        let mut text = format!("checked {}\n", self.checked);
        if let Some(latest) = &self.latest {
            let _ = writeln!(text, "latest {latest}");
        }
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = crate::atomic::replace(path, text.as_bytes(), false);
    }
}

/// Reads the cache at `path` and, when its answer is older than a day, starts `fetch` on a
/// thread of its own. The time of the request is written before it is made, so a run that
/// ends before the answer comes does not make the next run ask again.
fn begin(path: &Path, now: u64, fetch: impl FnOnce() -> Option<String> + Send + 'static) -> Check {
    let cached = Cached::read(path).unwrap_or_default();
    // A time in the future is a clock that was wrong, not an answer to keep for long.
    if cached.checked <= now && now - cached.checked < INTERVAL {
        return Check { known: cached.latest, answer: None };
    }
    Cached { checked: now, latest: cached.latest.clone() }.write(path);
    let (send, answer) = mpsc::channel();
    let path = path.to_owned();
    let spawned = std::thread::Builder::new().name("tx0 update check".into()).spawn(move || {
        let latest = fetch();
        if latest.is_some() {
            Cached { checked: now, latest: latest.clone() }.write(&path);
        }
        let _ = send.send(latest);
    });
    Check { known: cached.latest, answer: spawned.is_ok().then_some(answer) }
}

/// Asks `url` for the latest version. Any failure is `None`.
fn fetch(url: &str) -> Option<String> {
    let url = tx0_net::Url::parse(url).ok()?;
    let mut request = tx0_net::Request::new("GET", url)
        .header("User-Agent", &format!("tx0/{VERSION}"))
        .header("Accept", "application/json");
    request.timeout = TIMEOUT;
    let response = tx0_net::send(&request).ok()?;
    if response.status != 200 || response.body.len() > MAX_ANSWER {
        return None;
    }
    version_of(&String::from_utf8(response.body).ok()?)
}

/// The version in an answer such as `{"version":"0.1.0"}`, if it is one.
fn version_of(answer: &str) -> Option<String> {
    let value = tx0_json::parse(answer).ok()?;
    let version = value.get("version")?.as_str()?.trim().trim_start_matches('v');
    parse_version(version)?;
    Some(version.to_owned())
}

/// A semantic version: major, minor and patch, and the identifiers of a pre-release.
#[derive(Debug, PartialEq, Eq)]
struct Version<'a> {
    numbers: [u64; 3],
    pre: Vec<&'a str>,
}

fn parse_version(text: &str) -> Option<Version<'_>> {
    let text = text.split_once('+').map_or(text, |(v, _)| v);
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, pre.split('.').collect()),
        None => (text, Vec::new()),
    };
    if pre.iter().any(|p: &&str| p.is_empty() || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
        return None;
    }
    let mut numbers = [0; 3];
    let mut parts = core.split('.');
    for number in &mut numbers {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(Version { numbers, pre })
}

/// The order of semantic versions: a pre-release comes before its release, and identifiers
/// of digits compare as numbers and before others.
fn compare(a: &Version<'_>, b: &Version<'_>) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    a.numbers.cmp(&b.numbers).then_with(|| match (a.pre.is_empty(), b.pre.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            for (x, y) in a.pre.iter().zip(&b.pre) {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
            a.pre.len().cmp(&b.pre.len())
        }
    })
}

/// Whether `latest` is newer than `current`. A pre-release counts only when `current` is
/// one too.
fn newer(latest: &str, current: &str) -> bool {
    let (Some(latest), Some(current)) = (parse_version(latest), parse_version(current)) else { return false };
    if !latest.pre.is_empty() && current.pre.is_empty() {
        return false;
    }
    compare(&latest, &current) == std::cmp::Ordering::Greater
}

/// The line that tells of a newer version, if `latest` is newer than `current`.
fn notice(latest: &str, current: &str, how: &str) -> Option<String> {
    newer(latest, current).then(|| format!("tx0 {latest} is available (you have {current}). Update: {how}"))
}

/// How to update a binary at `exe`, from where it was installed to.
fn how_to_update(exe: Option<&Path>) -> String {
    const DOWNLOAD: &str = "https://tx0.io/download";
    let Some(exe) = exe else { return DOWNLOAD.to_owned() };
    let path = exe.to_string_lossy().replace('\\', "/");
    let dir = exe.parent();
    let has = |name: &str| dir.is_some_and(|d| d.join(name).exists());
    if path.contains("/node_modules/") {
        return if path.contains("/_npx/") {
            "npx @tx0/cli@latest"
        } else {
            "npm install -g @tx0/cli@latest"
        }
        .to_owned();
    }
    if has("python") || has("python3") || has("python.exe") || has("pip") {
        return if path.contains("/pipx/") {
            "pipx upgrade tx0"
        } else if path.contains("/uv/tools/") {
            "uv tool upgrade tx0"
        } else if path.contains("/uv/") {
            "uvx tx0@latest"
        } else {
            "pip install --upgrade tx0"
        }
        .to_owned();
    }
    let cargo_home =
        env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".cargo")));
    if cargo_home.is_some_and(|c| dir == Some(c.join("bin").as_path())) {
        return "cargo install --git https://github.com/tx0io/tx0 tx0 --locked".to_owned();
    }
    let install_dir = env::var_os("TX0_INSTALL_DIR")
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".local").join("bin")));
    if install_dir.is_some_and(|d| dir == Some(d.as_path())) {
        return if cfg!(windows) {
            "powershell -c \"irm https://tx0.io/install.ps1 | iex\""
        } else {
            "curl -LsSf https://tx0.io/install.sh | sh"
        }
        .to_owned();
    }
    DOWNLOAD.to_owned()
}

fn home() -> Option<PathBuf> {
    env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn terminal() -> Console {
        Console { stdout_tty: true, stderr_tty: true, stdin_tty: true, ..Console::default() }
    }

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn no_env(_: &str) -> Option<String> {
        None
    }

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = env::temp_dir().join(format!("tx0-update-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A fetcher that counts its calls and answers `version`.
    fn counting(
        version: Option<&str>,
    ) -> (Arc<AtomicUsize>, impl FnOnce() -> Option<String> + Send + 'static) {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let version = version.map(str::to_owned);
        (calls, move || {
            counter.fetch_add(1, Ordering::SeqCst);
            version
        })
    }

    #[test]
    fn only_commands_read_in_a_terminal_look() {
        for line in
            ["check", "check src", "check --format human", "ui", "watch", "watch --live", "fix", "status ."]
        {
            assert!(wanted(&args(line), &terminal(), &no_env), "{line}");
        }
        for line in [
            "hook",
            "hook --format agent",
            "lsp",
            "mcp",
            "daemon",
            "daemon --idle 5m",
            "gate",
            "baseline",
            "explain tx0/go:x",
            "push",
            "rules",
            "setup",
            "--version",
            "check --format json",
            "check --format sarif",
            "check --format agent",
            "metrics --format json",
            "check --quiet",
            "check -q",
            "check --help",
            "",
        ] {
            assert!(!wanted(&args(line), &terminal(), &no_env), "{line}");
        }
    }

    #[test]
    fn hooks_servers_and_machine_formats_never_start_a_request() {
        let dir = Dir::new("start");
        let context = Context {
            cache: dir.0.clone(),
            no_cache: false,
            cache_budget: None,
            timings: false,
            today: crate::today(),
            console: terminal(),
        };
        for line in
            ["hook", "hook --before", "lsp", "mcp", "daemon", "check --format json", "check --format sarif"]
        {
            assert!(start(&args(line), &context).is_none(), "{line}");
        }
        assert!(!dir.0.join(FILE).exists(), "nothing was written");
    }

    #[test]
    fn a_pipe_dumb_terminal_or_quiet_run_does_not_look() {
        let check = args("check");
        assert!(!wanted(&check, &Console { stdout_tty: false, ..terminal() }, &no_env));
        assert!(!wanted(&check, &Console { stderr_tty: false, ..terminal() }, &no_env));
        assert!(!wanted(&check, &Console { dumb: true, ..terminal() }, &no_env));
        assert!(!wanted(&check, &Console { ci: true, ..terminal() }, &no_env));
        assert!(!wanted(&check, &Console { quiet: true, ..terminal() }, &no_env));
        assert!(!wanted(&check, &Console::default(), &no_env));
    }

    #[test]
    fn ci_and_the_switches_in_the_environment_turn_it_off() {
        let check = args("check");
        for name in CI_VARIABLES.iter().chain(&["TX0_NO_UPDATE_CHECK", "DO_NOT_TRACK"]) {
            let var = |n: &str| (n == *name).then(|| "1".to_owned());
            assert!(!wanted(&check, &terminal(), &var), "{name}");
            let var = |n: &str| (n == *name).then(|| "true".to_owned());
            assert!(!wanted(&check, &terminal(), &var), "{name}");
        }
        // Set to nothing or 0 is not set.
        for value in ["", "0", "false"] {
            let var = |n: &str| (n == "TX0_NO_UPDATE_CHECK" || n == "CI").then(|| value.to_owned());
            assert!(wanted(&check, &terminal(), &var), "{value:?}");
        }
    }

    #[test]
    fn update_check_false_in_tx0_toml_turns_it_off() {
        let dir = Dir::new("config");
        let path = dir.0.join("tx0.toml");
        assert!(!turned_off(&path), "a missing file says nothing");
        for (text, off) in [
            ("update_check = false\n", true),
            ("tier = \"strict\"\nupdate_check = false\n[rules]\n", true),
            ("update_check = true\n", false),
            ("update_check = \"no\"\n", false),
            ("tier = \"strict\"\n", false),
            ("this is not toml", false),
        ] {
            fs::write(&path, text).unwrap();
            assert_eq!(turned_off(&path), off, "{text}");
        }
    }

    #[test]
    fn the_project_config_is_found_as_the_command_finds_it() {
        let dir = Dir::new("project");
        let root = tx0_sys::path::canonicalize(&dir.0).unwrap();
        fs::create_dir_all(root.join("src/deep")).unwrap();
        fs::write(root.join("tx0.toml"), "").unwrap();
        let line = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let deep = root.join("src/deep");
        let deep = deep.to_str().unwrap();
        assert_eq!(project_config(&line(&["check", deep])), Some(root.join("tx0.toml")));
        assert_eq!(
            project_config(&line(&["check", "--format", "human", deep])),
            Some(root.join("tx0.toml")),
            "an option's value is not a path"
        );
        assert_eq!(
            project_config(&line(&["check", "--root", deep])),
            Some(root.join("src/deep/tx0.toml")),
            "--root decides"
        );
    }

    #[test]
    fn a_fresh_answer_is_used_without_asking_and_a_day_old_one_asks_again() {
        let dir = Dir::new("cache");
        let path = dir.0.join("sub").join(FILE);
        let day = INTERVAL;
        // Nothing cached: one request, whose answer is kept.
        let (calls, fetch) = counting(Some("9.0.0"));
        let check = begin(&path, 1_000_000, fetch);
        assert_eq!(check.wait().as_deref(), Some("9.0.0"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(Cached::read(&path), Some(Cached { checked: 1_000_000, latest: Some("9.0.0".into()) }));
        // Within the day: no request, the cached answer.
        let (calls, fetch) = counting(Some("10.0.0"));
        let check = begin(&path, 1_000_000 + day - 1, fetch);
        assert_eq!(check.latest().as_deref(), Some("9.0.0"));
        assert!(check.answer.is_none());
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        // A day later: a request again.
        let (calls, fetch) = counting(Some("10.0.0"));
        let check = begin(&path, 1_000_000 + day, fetch);
        assert_eq!(check.wait().as_deref(), Some("10.0.0"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        // A failed request keeps the last answer and still counts as the day's request.
        let (_, fetch) = counting(None);
        let check = begin(&path, 1_000_000 + 2 * day, fetch);
        assert_eq!(check.wait().as_deref(), Some("10.0.0"));
        assert_eq!(
            Cached::read(&path),
            Some(Cached { checked: 1_000_000 + 2 * day, latest: Some("10.0.0".into()) })
        );
        let (calls, fetch) = counting(Some("11.0.0"));
        begin(&path, 1_000_000 + 2 * day + 60, fetch);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        // A time in the future is not trusted.
        let (calls, fetch) = counting(Some("11.0.0"));
        begin(&path, 10, fetch).wait();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_broken_cache_file_is_asked_again() {
        let dir = Dir::new("broken");
        let path = dir.0.join(FILE);
        fs::write(&path, "checked soon\nlatest 9\n").unwrap();
        let (calls, fetch) = counting(Some("9.0.0"));
        assert_eq!(begin(&path, 1_000_000, fetch).wait().as_deref(), Some("9.0.0"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        fs::write(&path, "checked 1000000\nlatest not-a-version\n").unwrap();
        let (calls, fetch) = counting(Some("9.0.0"));
        assert_eq!(begin(&path, 1_000_001, fetch).latest(), None);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn versions_compare_as_semantic_versions() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("0.1.10", "0.1.9"));
        assert!(newer("1.0.0", "0.99.99"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.2.0"));
        assert!(!newer("0.1.0+build.5", "0.1.0"));
        // A release is newer than its pre-releases.
        assert!(newer("0.1.0", "0.1.0-alpha.3"));
        assert!(!newer("0.1.0-alpha.3", "0.1.0"));
        // Pre-releases count only for a pre-release.
        assert!(!newer("0.2.0-alpha.1", "0.1.0"));
        assert!(newer("0.2.0-alpha.1", "0.1.0-alpha.3"));
        assert!(newer("0.1.0-alpha.10", "0.1.0-alpha.9"));
        assert!(newer("0.1.0-beta", "0.1.0-alpha.9"));
        assert!(newer("0.1.0-alpha.1.1", "0.1.0-alpha.1"));
        assert!(newer("0.1.0-alpha", "0.1.0-1"));
        // Anything else is not a version.
        for text in ["", "1", "1.2", "1.2.3.4", "v1.2.3", "1.2.x", "1.2.3-", "1.2.3-a..b", "01.2.3 "] {
            assert!(!newer(text, "0.0.1"), "{text:?}");
        }
    }

    #[test]
    fn the_answer_is_read_from_json() {
        assert_eq!(version_of(r#"{"version":"0.1.0"}"#).as_deref(), Some("0.1.0"));
        assert_eq!(
            version_of(r#"{ "version": "v0.2.0-alpha.1", "date": "2026-12-01" }"#).as_deref(),
            Some("0.2.0-alpha.1")
        );
        for answer in ["", "0.1.0", r#"{"version":1}"#, r#"{"version":"latest"}"#, r#"["0.1.0"]"#, "<html>"] {
            assert_eq!(version_of(answer), None, "{answer}");
        }
    }

    #[test]
    fn the_notice_names_both_versions_and_how_to_update() {
        assert_eq!(
            notice("0.2.0", "0.1.0", "npm install -g @tx0/cli@latest").as_deref(),
            Some("tx0 0.2.0 is available (you have 0.1.0). Update: npm install -g @tx0/cli@latest")
        );
        assert_eq!(notice("0.1.0", "0.1.0", "x"), None);
        let check = Check { known: Some("0.0.1".into()), answer: None };
        assert_eq!(check.notice(), None, "an older version is not announced");
        let check = Check { known: Some("999.0.0".into()), answer: None };
        let line = check.notice().unwrap();
        assert!(
            line.starts_with(&format!("tx0 999.0.0 is available (you have {VERSION}). Update: ")),
            "{line}"
        );
    }

    #[test]
    fn how_to_update_follows_where_tx0_was_installed() {
        let dir = Dir::new("installs");
        let at = |rel: &str| {
            let path = dir.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            path
        };
        let npm = at("lib/node_modules/@tx0/linux-x64/bin/tx0");
        assert_eq!(how_to_update(Some(&npm)), "npm install -g @tx0/cli@latest");
        let npx = at("npm/_npx/abc/node_modules/@tx0/linux-x64/bin/tx0");
        assert_eq!(how_to_update(Some(&npx)), "npx @tx0/cli@latest");
        let venv = at("venv/bin/tx0");
        fs::write(dir.0.join("venv/bin/python3"), "").unwrap();
        assert_eq!(how_to_update(Some(&venv)), "pip install --upgrade tx0");
        let pipx = at("pipx/venvs/tx0/bin/tx0");
        fs::write(dir.0.join("pipx/venvs/tx0/bin/python"), "").unwrap();
        assert_eq!(how_to_update(Some(&pipx)), "pipx upgrade tx0");
        let uv = at("uv/tools/tx0/bin/tx0");
        fs::write(dir.0.join("uv/tools/tx0/bin/python"), "").unwrap();
        assert_eq!(how_to_update(Some(&uv)), "uv tool upgrade tx0");
        assert_eq!(how_to_update(Some(&at("opt/tx0/tx0"))), "https://tx0.io/download");
        assert_eq!(how_to_update(None), "https://tx0.io/download");
    }
}
