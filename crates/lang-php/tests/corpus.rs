//! Real code from outside the repository, compared with PHP. Ignored by default; run it
//! with a directory of PHP sources:
//!
//! ```text
//! TX0_PHP_CORPUS=~/src/wordpress cargo test --release --test corpus -- --ignored --nocapture
//! ```
//!
//! Every file must give a valid tree that prints back to it. If PHP 8.3 or later can be
//! run (see `support::php`), every file PHP's parser accepts must parse without errors,
//! and every file it rejects must get errors. Without it, files with errors are listed.
//! The speed of parsing all files and the share of tokens in ERROR nodes are reported too.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use support::declarations;
use support::php::{self, Verdict};
use tx0_syntax::SyntaxKind;
use tx0_testkit::TempDir;

fn php_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() && !path.is_symlink() {
            php_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "php") && path.is_file() {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_PHP_CORPUS"]
fn corpus() {
    let root = std::env::var_os("TX0_PHP_CORPUS").expect("TX0_PHP_CORPUS names a directory");
    let mut files = Vec::new();
    php_files(Path::new(&root), &mut files);
    let texts: Vec<Vec<u8>> = files.iter().map(|path| fs::read(path).expect("read a source")).collect();
    let start = Instant::now();
    for text in &texts {
        std::hint::black_box(tx0_php::parse(text));
    }
    #[allow(clippy::cast_precision_loss)]
    let megabytes = texts.iter().map(Vec::len).sum::<usize>() as f64 / 1e6;
    println!(
        "parsed {} files, {megabytes:.1} MB at {:.0} MB/s",
        files.len(),
        megabytes / start.elapsed().as_secs_f64()
    );
    let scratch = TempDir::new();
    let verdicts = php::verdicts(&files, scratch.path());
    let (mut accepted, mut rejected, mut skipped) = (0, 0, 0);
    let (mut tokens, mut error_tokens) = (0usize, 0usize);
    let mut disagreements = Vec::new();
    for (index, (path, text)) in files.iter().zip(&texts).enumerate() {
        let tree = support::check(text);
        tokens += tree.tokens().len();
        error_tokens += tree
            .root()
            .descendants()
            .filter(|node| {
                node.kind() == SyntaxKind::ERROR
                    && node.parent().is_none_or(|p| p.kind() != SyntaxKind::ERROR)
            })
            .map(|node| node.token_ids().len())
            .sum::<usize>();
        let error = tree.errors().first();
        let Some(verdicts) = &verdicts else {
            if let Some(error) = error {
                println!("{}: {error}", path.display());
            }
            continue;
        };
        match (&verdicts[index], error) {
            (Verdict::Accept, None) => accepted += 1,
            (Verdict::Reject(_), Some(_)) => rejected += 1,
            (Verdict::Skip(reason), _) => {
                skipped += 1;
                println!("skipped {}: {reason}", path.display());
            }
            (Verdict::Reject(message), None) => {
                disagreements.push(format!("{}: PHP rejects: {message}", path.display()));
            }
            (Verdict::Accept, Some(error)) => {
                disagreements.push(format!("{}: PHP accepts, here {error}", path.display()));
            }
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let share = error_tokens as f64 / tokens.max(1) as f64 * 100.0;
    println!("{error_tokens} of {tokens} tokens in ERROR nodes ({share:.4} %)");
    compare_declarations(&files, &texts, scratch.path());
    if verdicts.is_none() {
        println!("no PHP 8.3 or later: agreement not checked");
        return;
    }
    for line in &disagreements {
        println!("{line}");
    }
    println!(
        "accepted by both {accepted}, rejected by both {rejected}, skipped {skipped}, disagreements {}",
        disagreements.len()
    );
    assert!(disagreements.is_empty());
}

/// With `TX0_PHP_PARSER` set, compares the declarations found here with those the
/// PHP-Parser library finds, per kind: how many of the library's are found here, and how
/// many files differ in some count.
fn compare_declarations(files: &[PathBuf], texts: &[Vec<u8>], scratch: &Path) {
    let Some(reference) = declarations::reference(files, scratch) else {
        println!("no TX0_PHP_PARSER: declarations not compared");
        return;
    };
    let (mut theirs, mut found, mut extra) = ([0usize; 9], [0usize; 9], [0usize; 9]);
    let mut differing = Vec::new();
    for ((path, text), counts) in files.iter().zip(texts).zip(&reference) {
        let Some(counts) = counts else { continue };
        let ours = declarations::ours(&tx0_php::parse(text));
        for kind in 0..9 {
            theirs[kind] += counts[kind];
            found[kind] += ours[kind].min(counts[kind]);
            extra[kind] += ours[kind].saturating_sub(counts[kind]);
        }
        if ours != *counts {
            differing.push(path.display().to_string());
        }
    }
    for kind in 0..9 {
        println!(
            "{:>16}: {} of {} found, {} more",
            declarations::NAMES[kind],
            found[kind],
            theirs[kind],
            extra[kind]
        );
    }
    println!("files with different counts: {}", differing.len());
    for path in differing.iter().take(20) {
        println!("  {path}");
    }
}
