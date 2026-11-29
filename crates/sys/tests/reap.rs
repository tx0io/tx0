//! Reaping children, alone in its test binary: reaping collects every ended child of the
//! process, and would take the children of other tests running beside it.

#![cfg(target_os = "linux")]

use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn ended_children_are_collected_once() {
    assert!(tx0_sys::process::reap_each().is_empty(), "no children yet");
    let children: Vec<i32> = (0..3)
        .map(|_| i32::try_from(Command::new("sh").args(["-c", "exit 3"]).spawn().unwrap().id()).unwrap())
        .collect();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut reaped = Vec::new();
    while reaped.len() < children.len() {
        assert!(Instant::now() < deadline, "children not reaped: {reaped:?} of {children:?}");
        reaped.extend(tx0_sys::process::reap_each());
        std::thread::sleep(Duration::from_millis(10));
    }
    reaped.sort_unstable();
    let mut expected = children.clone();
    expected.sort_unstable();
    assert_eq!(reaped, expected);
    assert_eq!(tx0_sys::process::reap(), 0, "each child is collected once");
}
