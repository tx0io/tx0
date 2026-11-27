//! Agreement with the Java compiler's parser: a file it accepts must parse without errors
//! and give a tree of the same shape, and a file it rejects must give errors. See
//! `support/reference.rs` for how the compiler is run; without `java`, the tests say so and
//! pass.
//!
//! Generated programs are checked on every run. Real code is checked on request, with one
//! or more directories separated by `:`; known disagreements are listed with their reasons
//! in `tests/reference/disagreements.txt`:
//!
//! ```text
//! TX0_JAVA_CORPUS=~/src/jdk:~/src/guava cargo test --release --test differential -- --ignored --nocapture
//! ```

mod support;

use std::fs;
use std::path::{Path, PathBuf};

use support::generate::Program;
use support::reference;
use tx0_testkit::TempDir;

#[test]
fn generated_programs_agree_with_javac() {
    let dir = TempDir::new();
    let mut paths = Vec::new();
    for seed in 0..tx0_testkit::cases(300) {
        let path = dir.path().join(format!("program{seed}.java"));
        fs::write(&path, Program::random(seed).render(seed)).expect("write a program");
        paths.push(path);
    }
    let verdicts = match reference::verdicts(&paths, false) {
        Ok(verdicts) => verdicts,
        Err(reason) => {
            println!("skipped: {reason}");
            return;
        }
    };
    for (path, verdict) in paths.iter().zip(&verdicts) {
        let text = fs::read(path).expect("read a program");
        assert!(!verdict.rejected, "javac rejects {}: {}", path.display(), verdict.message);
        let tree = support::check(&text);
        assert!(tree.errors().is_empty(), "{}:\n{}", path.display(), support::error_list(&tree));
        assert_eq!(reference::shape(&tree), verdict.shape, "{}", path.display());
    }
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if !name.starts_with('.') {
                sources(&path, out);
            }
        } else if name.ends_with(".java") {
            out.push(path);
        }
    }
}

/// Paths of known disagreements, each with the reason on its line after `#`.
fn known_disagreements() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference/disagreements.txt");
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

#[test]
#[ignore = "needs TX0_JAVA_CORPUS"]
fn corpus_agrees_with_javac() {
    let roots = std::env::var("TX0_JAVA_CORPUS").expect("TX0_JAVA_CORPUS names directories");
    let known = known_disagreements();
    let mut unexplained = Vec::new();
    for root in roots.split(':').filter(|root| !root.is_empty()) {
        let mut paths = Vec::new();
        sources(Path::new(root), &mut paths);
        // The compiler reads text; bytes that are not UTF-8 would be compared as different
        // inputs, so such files are left out.
        paths.retain(|path| fs::read(path).is_ok_and(|bytes| std::str::from_utf8(&bytes).is_ok()));
        let verdicts = match reference::verdicts(&paths, true) {
            Ok(verdicts) => verdicts,
            Err(reason) => {
                println!("skipped: {reason}");
                return;
            }
        };
        let (mut rejected, mut false_errors, mut missed_errors, mut shapes, mut explained) = (0, 0, 0, 0, 0);
        for (path, verdict) in paths.iter().zip(&verdicts) {
            let text = fs::read(path).expect("read a source file");
            let tree = support::check(&text);
            rejected += usize::from(verdict.rejected);
            let ours = tree.errors().first();
            let shown = path.to_string_lossy();
            let agrees = verdict.rejected == ours.is_some()
                && (verdict.rejected || reference::shape_hash(&reference::shape(&tree)) == verdict.shape);
            if agrees {
                continue;
            }
            if known.iter().any(|known| shown.ends_with(known.as_str())) {
                explained += 1;
                continue;
            }
            if verdict.rejected && ours.is_none() {
                missed_errors += 1;
                unexplained.push(format!("accepted, but rejected by javac: {shown}: {}", verdict.message));
            } else if ours.is_some() && !verdict.rejected {
                false_errors += 1;
                unexplained.push(format!("rejected, but accepted by javac: {shown}: {}", ours.unwrap()));
            } else {
                shapes += 1;
                unexplained.push(format!("different shape: {shown}"));
            }
        }
        let agreeing = paths.len() - false_errors - missed_errors - shapes - explained;
        #[allow(clippy::cast_precision_loss)]
        let share = agreeing as f64 * 100.0 / paths.len().max(1) as f64;
        println!(
            "{root}: {} files, {} accepted and {rejected} rejected by javac; {false_errors} wrongly rejected, \
             {missed_errors} wrongly accepted, {shapes} of another shape, {explained} known; {share:.2} % agree",
            paths.len(),
            paths.len() - rejected,
        );
    }
    for line in &unexplained {
        println!("{line}");
    }
    assert!(unexplained.is_empty(), "{} disagreements with javac", unexplained.len());
}

/// Prints both shapes of one file, to find where they differ:
///
/// ```text
/// TX0_JAVA_FILE=Foo.java cargo test --test differential -- --ignored --nocapture
/// ```
#[test]
#[ignore = "needs TX0_JAVA_FILE"]
fn compare_one_file() {
    let path = PathBuf::from(std::env::var("TX0_JAVA_FILE").expect("TX0_JAVA_FILE names a file"));
    let verdicts = reference::verdicts(std::slice::from_ref(&path), false).expect("run javac");
    let tree = support::check(&fs::read(&path).expect("read the file"));
    println!("javac: {} {}\n{}", verdict_word(verdicts[0].rejected), verdicts[0].message, verdicts[0].shape);
    println!("tx0: {}\n{}", support::error_list(&tree), reference::shape(&tree));
}

fn verdict_word(rejected: bool) -> &'static str {
    if rejected { "rejected" } else { "accepted" }
}
