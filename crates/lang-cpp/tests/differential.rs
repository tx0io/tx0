//! Agreement with clang: the functions and classes clang sees defined are the ones the
//! tree defines, at the same lines. See `support/reference.rs` for how clang is asked;
//! without it, the tests say so and pass.
//!
//! Generated programs are checked on every run, and must agree completely. Real code is
//! checked on request, with one or more directories separated by `:` and, if needed, more
//! flags for clang in `TX0_CPP_CLANG_FLAGS`, such as include paths. With
//! `TX0_CPP_EVERY=n`, only every n-th file is checked, and with `TX0_CPP_SHOW=n`, the
//! first n definitions we miss are listed:
//!
//! ```text
//! TX0_CPP_ORACLE=~/src/abseil cargo test --release --test differential -- --ignored --nocapture
//! ```
//!
//! The recall is reported over all files and over the files clang parsed without errors.
//! Files in real projects often include generated headers or headers of other projects
//! that are not there, and clang then sees less than is written; the tree sees what is
//! written, whatever the headers hold.

mod support;

use std::fs;
use std::path::PathBuf;

use support::generate::Program;
use support::reference::{self, Comparison};
use support::{corpus, error_nodes};
use tx0_testkit::TempDir;

#[test]
fn generated_programs_agree_with_clang() {
    if let Err(reason) = reference::available() {
        println!("skipped: {reason}");
        return;
    }
    let dir = TempDir::new();
    let mut paths = Vec::new();
    for seed in 0..tx0_testkit::cases(100) {
        let path = dir.path().join(format!("program{seed}.cpp"));
        fs::write(&path, Program::random(seed).render(seed)).expect("write a program");
        paths.push(path);
    }
    let verdicts = reference::verdicts(&paths, &reference::default_flags());
    for (path, verdict) in paths.iter().zip(&verdicts) {
        let text = fs::read(path).expect("read a program");
        assert_eq!(verdict.errors, Some(0), "clang rejects\n{}", String::from_utf8_lossy(&text));
        let tree = support::check(&text);
        assert!(tree.errors().is_empty(), "{}:\n{}", path.display(), support::error_list(&tree));
        let (comparison, missed) = reference::compare(verdict, &reference::definitions(&tree));
        assert!(missed.is_empty(), "{}: missed {missed:?}", path.display());
        assert!(comparison.functions > 0 || comparison.classes > 0 || verdict.definitions.is_empty());
    }
}

#[test]
#[ignore = "needs TX0_CPP_ORACLE"]
fn corpus_agrees_with_clang() {
    if let Err(reason) = reference::available() {
        println!("skipped: {reason}");
        return;
    }
    let mut flags = reference::default_flags();
    flags.extend(
        std::env::var("TX0_CPP_CLANG_FLAGS").unwrap_or_default().split_whitespace().map(str::to_owned),
    );
    let every: usize = std::env::var("TX0_CPP_EVERY").ok().and_then(|n| n.parse().ok()).unwrap_or(1).max(1);
    let show: usize = std::env::var("TX0_CPP_SHOW").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    for root in corpus::roots("TX0_CPP_ORACLE") {
        let paths: Vec<PathBuf> = corpus::sources(&root, true).into_iter().step_by(every).collect();
        let verdicts = reference::verdicts(&paths, &flags);
        let (mut all, mut clean) = (Comparison::default(), Comparison::default());
        let (mut clean_files, mut parsed, mut shown) = (0usize, 0usize, 0usize);
        let (mut errors, mut nodes) = (0usize, 0usize);
        for (path, verdict) in paths.iter().zip(&verdicts) {
            let Some(clang_errors) = verdict.errors else { continue };
            parsed += 1;
            let text = fs::read(path).expect("read a source file");
            let tree = support::check(&text);
            let (file_errors, file_nodes) = error_nodes(&tree);
            errors += file_errors;
            nodes += file_nodes;
            let (comparison, missed) = reference::compare(verdict, &reference::definitions(&tree));
            all.add(comparison);
            if clang_errors == 0 {
                clean_files += 1;
                clean.add(comparison);
            }
            for (what, line, name) in missed {
                if shown < show {
                    shown += 1;
                    println!("  missed {what:?} {name} at {}:{line}", path.display());
                }
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let percent = |part: usize, whole: usize| part as f64 * 100.0 / whole.max(1) as f64;
        println!(
            "{}: {} files, {parsed} parsed by clang, {clean_files} without errors",
            root.display(),
            paths.len()
        );
        for (label, c) in [("all files", all), ("files clang parsed without errors", clean)] {
            println!(
                "  {label}: functions {} of {} ({:.2} %), classes {} of {} ({:.2} %)",
                c.functions_found,
                c.functions,
                percent(c.functions_found, c.functions),
                c.classes_found,
                c.classes,
                percent(c.classes_found, c.classes),
            );
        }
        println!("  ERROR nodes: {:.4} % of nodes", percent(errors, nodes));
    }
}
