use std::fs;
use std::panic;

use tx0_testkit::{TempDir, snapshot, snapshot_at};

fn panic_message(f: impl FnOnce() + panic::UnwindSafe) -> String {
    let payload = panic::catch_unwind(f).expect_err("expected a panic");
    payload.downcast_ref::<String>().cloned().unwrap_or_default()
}

#[test]
fn matches_the_stored_file() {
    snapshot("greeting", "hello\nsnapshots\n");
}

#[test]
fn update_creates_and_rewrites_files() {
    let dir = TempDir::new();
    let path = dir.path().join("nested/one.snap");
    snapshot_at(&path, "first", true);
    assert_eq!(fs::read_to_string(&path).unwrap(), "first");
    snapshot_at(&path, "second", true);
    assert_eq!(fs::read_to_string(&path).unwrap(), "second");
    snapshot_at(&path, "second", false);
}

#[test]
fn missing_file_fails_without_update() {
    let dir = TempDir::new();
    let path = dir.path().join("missing.snap");
    let message = panic_message(|| snapshot_at(&path, "text", false));
    assert!(message.contains("does not exist"), "{message}");
    assert!(message.contains("TX0_UPDATE_SNAPSHOTS=1"));
    assert!(!path.exists());
}

#[test]
fn difference_is_shown_line_by_line() {
    let dir = TempDir::new();
    let path = dir.path().join("diff.snap");
    let expected = (0..20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n") + "\n";
    fs::write(&path, &expected).unwrap();
    let actual = expected.replace("line 10\n", "line ten\n").replace("line 2\n", "");
    let message = panic_message(|| snapshot_at(&path, &actual, false));
    let diff = message.split_once('\n').unwrap().1;
    assert_eq!(
        diff,
        "  line 0\n  line 1\n- line 2\n  line 3\n  line 4\n  line 5\n  ...\n  line 7\n  line 8\n  line 9\n\
         - line 10\n+ line ten\n  line 11\n  line 12\n  line 13\n  ...\n"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
}

#[test]
fn trailing_newline_counts() {
    let dir = TempDir::new();
    let path = dir.path().join("newline.snap");
    fs::write(&path, "text\n").unwrap();
    let message = panic_message(|| snapshot_at(&path, "text", false));
    assert!(message.ends_with("  text\n- \n"), "{message:?}");
}

#[test]
fn names_must_be_plain_relative_paths() {
    for name in ["", "../escape", "a//b", "/absolute", "with space", "dot.ted"] {
        let message = panic_message(|| snapshot(name, ""));
        assert!(message.contains("invalid snapshot name"), "{name}: {message}");
    }
}
