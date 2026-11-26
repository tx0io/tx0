#![cfg(target_os = "linux")]

use std::fs;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tx0_sys::watch::{Event, Watcher};
use tx0_testkit::TempDir;

/// Waits for events in a thread, so a missing event fails the test instead of hanging it.
fn next_events(mut watcher: Watcher) -> (Watcher, Vec<Event>) {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let events = watcher.wait().unwrap();
        send.send((watcher, events)).unwrap();
    });
    receive.recv_timeout(Duration::from_secs(5)).expect("an event arrives")
}

#[test]
fn reports_changes_in_watched_directories() {
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("src")).unwrap();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    watcher.watch("").unwrap();
    watcher.watch("src").unwrap();
    assert_eq!(watcher.len(), 2);

    fs::write(dir.path().join("src/main.go"), "package main").unwrap();
    let (watcher, events) = next_events(watcher);
    assert!(events.contains(&Event::Changed { path: "src/main.go".into(), is_dir: false }), "{events:?}");

    fs::create_dir(dir.path().join("new")).unwrap();
    let (_, events) = next_events(watcher);
    assert!(events.contains(&Event::Changed { path: "new".into(), is_dir: true }), "{events:?}");
}

#[test]
fn watching_twice_is_harmless_and_missing_directories_fail() {
    let dir = TempDir::new();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    watcher.watch("").unwrap();
    watcher.watch("").unwrap();
    assert_eq!(watcher.len(), 1);
    assert!(watcher.watch("missing").is_err());
}
