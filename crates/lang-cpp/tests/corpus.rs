//! Real code on request: the share of files that parse without errors and without ERROR
//! nodes, the share of nodes that are ERROR nodes, and the most common errors, per
//! directory.
//!
//! ```text
//! TX0_CPP_CORPUS=~/src/llvm:~/src/abseil cargo test --release --test corpus -- --ignored --nocapture
//! ```
//!
//! With `TX0_CPP_SHOW=n`, the first errors of `n` files are printed as well.

mod support;

use std::collections::BTreeMap;
use std::fs;

use support::corpus;

#[test]
#[ignore = "needs TX0_CPP_CORPUS"]
fn corpus_parses() {
    let show: usize = std::env::var("TX0_CPP_SHOW").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    for root in corpus::roots("TX0_CPP_CORPUS") {
        let paths = corpus::sources(&root, true);
        let (mut clean, mut without_error_nodes, mut bytes) = (0usize, 0usize, 0usize);
        let (mut error_nodes, mut nodes) = (0usize, 0usize);
        let mut messages: BTreeMap<String, usize> = BTreeMap::new();
        let mut shown = 0;
        for path in &paths {
            let Ok(text) = fs::read(path) else { continue };
            bytes += text.len();
            let tree = support::check(&text);
            clean += usize::from(tree.errors().is_empty());
            let (errors, all) = support::error_nodes(&tree);
            without_error_nodes += usize::from(errors == 0);
            error_nodes += errors;
            nodes += all;
            for error in tree.errors() {
                *messages.entry(error.message.clone()).or_default() += 1;
            }
            if !tree.errors().is_empty() && shown < show {
                shown += 1;
                let error = &tree.errors()[0];
                let line = text[..error.range.start as usize].split(|&b| b == b'\n').count();
                println!("{}:{line}: {}", path.display(), error.message);
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let share = |count: usize, of: usize| count as f64 * 100.0 / of.max(1) as f64;
        #[allow(clippy::cast_precision_loss)]
        let megabytes = bytes as f64 / 1e6;
        println!(
            "{}: {} files, {:.1} MB; {:.2} % without errors, {:.2} % without ERROR nodes; \
             {:.4} % of nodes are ERROR nodes",
            root.display(),
            paths.len(),
            megabytes,
            share(clean, paths.len()),
            share(without_error_nodes, paths.len()),
            share(error_nodes, nodes),
        );
        let mut common: Vec<_> = messages.into_iter().collect();
        common.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (message, count) in common.iter().take(12) {
            println!("  {count:7} {message}");
        }
    }
}
