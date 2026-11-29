//! The daemon serves on Linux only: it answers each request in a forked process. Elsewhere
//! asking for one says that there is none, a hook outside CI (which would start one on
//! Linux) starts nothing that lingers, and commands answer by themselves.

#![cfg(not(target_os = "linux"))]

mod common;

use std::time::Duration;

use common::{Project, Run, json, str_at};

const GO_BAD: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";

#[test]
fn where_there_is_no_daemon_commands_answer_alone() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    let run = project.tx0(&["daemon"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(run.stderr.contains("not supported on this system"), "{}", run.stderr);

    let hook: Run = project.command().args(["hook", "main.go"]).env_remove("CI").output().unwrap().into();
    assert_eq!(hook.code, Some(2), "the hook answers alone: {hook:?}");
    std::thread::sleep(Duration::from_secs(1));
    let sockets: Vec<String> = std::fs::read_dir(project.cache().join("roots"))
        .unwrap()
        .flat_map(|dir| std::fs::read_dir(dir.unwrap().path()).unwrap())
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("daemon-"))
        .collect();
    assert!(sockets.is_empty(), "no daemon was started: {sockets:?}");

    let run: Run =
        project.command().args(["check", "--format", "json"]).env("TX0_DAEMON", "1").output().unwrap().into();
    assert_eq!(run.code, Some(1), "{run:?}");
    let rules: Vec<String> = run.stdout.lines().map(|l| str_at(&json(l), "rule").to_owned()).collect();
    assert_eq!(rules, ["tx0/go:self-assignment"]);
}
