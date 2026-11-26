//! Real code from outside the repository. Ignored by default; run it with a directory of
//! Go sources, such as the `src` directory of a Go distribution:
//!
//! ```text
//! TX0_GO_CORPUS=/usr/local/go/src cargo test --release --test corpus -- --ignored --nocapture
//! ```
//!
//! Every file must give a valid tree that prints back to it. Files with syntax errors are
//! listed; a Go distribution has a few dozen on purpose, all under `testdata`.

mod support;

use std::fs;
use std::path::{Path, PathBuf};

fn go_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            go_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "go") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_GO_CORPUS"]
fn corpus() {
    let root = std::env::var_os("TX0_GO_CORPUS").expect("TX0_GO_CORPUS names a directory");
    let mut files = Vec::new();
    go_files(Path::new(&root), &mut files);
    let mut with_errors = 0;
    for path in &files {
        let Ok(text) = fs::read(path) else { continue };
        let tree = support::check(&text);
        if let Some(error) = tree.errors().first() {
            with_errors += 1;
            println!("{}: {error}", path.display());
        }
    }
    println!("{} files, {with_errors} with syntax errors", files.len());
}
