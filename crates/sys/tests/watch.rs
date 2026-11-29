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

/// Collects what `pending` reports until `wanted` is among it, polling for a few seconds:
/// on macOS and Windows the system delivers changes on a thread of its own, a moment later.
fn pending_until(watcher: &mut Watcher, wanted: &Event) -> Vec<Event> {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut events = Vec::new();
    while !events.contains(wanted) {
        assert!(std::time::Instant::now() < deadline, "no {wanted:?} among {events:?}");
        events.extend(watcher.pending().unwrap());
        thread::sleep(Duration::from_millis(10));
    }
    events
}

#[test]
fn pending_returns_at_once_and_reports_earlier_changes() {
    let dir = TempDir::new();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    watcher.watch("").unwrap();
    let start = std::time::Instant::now();
    assert_eq!(watcher.pending().unwrap(), [], "nothing changed yet");
    assert!(start.elapsed() < Duration::from_secs(1), "pending does not wait");
    fs::write(dir.path().join("a.txt"), "a").unwrap();
    let events = pending_until(&mut watcher, &Event::Changed { path: "a.txt".into(), is_dir: false });
    assert!(events.iter().all(|e| matches!(e, Event::Changed { path, .. } if path == "a.txt")), "{events:?}");
}

#[test]
fn wait_for_gives_up_after_the_timeout_and_returns_a_change_at_once() {
    let dir = TempDir::new();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    watcher.watch("").unwrap();
    let start = std::time::Instant::now();
    let events = watcher.wait_for(Duration::from_millis(200)).unwrap();
    let waited = start.elapsed();
    assert_eq!(events, []);
    assert!(waited >= Duration::from_millis(150), "returned early after {waited:?}");
    assert!(waited < Duration::from_secs(3), "waited {waited:?}");

    let writer = {
        let path = dir.path().join("late.txt");
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            fs::write(path, "late").unwrap();
        })
    };
    let start = std::time::Instant::now();
    let events = watcher.wait_for(Duration::from_secs(10)).unwrap();
    writer.join().unwrap();
    assert!(events.contains(&Event::Changed { path: "late.txt".into(), is_dir: false }), "{events:?}");
    assert!(start.elapsed() < Duration::from_secs(8), "a change ends the wait");
}

#[test]
fn entries_of_directories_that_are_not_watched_are_not_reported() {
    let dir = TempDir::new();
    fs::create_dir_all(dir.path().join("build/deep")).unwrap();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    watcher.watch("").unwrap();
    fs::write(dir.path().join("build/out.o"), "x").unwrap();
    fs::write(dir.path().join("build/deep/out.o"), "x").unwrap();
    fs::write(dir.path().join("marker"), "x").unwrap();
    // Once the marker is seen, the writes before it have been seen as well.
    let events = pending_until(&mut watcher, &Event::Changed { path: "marker".into(), is_dir: false });
    assert!(
        !events.iter().any(|e| matches!(e, Event::Changed { path, .. } if path.starts_with("build/"))),
        "{events:?}"
    );
}

#[test]
fn a_file_cannot_be_watched_as_a_directory() {
    let dir = TempDir::new();
    fs::write(dir.path().join("file.txt"), "x").unwrap();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    assert!(watcher.watch("file.txt").is_err());
    assert!(watcher.is_empty());
}

#[test]
fn the_descriptor_becomes_readable_when_changes_wait() {
    let dir = TempDir::new();
    let mut watcher = Watcher::new(dir.path()).unwrap();
    watcher.watch("").unwrap();
    let fd = watcher.descriptor();
    if cfg!(target_os = "linux") {
        assert!(fd >= 0);
        let idle = tx0_sys::process::wait_readable(&[fd], Some(Duration::from_millis(50))).unwrap();
        assert_eq!(idle, [false]);
        fs::write(dir.path().join("x"), "x").unwrap();
        let ready = tx0_sys::process::wait_readable(&[fd], Some(Duration::from_secs(5))).unwrap();
        assert_eq!(ready, [true]);
        assert!(watcher.wait().unwrap().contains(&Event::Changed { path: "x".into(), is_dir: false }));
    } else {
        assert_eq!(fd, -1, "watching here has no descriptor to wait on");
    }
}
