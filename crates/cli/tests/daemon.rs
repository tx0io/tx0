//! The daemon: answers as the command does alone, sees every change made before a request,
//! serves clients side by side, and ends when idle.

#![cfg(target_os = "linux")]

mod common;

use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use common::{Project, Run};

const GO_BAD: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
const GO_TWO: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\ty := 2\n\ty = y\n\t_ = x + y\n}\n";

/// A daemon for the project, stopped when dropped.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(project: &Project, idle: &str) -> Daemon {
    let child = project
        .command()
        .args(["daemon", "--idle", idle])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let daemon = Daemon(child);
    let deadline = Instant::now() + Duration::from_secs(60);
    while !answered(&project.tx0(&["check", "--timings"])) {
        assert!(Instant::now() < deadline, "the daemon did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    daemon
}

fn answered(run: &Run) -> bool {
    run.stderr.contains("answered by the daemon")
}

/// The same command without the daemon.
fn alone(project: &Project, args: &[&str]) -> Run {
    Run::from(project.command().args(args).env("TX0_DAEMON", "0").output().unwrap())
}

#[test]
fn the_daemon_answers_as_the_command_does_alone() {
    let project = Project::new();
    // The configuration marks the root, so paths below it belong to the daemon's tree.
    project.write("tx0.toml", "tier = \"default\"\n");
    project.write("a.go", GO_BAD);
    project.write("sub/b.go", GO_BAD);
    project.write("p.py", "def f(x):\n    x = x\n    return x\n");
    let _daemon = start(&project, "1m");

    for args in [
        &["check", "--format", "agent"][..],
        &["check", "--format", "json"],
        &["check", "--format", "human"],
        &["check", "sub", "--format", "agent"],
        &["check", "a.go", "--format", "sarif"],
        &["hook", "a.go"],
    ] {
        let served = project.tx0(&[args, &["--timings"]].concat());
        assert!(answered(&served), "{args:?}: {}", served.stderr);
        let by_itself = alone(&project, args);
        assert_eq!(served.stdout, by_itself.stdout, "{args:?}");
        assert_eq!(served.code, by_itself.code, "{args:?}");
    }

    // A change made just before a request is part of its answer.
    project.write("a.go", GO_TWO);
    let served = project.tx0(&["check", "--format", "agent", "--timings"]);
    assert!(answered(&served));
    assert_eq!(served.stdout, alone(&project, &["check", "--format", "agent"]).stdout);
    assert!(served.stdout.contains("`y` is assigned to itself"), "{}", served.stdout);
    // A file in a new directory: the directory is watched once its own event arrives, which
    // under load can come after the next request.
    project.write("new/c.go", GO_BAD);
    let deadline = Instant::now() + Duration::from_secs(20);
    let served = loop {
        let served = project.tx0(&["check", "--format", "agent", "--timings"]);
        if served.stdout.contains("new/c.go") || Instant::now() > deadline {
            break served;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(served.stdout.contains("new/c.go"), "{}", served.stdout);

    // Ids, fixes and suppressions by id, from the command's own directory.
    let id = served.stdout.lines().find_map(|l| l.strip_prefix("  ")?.split(' ').next()).unwrap().to_owned();
    let explained = Run::from(
        project.command().current_dir(project.root().join("sub")).args(["explain", &id]).output().unwrap(),
    );
    assert_eq!(explained.code, Some(0), "{explained:?}");
    assert_eq!(explained.stdout, alone(&project, &["explain", &id]).stdout);
    // Under load a request can miss the daemon and run alone; that run writes the
    // suppression too, so the files are put back before the next try.
    let files = ["a.go", "sub/b.go", "new/c.go", "p.py"].map(|f| (f, project.read(f)));
    let deadline = Instant::now() + Duration::from_secs(30);
    let suppressed = loop {
        let suppressed = project.tx0(&["suppress", &id, "--reason", "intended", "--timings"]);
        if answered(&suppressed) || Instant::now() > deadline {
            break suppressed;
        }
        for (file, text) in &files {
            project.write(file, text);
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    assert!(answered(&suppressed), "{}", suppressed.stderr);
    assert_eq!(suppressed.code, Some(0), "{suppressed:?}");

    // A hook reads the agent's JSON from standard input.
    let payload = format!(r#"{{"cwd":"{}","tool_input":{{"file_path":"a.go"}}}}"#, project.root().display());
    let served = project.tx0_with_input(&["hook"], payload.as_bytes());
    let mut command = project.command();
    command
        .env("TX0_DAEMON", "0")
        .arg("hook")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), payload.as_bytes()).unwrap();
    let by_itself = Run::from(child.wait_with_output().unwrap());
    assert_eq!((served.code, &served.stderr), (by_itself.code, &by_itself.stderr));
}

#[test]
fn clients_are_served_side_by_side() {
    let project = Project::new();
    for i in 0..20 {
        project.write(&format!("d{}/f{i}.go", i % 3), GO_BAD);
    }
    let _daemon = start(&project, "1m");
    let expected = alone(&project, &["check", "--format", "agent"]);
    let runs: Vec<Run> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| project.tx0(&["check", "--format", "agent", "--timings"])))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for run in runs {
        assert!(answered(&run), "{}", run.stderr);
        assert_eq!(run.stdout, expected.stdout);
    }
}

#[test]
fn an_idle_daemon_ends_and_the_command_works_alone() {
    let project = Project::new();
    project.write("a.go", GO_BAD);
    // Without requests the daemon ends once the idle time has passed.
    let child = project
        .command()
        .args(["daemon", "--idle", "1s"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut daemon = Daemon(child);
    let deadline = Instant::now() + Duration::from_secs(30);
    while daemon.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "the daemon did not end");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(daemon.0.wait().unwrap().code(), Some(0));
    let run = project.tx0(&["check", "--format", "agent", "--timings"]);
    assert!(!answered(&run));
    assert_eq!(run.code, Some(1));

    // A second daemon for the same tree is refused while one runs.
    let _first = start(&project, "1m");
    let second = Run::from(project.command().arg("daemon").output().unwrap());
    assert_eq!(second.code, Some(2), "{second:?}");
}

/// The files of the daemon's deltas directory, once it has caught up.
fn deltas_left(project: &Project) -> Vec<std::path::PathBuf> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let mut left = Vec::new();
        for root in std::fs::read_dir(project.cache().join("roots")).into_iter().flatten().flatten() {
            if let Ok(dir) = std::fs::read_dir(root.path().join("deltas")) {
                left.extend(dir.flatten().map(|e| e.path()));
            }
        }
        if left.is_empty() || Instant::now() > deadline {
            return left;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The children of a process.
fn children(pid: u32) -> Vec<u32> {
    std::fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .collect()
}

#[test]
fn a_killed_request_leaves_no_partial_state() {
    let project = Project::new();
    for i in 0..400 {
        project.write(&format!("d{}/f{i}.go", i % 7), GO_TWO);
    }
    let daemon = start(&project, "1m");
    let expected = alone(&project, &["check", "--format", "agent"]);
    // Kill the child of the next request while it runs. Whether it is caught running or
    // not, the client gets the right answer, from the daemon or by itself.
    let run = std::thread::scope(|scope| {
        let request = scope.spawn(|| project.tx0(&["check", "--format", "agent", "--no-cache"]));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !request.is_finished() && Instant::now() < deadline {
            for child in children(daemon.0.id()) {
                let _ = std::process::Command::new("kill").args(["-9", &child.to_string()]).status();
            }
        }
        request.join().unwrap()
    });
    assert_eq!(run.stdout, expected.stdout);
    // The daemon still answers, the same as the command alone, and keeps nothing of the
    // killed request.
    for _ in 0..3 {
        let served = project.tx0(&["check", "--format", "agent", "--timings"]);
        assert!(answered(&served), "{}", served.stderr);
        assert_eq!(served.stdout, expected.stdout);
    }
    assert_eq!(deltas_left(&project), Vec::<std::path::PathBuf>::new());
}

#[test]
fn a_daemon_starts_where_the_cache_and_temporary_paths_are_long() {
    let project = Project::new();
    project.write("tx0.toml", "tier = \"default\"\n");
    project.write("a.go", GO_BAD);
    let long = project.cache().join("a-directory-name-that-is-long-enough".repeat(4));
    std::fs::create_dir_all(&long).unwrap();
    let command = |args: &[&str]| {
        let mut command = project.command();
        command
            .args(args)
            .env("TX0_CACHE", long.join("cache"))
            .env("TMPDIR", &long)
            .env_remove("XDG_RUNTIME_DIR");
        command
    };
    let child =
        command(&["daemon", "--idle", "1m"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let _daemon = Daemon(child);
    let deadline = Instant::now() + Duration::from_secs(60);
    while !answered(&Run::from(command(&["check", "--timings"]).output().unwrap())) {
        assert!(Instant::now() < deadline, "the daemon did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The path of the Unix socket a process listens on, found through its descriptors.
fn listening_socket(pid: u32) -> Option<std::path::PathBuf> {
    let inodes: Vec<String> = std::fs::read_dir(format!("/proc/{pid}/fd"))
        .ok()?
        .flatten()
        .filter_map(|fd| std::fs::read_link(fd.path()).ok())
        .filter_map(|l| l.to_string_lossy().strip_prefix("socket:[")?.strip_suffix(']').map(str::to_owned))
        .collect();
    let table = std::fs::read_to_string("/proc/net/unix").ok()?;
    table.lines().skip(1).find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (inode, path) = (fields.get(6)?, fields.get(7)?);
        (inodes.iter().any(|i| i == inode) && path.starts_with('/')).then(|| path.into())
    })
}

/// Connections that send nothing take at most as many children as the daemon runs at once;
/// the others wait, and the daemon answers again once they are gone.
#[test]
fn connections_that_send_nothing_hold_a_bounded_number_of_children() {
    let project = Project::new();
    project.write("a.go", GO_BAD);
    let daemon = start(&project, "1m");
    let socket = listening_socket(daemon.0.id()).expect("the daemon listens");
    let idle: Vec<_> =
        (0..80).filter_map(|_| std::os::unix::net::UnixStream::connect(&socket).ok()).collect();
    assert!(idle.len() >= 32, "{}", idle.len());
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut most = 0;
    while Instant::now() < deadline {
        most = most.max(children(daemon.0.id()).len());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!((1..=32).contains(&most), "{most} children");
    drop(idle);
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let run = project.tx0(&["check", "--format", "agent", "--timings"]);
        if answered(&run) {
            break;
        }
        assert!(Instant::now() < deadline, "{}", run.stderr);
    }
}

/// An Express handler that sends request input as HTML, and one that sends an object.
const EXPRESS: &str = "const express = require(\"express\");\nconst app = express();\n\napp.get(\"/hello\", (req, res) => {\n  res.send(`<h1>Hello ${req.query.name}</h1>`);\n});\n\napp.get(\"/user\", async (req, res) => {\n  const user = await load(req.query.id);\n  res.send(user);\n});\n";

#[test]
fn the_ids_of_security_hints_from_a_hook_the_daemon_answers_work() {
    if !common::have_git() {
        return;
    }
    let project = Project::new();
    project.write("app.js", "const express = require(\"express\");\n");
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "T"],
        &["config", "user.email", "t@e.x"],
        &["add", "."],
        &["commit", "-q", "-m", "a"],
    ] {
        project.git(args);
    }
    let _daemon = start(&project, "5m");
    let payload = format!(
        r#"{{"session_id":"s","cwd":"{}","hook_event_name":"PostToolUse","tool_name":"Edit","tool_input":{{"file_path":"app.js","old_string":"a","new_string":"b"}}}}"#,
        project.root().display().to_string().replace('\\', "\\\\")
    );
    let before = project.tx0_with_input(&["hook", "--before"], payload.as_bytes());
    assert_eq!(before.code, Some(0), "{before:?}");
    project.write("app.js", EXPRESS);
    let hook = project.tx0_with_input(&["hook"], payload.as_bytes());
    // Hints reach a client as additionalContext of the hook's JSON.
    let text = if hook.stdout.starts_with('{') {
        let reply = common::json(hook.stdout.trim());
        common::str_at(&reply, "hookSpecificOutput.additionalContext").to_owned()
    } else {
        format!("{}{}", hook.stdout, hook.stderr)
    };
    let line = text
        .lines()
        .find(|l| l.contains("tx0/ts:request-value-in-page"))
        .unwrap_or_else(|| panic!("{hook:?}"));
    assert_eq!(
        text.matches("tx0/ts:request-value-in-page").count(),
        1,
        "an awaited object is sent as JSON: {text}"
    );
    let id = line.split_whitespace().next().unwrap().to_owned();
    let explain = project.tx0(&["explain", &id]);
    assert_eq!(explain.code, Some(0), "{explain:?}");
    assert!(explain.stdout.contains("request-value-in-page"), "{}", explain.stdout);
    let suppress = project.tx0(&["suppress", &id, "--reason", "the name is escaped by the template layer"]);
    assert_eq!(suppress.code, Some(0), "{suppress:?}");
    let explain = alone(&project, &["explain", &id]);
    assert!(explain.code != Some(0) || !explain.stdout.contains("finding "), "suppressed now: {explain:?}");
}

#[test]
fn the_ids_of_hints_from_check_changed_the_daemon_answers_work() {
    if !common::have_git() {
        return;
    }
    let project = Project::new();
    project.write("app.js", "const express = require(\"express\");\n");
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "T"],
        &["config", "user.email", "t@e.x"],
        &["add", "."],
        &["commit", "-q", "-m", "a"],
    ] {
        project.git(args);
    }
    let _daemon = start(&project, "5m");
    project.write("app.js", EXPRESS);
    let changed = project.tx0(&["check", "--changed", "--hints", "--format", "agent", "--timings"]);
    assert!(answered(&changed), "{changed:?}");
    let line = changed
        .stdout
        .lines()
        .find(|l| l.contains("tx0/ts:request-value-in-page"))
        .unwrap_or_else(|| panic!("{changed:?}"));
    let id = line.split_whitespace().next().unwrap().to_owned();
    let explain = project.tx0(&["explain", &id]);
    assert_eq!(explain.code, Some(0), "{explain:?}");
    let suppress = project.tx0(&["suppress", &id, "--reason", "the name is escaped by the template layer"]);
    assert_eq!(suppress.code, Some(0), "{suppress:?}");
}
