#![cfg(unix)]

//! The terminal interface, tested from both sides of a pseudo-terminal: this test binary
//! starts itself again on a pseudo-terminal, where `terminal_side` does what a program
//! would, and the tests here play the person at the keyboard.

use std::process::Command;
use std::time::{Duration, Instant};

use tx0_sys::pty::Pty;
use tx0_sys::term::{Terminal, is_interactive};

const CHILD: &str = "TX0_SYS_TERMINAL_SIDE";

/// Runs only when started by the tests below, on a pseudo-terminal.
#[test]
fn terminal_side() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let mut terminal = Terminal::open().unwrap();
    assert!(is_interactive());
    terminal.enable_raw().unwrap();
    let size = terminal.size().unwrap();
    terminal.write_all(format!("size {}x{}\r\n", size.cols, size.rows).as_bytes()).unwrap();
    let waker = terminal.waker();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        waker.wake();
    });
    let mut saw = Vec::new();
    loop {
        let wake = terminal.wait(Some(Duration::from_secs(10))).unwrap();
        assert!(wake.any(), "nothing happened within the timeout");
        if wake.woken {
            terminal.write_all(b"woken\r\n").unwrap();
        }
        if wake.resized {
            let size = terminal.size().unwrap();
            terminal.write_all(format!("resized {}x{}\r\n", size.cols, size.rows).as_bytes()).unwrap();
        }
        if wake.input {
            let mut buffer = [0u8; 64];
            let n = terminal.read(&mut buffer).unwrap();
            saw.extend_from_slice(&buffer[..n]);
            let shown: Vec<String> = buffer[..n].iter().map(|b| format!("{b:02x}")).collect();
            terminal.write_all(format!("read {}\r\n", shown.join(" ")).as_bytes()).unwrap();
            if saw.ends_with(b"q") {
                break;
            }
        }
    }
    terminal.restore().unwrap();
    terminal.write_all(b"restored\n").unwrap();
}

fn start(cols: u16, rows: u16) -> Pty {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", "terminal_side", "--nocapture", "--test-threads=1"]).env(CHILD, "1");
    Pty::spawn(&mut command, cols, rows).unwrap()
}

/// Reads until `wanted` appears in the output, or fails after a while.
fn read_until(pty: &mut Pty, seen: &mut String, wanted: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !seen.contains(wanted) {
        assert!(Instant::now() < deadline, "no `{wanted}` in output:\n{seen}");
        let bytes = pty.read(Duration::from_millis(200)).unwrap();
        seen.push_str(&String::from_utf8_lossy(&bytes));
    }
}

#[test]
fn raw_mode_size_resize_and_wake_ups() {
    let mut pty = start(97, 31);
    let mut seen = String::new();
    read_until(&mut pty, &mut seen, "size 97x31");
    read_until(&mut pty, &mut seen, "woken");

    // In raw mode a key arrives at once, without echo, and Ctrl-C is a byte, not a signal.
    pty.write(b"a").unwrap();
    read_until(&mut pty, &mut seen, "read 61");
    pty.write(&[3]).unwrap();
    read_until(&mut pty, &mut seen, "read 03");
    assert!(!seen.contains("\na"), "typed keys are not echoed:\n{seen}");

    pty.resize(120, 40).unwrap();
    read_until(&mut pty, &mut seen, "resized 120x40");

    pty.write(b"q").unwrap();
    // Restored settings translate newlines again. The line end may come in a later read
    // than the word, so the wait is for both.
    read_until(&mut pty, &mut seen, "restored\r\n");
}

#[test]
fn programs_see_the_size_of_the_pseudo_terminal() {
    let mut command = Command::new("stty");
    command.arg("size");
    let mut pty = Pty::spawn(&mut command, 132, 43).unwrap();
    let mut seen = String::new();
    read_until(&mut pty, &mut seen, "43 132");
}
