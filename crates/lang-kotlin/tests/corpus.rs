//! Real code: every file gives a valid tree that prints back to it, and the share of files
//! with syntax errors is reported, with the first error of the first files that have any,
//! for one or more directories separated by `:`:
//!
//! ```text
//! TX0_KOTLIN_CORPUS=~/src/kotlinx.coroutines cargo test --release --test corpus -- --ignored --nocapture
//! ```

mod support;

use std::fs;
use std::path::Path;

#[test]
#[ignore = "needs TX0_KOTLIN_CORPUS"]
fn corpus_parses() {
    let limit: usize = std::env::var("TX0_SHOW").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    for root in support::roots("TX0_KOTLIN_CORPUS") {
        let mut paths = Vec::new();
        support::sources(Path::new(&root), &mut paths);
        let (mut failed, mut errors, mut bytes) = (0usize, 0usize, 0usize);
        let mut shown = 0;
        for path in &paths {
            let Ok(text) = fs::read(path) else { continue };
            bytes += text.len();
            let tree = support::check(&text);
            if tree.errors().is_empty() {
                continue;
            }
            failed += 1;
            errors += tree.errors().len();
            if shown < limit {
                shown += 1;
                let error = &tree.errors()[0];
                let line = text[..error.range.start as usize].split(|&b| b == b'\n').count();
                println!("{}:{line}: {}", path.display(), error.message);
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let (rate, megabytes) = (failed as f64 * 100.0 / paths.len().max(1) as f64, bytes as f64 / 1e6);
        println!(
            "{root}: {} files, {megabytes:.1} MB, {failed} with errors ({rate:.2} %), {errors} errors",
            paths.len()
        );
    }
}
