//! Tree dumps of sample scripts. Each `snapshots/<name>.sh` has its expected dump in
//! `snapshots/<name>.tree`. After an intended change, `TX0_BLESS=1 cargo test --test
//! snapshots` rewrites the dumps, and the diff shows what changed.

use std::fs;
use std::path::Path;

#[test]
fn snapshots() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let bless = std::env::var_os("TX0_BLESS").is_some();
    let mut inputs: Vec<_> = fs::read_dir(&dir)
        .expect("read the snapshot directory")
        .map(|entry| entry.expect("read a snapshot entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sh"))
        .collect();
    inputs.sort();
    assert!(!inputs.is_empty(), "no snapshots in {}", dir.display());
    let mut stale = Vec::new();
    for input in &inputs {
        let text = fs::read(input).expect("read a snapshot input");
        let tree = tx0_shell::parse(&text);
        assert!(tree.print() == text, "{} does not print back", input.display());
        let expected_path = input.with_extension("tree");
        let actual = tree.dump();
        if bless {
            fs::write(&expected_path, &actual).expect("write a snapshot");
        } else if fs::read_to_string(&expected_path).ok().as_deref() != Some(actual.as_str()) {
            stale.push(input.display().to_string());
        }
    }
    assert!(stale.is_empty(), "snapshots differ, rerun with TX0_BLESS=1 and review the diff: {stale:?}");
}
