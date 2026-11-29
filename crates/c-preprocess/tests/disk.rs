//! Headers read from the file system rather than from memory: one file under several
//! spellings of its path is one file, on every system, and line endings, byte order marks,
//! spaces and other scripts in names change nothing.

mod support;

use std::fs;
use std::path::Path;

use support::config;
use tx0_c_preprocess::{Session, Unit};
use tx0_testkit::TempDir;

fn write(root: &Path, path: &str, text: &[u8]) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

fn preprocess(root: &Path, main: &str) -> (Session, Unit) {
    let mut session = Session::new();
    let mut config = config("gnu17");
    config.no_std_inc = true;
    let unit = session.preprocess(&config, &root.join(main));
    (session, unit)
}

#[test]
fn one_header_under_several_spellings_is_read_once() {
    let dir = TempDir::new();
    let root = dir.path();
    write(root, "inc/once.h", b"#pragma once\nonce\n");
    write(root, "inc/guarded.h", b"#ifndef G\n#define G\nguarded\n#endif\n");
    write(
        root,
        "main.c",
        b"#include \"inc/once.h\"\n#include \"inc/../inc/once.h\"\n#include \"./inc/once.h\"\n\
          #include \"inc/guarded.h\"\n#include \"inc/./guarded.h\"\nend\n",
    );
    let (session, unit) = preprocess(root, "main.c");
    assert_eq!(unit.text(&session), "once guarded end");
    assert_eq!(unit.stats.once_skips, 2);
}

/// A header reached through a symbolic link is the file it links to. Windows needs a
/// privilege for links; without it there is nothing to check.
#[test]
fn a_header_through_a_link_is_the_file_it_links_to() {
    let dir = TempDir::new();
    let root = dir.path();
    write(root, "real/once.h", b"#pragma once\nonce\n");
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(root.join("real"), root.join("alias")).is_ok();
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_dir(root.join("real"), root.join("alias")).is_ok();
    if !linked {
        eprintln!("no symbolic links here; skipped");
        return;
    }
    write(root, "main.c", b"#include \"real/once.h\"\n#include \"alias/once.h\"\nend\n");
    let (session, unit) = preprocess(root, "main.c");
    assert_eq!(unit.text(&session), "once end");
}

#[test]
fn line_endings_and_byte_order_marks_do_not_change_the_tokens() {
    let dir = TempDir::new();
    let root = dir.path();
    write(root, "lf.h", b"#define A 1\nint a = A;\n");
    write(root, "crlf.h", b"#define B 2\r\nint b = \\\r\n  B;\r\n");
    write(root, "bom.h", b"\xEF\xBB\xBF#define C 3\nint c = C;\n");
    write(root, "main.c", b"#include \"lf.h\"\r\n#include \"crlf.h\"\r\n#include \"bom.h\"\r\n");
    let (session, unit) = preprocess(root, "main.c");
    assert_eq!(unit.text(&session), "int a = 1 ; int b = 2 ; int c = 3 ;");
}

#[test]
fn directories_with_spaces_and_other_scripts_are_searched() {
    let dir = TempDir::new();
    let root = dir.path().join("Projekt mit Leerzeichen ✓");
    write(&root, "include dir/ヘッダ.h", b"found\n");
    write(
        &root,
        "main.c",
        b"#include \"include dir/\xE3\x83\x98\xE3\x83\x83\xE3\x83\x80.h\"\n#include <missing.h>\n",
    );
    let (session, unit) = preprocess(&root, "main.c");
    assert!(unit.text(&session).starts_with("found"), "{}", unit.text(&session));
}

/// Windows takes either separator in an include; elsewhere a backslash is part of a name.
#[cfg(windows)]
#[test]
fn backslashes_separate_directories_in_includes_on_windows() {
    let dir = TempDir::new();
    let root = dir.path();
    write(root, "inc/once.h", b"#pragma once\nonce\n");
    write(root, "main.c", b"#include \"inc\\once.h\"\n#include \"inc/once.h\"\nend\n");
    let (session, unit) = preprocess(root, "main.c");
    assert_eq!(unit.text(&session), "once end");
}
