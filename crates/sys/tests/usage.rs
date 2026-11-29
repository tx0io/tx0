use std::process::{Command, Stdio};

use tx0_sys::usage::{peak_memory, process_time, run};

/// The test binary itself is a child that exists everywhere: asked for its list of tests,
/// it prints them and exits.
fn child() -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.arg("--list").stdout(Stdio::null());
    command
}

#[test]
fn a_child_is_measured() {
    let usage = run(&mut child()).unwrap();
    assert!(usage.status.success());
    assert!(!usage.wall.is_zero());
    if cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        assert!(usage.peak_rss.unwrap() > 100_000, "{usage:?}");
        assert!(usage.cpu().unwrap() <= usage.wall * 64, "{usage:?}");
    }
}

#[test]
fn failures_are_reported() {
    let usage = run(child().arg("--no-such-flag").stderr(Stdio::null())).unwrap();
    assert!(!usage.status.success());
    assert!(run(&mut Command::new("/nonexistent/tx0-no-such-program")).is_err());
}

#[test]
fn this_process_is_measured() {
    if cfg!(target_os = "linux") {
        assert!(peak_memory().unwrap() > 100_000);
        let (user, system) = process_time().unwrap();
        assert!(user + system < std::time::Duration::from_secs(3600));
    }
}
