//! Real documents from outside the repository. Ignored by default; run it with
//! directories of XML files, separated by colons:
//!
//! ```text
//! TX0_XML_CORPUS=~/xml cargo test --release -p tx0-xml --test corpus -- --ignored --nocapture
//! ```
//!
//! Files ending in `.xml`, `.xsd`, `.xsl`, `.svg`, `.csproj`, `.props` and `.targets` are
//! read. Every file must give a valid tree that prints back to it. Files with syntax errors
//! are counted with their first error, and so are ERROR nodes against all nodes. With
//! `TX0_XML_COUNTS` naming a file, the number of elements of each document is written
//! there, for comparison with another parser.

mod support;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tx0_syntax::SyntaxKind;
use tx0_xml::kind::ELEMENT;

const EXTENSIONS: &[&str] = &["xml", "xsd", "xsl", "svg", "csproj", "props", "targets"];

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| EXTENSIONS.iter().any(|x| e == *x)) {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_XML_CORPUS"]
fn corpus() {
    let root = std::env::var_os("TX0_XML_CORPUS").expect("TX0_XML_CORPUS names a directory");
    let mut paths = Vec::new();
    for part in std::env::split_paths(&root) {
        files(&part, &mut paths);
    }
    let (mut with_errors, mut bytes, mut nodes, mut error_nodes) = (0, 0, 0, 0);
    let mut counts = String::new();
    let start = Instant::now();
    for path in &paths {
        let Ok(text) = fs::read(path) else { continue };
        bytes += text.len();
        let tree = support::check(&text);
        nodes += tree.nodes().len();
        error_nodes += tree.nodes().iter().filter(|n| n.kind == SyntaxKind::ERROR).count();
        let elements = tree.nodes().iter().filter(|n| n.kind == ELEMENT).count();
        let _ = writeln!(counts, "{}\t{elements}", path.display());
        if let Some(error) = tree.errors().first() {
            with_errors += 1;
            if std::env::var_os("TX0_VERBOSE").is_some() {
                println!("{}: {error}", path.display());
            }
        }
    }
    if let Some(out) = std::env::var_os("TX0_XML_COUNTS") {
        fs::write(out, counts).expect("write the counts");
    }
    println!(
        "{} files, {} MB, {with_errors} with syntax errors, {error_nodes} error nodes of {nodes}, {:.2?}",
        paths.len(),
        bytes / 1_000_000,
        start.elapsed()
    );
}
