//! Real documents from outside the repository. Ignored by default; run it with directories
//! of HTML files or single files, separated by colons:
//!
//! ```text
//! TX0_HTML_CORPUS=~/html:~/spec/source cargo test --release -p tx0-html --test corpus -- --ignored --nocapture
//! ```
//!
//! In directories, files ending in `.html` or `.htm` are read, and those with a language
//! after the extension, as `index.html.en`.
//!
//! Every file must give a valid tree that prints back to it. Files with syntax errors are
//! counted with their first error, and so are ERROR nodes against all nodes. With
//! `TX0_HTML_COUNTS` naming a file, the numbers of start and end tags of each document are
//! written there, for comparison with another parser.

mod support;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tx0_html::kind::{END_TAG, START_TAG};
use tx0_syntax::SyntaxKind;

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "html" || e == "htm")
            || path.file_name().is_some_and(|n| n.to_string_lossy().contains(".html."))
        {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_HTML_CORPUS"]
fn corpus() {
    let root = std::env::var_os("TX0_HTML_CORPUS").expect("TX0_HTML_CORPUS names a directory");
    let mut paths = Vec::new();
    for part in std::env::split_paths(&root) {
        if part.is_file() {
            paths.push(part);
        } else {
            files(&part, &mut paths);
        }
    }
    let (mut with_errors, mut bytes, mut nodes, mut error_nodes) = (0, 0, 0, 0);
    let start = Instant::now();
    let mut counts = String::new();
    for path in &paths {
        let Ok(text) = fs::read(path) else { continue };
        bytes += text.len();
        let tree = support::check(&text);
        nodes += tree.nodes().len();
        let of = |kind| tree.nodes().iter().filter(|n| n.kind == kind).count();
        let _ = writeln!(counts, "{}\t{}\t{}", path.display(), of(START_TAG), of(END_TAG));
        error_nodes += tree.nodes().iter().filter(|n| n.kind == SyntaxKind::ERROR).count();
        if let Some(error) = tree.errors().first() {
            with_errors += 1;
            if std::env::var_os("TX0_VERBOSE").is_some() {
                println!("{}: {error}", path.display());
            }
        }
    }
    if let Some(out) = std::env::var_os("TX0_HTML_COUNTS") {
        fs::write(out, counts).expect("write the counts");
    }
    println!(
        "{} files, {} MB, {with_errors} with syntax errors, {error_nodes} error nodes of {nodes}, {:.2?}",
        paths.len(),
        bytes / 1_000_000,
        start.elapsed()
    );
}
