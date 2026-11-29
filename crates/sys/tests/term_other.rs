//! Where there is no terminal interface (Windows), every part of it says so, and the parts
//! a program calls on its way out do no harm.

#![cfg(not(unix))]

use std::io::ErrorKind;

use tx0_sys::term::{Terminal, columns, is_interactive, restore_saved};

#[test]
fn the_terminal_interface_refuses_and_its_exits_are_harmless() {
    assert_eq!(Terminal::open().unwrap_err().kind(), ErrorKind::Unsupported);
    assert!(!is_interactive());
    assert_eq!(columns(), None);
    restore_saved().unwrap();
}
