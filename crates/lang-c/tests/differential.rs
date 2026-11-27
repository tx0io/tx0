//! Agreement with GCC: on files it accepts, the tree has no errors, and the functions it
//! sees defined are the ones the tree defines, at the same lines. See
//! `support/reference.rs` for how GCC is asked; without `gcc`, the tests say so and pass.
//!
//! Generated programs are checked on every run. Real code is checked on request, with one
//! or more directories separated by `:` and the flags GCC needs for them, such as include
//! paths. With `TX0_C_EVERY=n`, only every n-th file is checked, and with `TX0_C_SHOW=n`,
//! the first n disagreements are listed:
//!
//! ```text
//! TX0_C_ORACLE=~/src/sqlite-amalgamation TX0_C_FLAGS="-std=gnu17" \
//!     cargo test --release --test differential -- --ignored --nocapture
//! ```
//!
//! Definitions are compared by the line of their name. The recall counts GCC's
//! definitions that the tree has, and lists separately those a macro makes, whose name
//! does not appear on their line, such as the functions of `SYSCALL_DEFINE1(...) { ... }`;
//! the tree has a definition there only if the macro is followed by a body. The precision
//! counts the tree's definitions that GCC has, among those on lines its preprocessor kept;
//! the tree also parses branches of conditional directives that GCC did not compile, and
//! their definitions are counted apart.

mod support;

use std::fs;
use std::path::PathBuf;

use support::generate::Program;
use support::{corpus, reference};
use tx0_testkit::TempDir;

#[test]
fn generated_programs_agree_with_gcc() {
    if let Err(reason) = reference::available() {
        println!("skipped: {reason}");
        return;
    }
    let dir = TempDir::new();
    let mut paths = Vec::new();
    for seed in 0..tx0_testkit::cases(200) {
        let path = dir.path().join(format!("program{seed}.c"));
        fs::write(&path, Program::random(seed).render(seed)).expect("write a program");
        paths.push(path);
    }
    let flags = vec!["-std=gnu17".to_owned()];
    let verdicts = reference::verdicts(&paths, &flags, dir.path());
    for (path, verdict) in paths.iter().zip(&verdicts) {
        let text = fs::read(path).expect("read a program");
        assert!(verdict.accepted, "gcc rejects {}: {}", path.display(), verdict.message);
        let tree = support::check(&text);
        assert!(tree.errors().is_empty(), "{}:\n{}", path.display(), support::error_list(&tree));
        let comparison = reference::compare(&text, verdict, &reference::definitions(&tree));
        assert!(
            comparison.missed.is_empty() && comparison.extra.is_empty(),
            "{}: missed {:?}, extra {:?}",
            path.display(),
            comparison.missed,
            comparison.extra
        );
    }
}

#[test]
#[ignore = "needs TX0_C_ORACLE"]
fn corpus_agrees_with_gcc() {
    if let Err(reason) = reference::available() {
        println!("skipped: {reason}");
        return;
    }
    let flags: Vec<String> =
        std::env::var("TX0_C_FLAGS").unwrap_or_default().split_whitespace().map(str::to_owned).collect();
    let every: usize = std::env::var("TX0_C_EVERY").ok().and_then(|n| n.parse().ok()).unwrap_or(1).max(1);
    let show: usize = std::env::var("TX0_C_SHOW").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    let scratch = TempDir::new();
    for root in corpus::roots("TX0_C_ORACLE") {
        let paths: Vec<PathBuf> = corpus::sources(&root, false).into_iter().step_by(every).collect();
        let verdicts = reference::verdicts(&paths, &flags, scratch.path());
        let mut total = reference::Comparison::default();
        let (mut accepted, mut clean, mut shown) = (0usize, 0usize, 0usize);
        for (path, verdict) in paths.iter().zip(&verdicts) {
            if !verdict.accepted {
                continue;
            }
            accepted += 1;
            let text = fs::read(path).expect("read a source file");
            let tree = support::check(&text);
            clean += usize::from(tree.errors().is_empty());
            let comparison = reference::compare(&text, verdict, &reference::definitions(&tree));
            if (!comparison.missed.is_empty() || !comparison.extra.is_empty()) && shown < show {
                shown += 1;
                println!("{}: missed {:?}, extra {:?}", path.display(), comparison.missed, comparison.extra);
            }
            total.reference += comparison.reference;
            total.found += comparison.found;
            total.made_by_macros += comparison.made_by_macros;
            total.made_by_macros_found += comparison.made_by_macros_found;
            total.ours_active += comparison.ours_active;
            total.ours_confirmed += comparison.ours_confirmed;
            total.ours_inactive += comparison.ours_inactive;
        }
        #[allow(clippy::cast_precision_loss)]
        let percent = |part: usize, whole: usize| part as f64 * 100.0 / whole.max(1) as f64;
        let visible = total.reference - total.made_by_macros;
        let visible_found = total.found - total.made_by_macros_found;
        println!(
            "{}: {} files, {accepted} accepted by gcc, of which {clean} ({:.2} %) parse without errors",
            root.display(),
            paths.len(),
            percent(clean, accepted),
        );
        println!(
            "  definitions: gcc {}, found {} ({:.2} %); written out {visible}, found {visible_found} ({:.2} %); \
             made by macros {}, found {}",
            total.reference,
            total.found,
            percent(total.found, total.reference),
            percent(visible_found, visible),
            total.made_by_macros,
            total.made_by_macros_found,
        );
        println!(
            "  precision: {} of our {} definitions on active lines are gcc's ({:.2} %); {} more in inactive code",
            total.ours_confirmed,
            total.ours_active,
            percent(total.ours_confirmed, total.ours_active),
            total.ours_inactive,
        );
    }
}
