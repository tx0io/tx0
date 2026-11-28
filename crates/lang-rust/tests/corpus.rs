//! Real code from outside the repository. Ignored by default; run it with one or more
//! directories of Rust sources, separated by `:`:
//!
//! ```text
//! TX0_RUST_CORPUS=~/src/tokio:~/src/serde cargo test --release --test corpus -- --ignored --nocapture
//! ```
//!
//! Every file must give a valid tree that prints back to it. Files with syntax errors are
//! listed with their first error, and the share of tokens inside ERROR nodes is printed.

mod support;

use std::fs;
use std::path::{Path, PathBuf};

use std::fmt::Write as _;

use tx0_rust::kind::{ENUM, FN, IMPL, STRUCT, TRAIT, UNION};
use tx0_syntax::SyntaxKind;

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_RUST_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_RUST_CORPUS").expect("TX0_RUST_CORPUS names directories");
    let mut files = Vec::new();
    for root in roots.split(':') {
        rust_files(Path::new(root), &mut files);
    }
    let (mut with_errors, mut tokens, mut in_errors, mut bytes) = (0, 0usize, 0usize, 0usize);
    // With `TX0_RUST_COUNTS`, the numbers of functions, structs and unions, enums, traits and
    // implementations in each file are written there, to compare with the compiler's.
    let counts_path = std::env::var_os("TX0_RUST_COUNTS");
    let mut counts = String::new();
    for path in &files {
        let Ok(text) = fs::read(path) else { continue };
        bytes += text.len();
        let tree = support::check(&text);
        tokens += tree.tokens().len();
        in_errors += tree
            .root()
            .descendants()
            .filter(|node| node.kind() == SyntaxKind::ERROR)
            .filter(|node| node.parent().is_none_or(|parent| parent.kind() != SyntaxKind::ERROR))
            .map(|node| node.tokens().count())
            .sum::<usize>();
        if counts_path.is_some() {
            let count = |kinds: &[SyntaxKind]| {
                tree.root().descendants().filter(|n| kinds.contains(&n.kind())).count()
            };
            let _ = writeln!(
                counts,
                "{} {} {} {} {} {}",
                path.display(),
                count(&[FN]),
                count(&[STRUCT, UNION]),
                count(&[ENUM]),
                count(&[TRAIT]),
                count(&[IMPL])
            );
        }
        if let Some(error) = tree.errors().first() {
            with_errors += 1;
            println!("{}: {error}", path.display());
        }
    }
    if let Some(path) = counts_path {
        fs::write(path, counts).expect("write the counts");
    }
    println!(
        "{} files, {bytes} bytes, {with_errors} with syntax errors, {in_errors} of {tokens} tokens in ERROR nodes",
        files.len()
    );
}
