//! Real code, on request: every file of the directories in `TX0_CSHARP_CORPUS`, separated
//! by `:`, must keep the invariants of every tree, and the share of files with syntax
//! errors is reported with the first errors, so that a change to the grammar can be
//! judged on code nobody wrote for the tests.
//!
//! ```text
//! TX0_CSHARP_CORPUS=~/src/roslyn cargo test --release --test corpus -- --ignored --nocapture
//! ```

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "cs") {
            out.push(path);
        }
    }
}

fn line_of(text: &[u8], offset: u32) -> usize {
    text[..offset as usize].split(|&b| b == b'\n').count()
}

#[test]
#[ignore = "needs TX0_CSHARP_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_CSHARP_CORPUS").expect("TX0_CSHARP_CORPUS names directories");
    let show: usize = std::env::var("TX0_SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(40);
    let mut shown = 0;
    let mut messages: BTreeMap<String, usize> = BTreeMap::new();
    for root in roots.split(':').filter(|root| !root.is_empty()) {
        let mut paths = Vec::new();
        sources(Path::new(root), &mut paths);
        let (mut bad, mut errors, mut bytes) = (0u32, 0, 0usize);
        for path in &paths {
            let Ok(text) = fs::read(path) else { continue };
            bytes += text.len();
            let tree = support::check(&text);
            if tree.errors().is_empty() {
                continue;
            }
            bad += 1;
            errors += tree.errors().len();
            for error in tree.errors() {
                *messages.entry(error.message.clone()).or_default() += 1;
            }
            if shown < show {
                shown += 1;
                let error = &tree.errors()[0];
                let line = line_of(&text, error.range.start);
                let source = String::from_utf8_lossy(&text);
                let context = source.lines().nth(line - 1).unwrap_or("").trim();
                println!("{}:{line}: {}\n    {context}", path.display(), error.message);
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let share = 100.0 * f64::from(bad) / paths.len().max(1) as f64;
        #[allow(clippy::cast_precision_loss)]
        let megabytes = bytes as f64 / 1e6;
        println!(
            "{root}: {} files, {megabytes:.1} MB, {bad} with errors ({share:.2} %), {errors} errors",
            paths.len()
        );
    }
    let mut common: Vec<_> = messages.into_iter().collect();
    common.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    for (message, count) in common.iter().take(20) {
        println!("{count:6} {message}");
    }
}
