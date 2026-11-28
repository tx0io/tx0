//! `tx0 doctor`: checks that tx0 works where it was set up, and says how to fix what does
//! not.
//!
//! It runs the binary the agents run, `tx0` on `PATH`, the way they run it: the tool server
//! is started and asked to initialize, and the hook is run on a file with a known finding in
//! a temporary directory.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use super::clients;
use super::detect::{self, Client, Places};
use super::jsonc;
use super::manifest::Manifest;
use super::plan::shown;
use crate::{Context, Error, Target, take_text};

/// How long the server and the hook may take to answer.
const TIMEOUT: Duration = Duration::from_secs(20);

pub(crate) const HELP: &str = "\
usage: tx0 doctor [--root DIR]

Checks the setup of tx0: the binary on PATH and its version, tx0.toml and the configuration
files of the agents, the tool server (started and asked to initialize), the hook (run on a
file with a known finding), the cache and the daemon. Prints a fix for each problem and exits
with 1 when there is one.
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Ok,
    Warn,
    Fail,
}

struct Report<'a> {
    out: &'a mut dyn Write,
    failed: usize,
}

impl Report<'_> {
    fn line(&mut self, level: Level, text: &str, fix: Option<&str>) -> Result<(), Error> {
        let tag = match level {
            Level::Ok => "ok  ",
            Level::Warn => "warn",
            Level::Fail => {
                self.failed += 1;
                "fail"
            }
        };
        let io = |e| Error::Io("<output>".into(), e);
        writeln!(self.out, "{tag}  {text}").map_err(io)?;
        if let Some(fix) = fix {
            writeln!(self.out, "      fix: {fix}").map_err(io)?;
        }
        Ok(())
    }
}

#[allow(clippy::too_many_lines)]
pub(crate) fn run(rest: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    if rest.iter().any(|a| matches!(*a, "--help" | "-h")) {
        return out.write_all(HELP.as_bytes()).map_err(|e| Error::Io("<output>".into(), e));
    }
    let root = take_text(&mut rest, "--root")?;
    if let Some(extra) = rest.first() {
        return Err(Error::Usage(format!("unknown argument for doctor: {extra}")));
    }
    let root = Target::find(&[], root)?.root;
    let places = Places::from_env();
    let mut report = Report { out, failed: 0 };

    // The binary itself and the one agents start.
    let own = std::env::current_exe().map_or_else(|_| "tx0".into(), |p| shown(&p));
    report.line(Level::Ok, &format!("tx0 {} ({own})", env!("CARGO_PKG_VERSION")), None)?;
    let on_path = places.which("tx0");
    let binary = match &on_path {
        None => {
            report.line(
                Level::Fail,
                "tx0 is not on PATH, and agents, hooks and editors start it by name",
                Some("install it with `curl -LsSf https://tx0.io/install.sh | sh`, or add the directory of this binary to PATH"),
            )?;
            std::env::current_exe().unwrap_or_else(|_| PathBuf::from("tx0"))
        }
        Some(path) => {
            match version(path) {
                Some(v) if v == env!("CARGO_PKG_VERSION") => {
                    report.line(
                        Level::Ok,
                        &format!("PATH finds the same version at {}", shown(path)),
                        None,
                    )?;
                }
                Some(v) => report.line(
                    Level::Warn,
                    &format!("PATH finds tx0 {v} at {}, not this {}", shown(path), env!("CARGO_PKG_VERSION")),
                    Some("update or remove the other binary so that agents run the version you run"),
                )?,
                None => report.line(
                    Level::Fail,
                    &format!("{} does not run", shown(path)),
                    Some("reinstall tx0, or remove the broken file from PATH"),
                )?,
            }
            path.clone()
        }
    };

    // Configuration.
    let config = root.join(crate::check::CONFIG_FILE);
    if config.is_file() {
        match crate::check::load_config(&root, &crate::check::checker()) {
            Ok(_) => report.line(Level::Ok, "tx0.toml is valid", None)?,
            Err(error) => {
                let text = error.to_string();
                report.line(
                    Level::Fail,
                    &format!("tx0.toml: {}", text.trim()),
                    Some("correct the lines named above"),
                )?;
            }
        }
    } else {
        report.line(Level::Ok, "no tx0.toml; the default tier runs", None)?;
    }
    let manifest = Manifest::load(&root)?;
    let found = detect::detect(&root, places);
    let mut checked: Vec<PathBuf> = Vec::new();
    for client in &found.clients {
        let files = clients::files(*client, &found);
        let configured = files.iter().any(|f| fs::read_to_string(f).is_ok_and(|t| mentions_tx0(*client, &t)));
        for file in &files {
            check_file(&mut report, file)?;
            checked.push(file.clone());
        }
        if configured {
            report.line(Level::Ok, &format!("{} is configured", client.name()), None)?;
        } else {
            report.line(
                Level::Warn,
                &format!("{} is installed but not set up for tx0", client.name()),
                Some("run `tx0 setup`"),
            )?;
        }
    }
    for entry in &manifest.files {
        if !checked.contains(&entry.path) {
            check_file(&mut report, &entry.path)?;
        }
    }
    if found.clients.contains(&Client::ClaudeCode) {
        let skill = root.join(".claude/skills/tx0/SKILL.md");
        if skill.is_file() {
            report.line(Level::Ok, "the Claude Code skill is in place", None)?;
        } else {
            report.line(Level::Warn, "no Claude Code skill for tx0", Some("run `tx0 setup`"))?;
        }
    }

    // The tool server and the hook, as agents run them.
    match initialize(&binary, &root) {
        Ok(tools) => report.line(Level::Ok, &format!("the tool server answers, with {tools} tools"), None)?,
        Err(why) => report.line(
            Level::Fail,
            &format!("the tool server does not answer: {why}"),
            Some("run `tx0 mcp` in the repository to see its error"),
        )?,
    }
    match hook(&binary, &context.cache) {
        Ok(()) => report.line(Level::Ok, "the hook reports a finding in an edited file", None)?,
        Err(why) => report.line(
            Level::Fail,
            &format!("the hook does not work: {why}"),
            Some("run `tx0 hook FILE` on an edited file to see its error"),
        )?,
    }

    // Every run reads and writes the shared cache; a daemon only keeps the index warm.
    match writable(&context.cache) {
        Ok(()) => report.line(Level::Ok, &format!("cache at {}", shown(&context.cache)), None)?,
        Err(why) => report.line(
            Level::Warn,
            &format!(
                "the cache at {} is not writable ({why}); tx0 falls back to the temporary directory",
                shown(&context.cache)
            ),
            Some("set TX0_CACHE to a writable directory"),
        )?,
    }
    if crate::daemon::running(&root, context) {
        report.line(Level::Ok, "a daemon serves this tree", None)?;
    } else {
        report.line(
            Level::Ok,
            "no daemon runs; tx0 works alone, and `tx0 daemon` or TX0_DAEMON=1 keeps the index of a large tree in memory",
            None,
        )?;
    }
    if report.failed > 0 {
        let failed = report.failed;
        let _ = writeln!(report.out, "\n{failed} problem{} found", if failed == 1 { "" } else { "s" });
        return Err(Error::Gate(vec![format!("doctor found {failed} problems")]));
    }
    writeln!(report.out, "\neverything works").map_err(|e| Error::Io("<output>".into(), e))
}

fn mentions_tx0(client: Client, text: &str) -> bool {
    match client {
        Client::Codex => text.contains("[mcp_servers.tx0]"),
        Client::Aider => text.contains("tx0 hook"),
        _ => text.contains("\"tx0\""),
    }
}

/// Whether a configuration file setup may have written can be read.
fn check_file(report: &mut Report<'_>, path: &Path) -> Result<(), Error> {
    let Ok(text) = fs::read_to_string(path) else { return Ok(()) };
    let name = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let problem = match name {
        "json" => jsonc::parse(&text).err(),
        "toml" => tx0_toml::parse(&text).err().map(|e| e.to_string()),
        _ => None,
    };
    match problem {
        Some(problem) => report.line(
            Level::Fail,
            &format!("{} cannot be read: {problem}", shown(path)),
            Some("correct the file; the client ignores it as it is"),
        ),
        None => Ok(()),
    }
}

fn version(binary: &Path) -> Option<String> {
    let output = Command::new(binary).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim().strip_prefix("tx0 ").map(str::to_owned)
}

/// Starts the tool server, asks it to initialize and to list its tools, and returns how many
/// tools it has.
fn initialize(binary: &Path, root: &Path) -> Result<usize, String> {
    let mut child = Command::new(binary)
        .arg("mcp")
        .arg(root)
        .current_dir(root)
        .env("TX0_DAEMON", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().ok_or("no input")?;
    let stdout = child.stdout.take().ok_or("no output")?;
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let requests = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"tx0 doctor","version":"1"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        "\n",
    );
    let result = (|| {
        stdin.write_all(requests.as_bytes()).map_err(|e| e.to_string())?;
        stdin.flush().map_err(|e| e.to_string())?;
        let mut tools = None;
        while tools.is_none() {
            let line = receive.recv_timeout(TIMEOUT).map_err(|_| "no answer".to_owned())?;
            let value = tx0_json::parse(&line).map_err(|e| format!("not JSON: {e}"))?;
            if let Some(error) = value.get("error") {
                return Err(error
                    .get("message")
                    .and_then(tx0_json::Value::as_str)
                    .unwrap_or("error")
                    .to_owned());
            }
            match value.get("id").and_then(tx0_json::Value::as_u64) {
                Some(1) if value.get("result").and_then(|r| r.get("serverInfo")).is_none() => {
                    return Err("the answer to initialize has no serverInfo".to_owned());
                }
                Some(2) => {
                    tools = value
                        .get("result")
                        .and_then(|r| r.get("tools"))
                        .and_then(tx0_json::Value::as_array)
                        .map(<[_]>::len);
                    if tools.is_none() {
                        return Err("tools/list returned no tools".to_owned());
                    }
                }
                _ => {}
            }
        }
        Ok(tools.unwrap_or(0))
    })();
    drop(stdin);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait_with_output();
    match (result, status) {
        (Ok(tools), _) => Ok(tools),
        (Err(why), Ok(output)) if !output.stderr.is_empty() => {
            Err(format!("{why}: {}", String::from_utf8_lossy(&output.stderr).trim()))
        }
        (Err(why), _) => Err(why),
    }
}

/// Runs the hook on a Python file with a self-assignment in a temporary tree.
fn hook(binary: &Path, cache: &Path) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("tx0-doctor-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = (|| {
        fs::write(dir.join("tx0.toml"), "").map_err(|e| e.to_string())?;
        fs::write(dir.join("edited.py"), "def f(x):\n    x = x\n    return x\n")
            .map_err(|e| e.to_string())?;
        let mut child = Command::new(binary)
            .args(["hook", "edited.py"])
            .current_dir(&dir)
            .env("TX0_CACHE", cache)
            .env("TX0_DAEMON", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let stderr = child.stderr.take();
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut stderr) = stderr {
                let _ = std::io::Read::read_to_string(&mut stderr, &mut text);
            }
            let _ = send.send(text);
        });
        let Ok(text) = receive.recv_timeout(TIMEOUT) else {
            let _ = child.kill();
            return Err("it did not finish".to_owned());
        };
        let status = child.wait().map_err(|e| e.to_string())?;
        if status.code() == Some(2) && text.contains("self-assignment") {
            Ok(())
        } else {
            Err(format!("exit code {:?}: {}", status.code(), text.trim()))
        }
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

fn writable(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let probe = dir.join(format!(".doctor-{}", std::process::id()));
    fs::write(&probe, b"").map_err(|e| e.to_string())?;
    let _ = fs::remove_file(probe);
    Ok(())
}
