#![cfg(any(target_os = "linux", target_os = "macos", windows))]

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
fn removed_directories_stop_being_watched() {
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("gone")).unwrap();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    watcher.watch("").unwrap();
    watcher.watch("gone/").unwrap();
    fs::remove_dir(dir.path().join("gone")).unwrap();
    // The removal is seen from the root, and the watch of `gone` is dropped.
    let mut events = Vec::new();
    while watcher.len() == 2 {
        let (next, batch) = next_events(watcher);
        watcher = next;
        events.extend(batch);
    }
    assert!(events.contains(&Event::Changed { path: "gone".into(), is_dir: true }), "{events:?}");
    assert_eq!(watcher.len(), 1);
}

// Other systems refuse such names, or have none.
#[cfg(target_os = "linux")]
#[test]
fn names_that_are_not_utf8_ask_for_a_rescan() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = TempDir::new();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    watcher.watch("").unwrap();
    fs::write(dir.path().join(OsStr::from_bytes(b"bad-\xff")), "x").unwrap();
    let (_, events) = next_events(watcher);
    assert!(events.contains(&Event::Rescan), "{events:?}");
    assert!(!events.iter().any(|e| matches!(e, Event::Changed { .. })), "{events:?}");
}

#[test]
fn a_new_watcher_is_empty_and_rejects_nul_bytes() {
    let dir = TempDir::new();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    assert!(watcher.is_empty());
    let error = watcher.watch("a\0b").unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    watcher.watch("").unwrap();
    assert!(!watcher.is_empty());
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
