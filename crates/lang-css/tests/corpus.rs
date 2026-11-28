//! Real stylesheets from outside the repository. Ignored by default; run it with
//! directories of `.css`, `.scss` and `.less` files, separated by colons:
//!
//! ```text
//! TX0_CSS_CORPUS=~/styles cargo test --release -p tx0-css --test corpus -- --ignored --nocapture
//! ```
//!
//! Every file must give a valid tree that prints back to it. Files with syntax errors are
//! counted per dialect, and so are ERROR nodes against all nodes.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tx0_css::Dialect;
use tx0_syntax::SyntaxKind;

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, out);
        } else if support::dialect_of(&path).is_some() {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_CSS_CORPUS"]
fn corpus() {
    let root = std::env::var_os("TX0_CSS_CORPUS").expect("TX0_CSS_CORPUS names a directory");
    let mut paths = Vec::new();
    for part in std::env::split_paths(&root) {
        files(&part, &mut paths);
    }
    let verbose = std::env::var_os("TX0_VERBOSE").is_some();
    for dialect in [Dialect::CSS, Dialect::SCSS, Dialect::LESS] {
        let (mut count, mut with_errors, mut bytes, mut nodes, mut error_nodes) = (0, 0, 0, 0, 0);
        let start = Instant::now();
        for path in paths.iter().filter(|p| support::dialect_of(p) == Some(dialect)) {
            let Ok(text) = fs::read(path) else { continue };
            count += 1;
            bytes += text.len();
            let tree = support::check_in(&text, dialect);
            nodes += tree.nodes().len();
            error_nodes += tree.nodes().iter().filter(|n| n.kind == SyntaxKind::ERROR).count();
            if let Some(error) = tree.errors().first() {
                with_errors += 1;
                if verbose {
                    println!("{}: {error}", path.display());
                }
            }
        }
        println!(
            "{}: {count} files, {} KB, {with_errors} with syntax errors, {error_nodes} error nodes of {nodes}, {:.2?}",
            dialect.language().name,
            bytes / 1000,
            start.elapsed()
        );
    }
}
