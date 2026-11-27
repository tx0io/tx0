//! Agreement with the TypeScript compiler's parser: a file it accepts must parse without
//! errors, and a file it rejects must give errors. See `support/reference.rs` for how the
//! compiler is found; without Node or the compiler, the tests say so and pass.
//!
//! Generated programs are checked on every run. Real code is checked on request, with one
//! or more directories separated by `:`; known disagreements are listed with their reasons
//! in `tests/reference/disagreements.txt`:
//!
//! ```text
//! TX0_TS_CORPUS=~/src/vscode:~/src/react cargo test --release --test differential -- --ignored --nocapture
//! ```

mod support;

use std::fs;
use std::path::{Path, PathBuf};

use support::generate::Program;
use support::reference;
use tx0_testkit::TempDir;
use tx0_ts::Dialect;

#[test]
fn generated_programs_agree_with_typescript() {
    let dir = TempDir::new();
    let mut paths = Vec::new();
    for seed in 0..tx0_testkit::cases(300) {
        let (dialect, extension) =
            [(Dialect::TYPESCRIPT, "ts"), (Dialect::TSX, "tsx"), (Dialect::JAVASCRIPT, "js")]
                [usize::try_from(seed % 3).unwrap()];
        let path = dir.path().join(format!("program{seed}.{extension}"));
        fs::write(&path, Program::random(seed, dialect).render(seed)).expect("write a program");
        paths.push(path);
    }
    let verdicts = match reference::verdicts(&paths) {
        Ok(verdicts) => verdicts,
        Err(reason) => {
            println!("skipped: {reason}");
            return;
        }
    };
    for (path, verdict) in paths.iter().zip(&verdicts) {
        let text = fs::read(path).expect("read a program");
        assert!(!verdict.rejected, "the TypeScript parser rejects {}: {}", path.display(), verdict.message);
        let tree = support::check(&text, Dialect::from_path(&path.to_string_lossy()).unwrap());
        assert!(tree.errors().is_empty(), "{}:\n{}", path.display(), support::error_list(&tree));
    }
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if name != "node_modules" && !name.starts_with('.') {
                sources(&path, out);
            }
        } else if Dialect::from_path(&name).is_some() {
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
#[ignore = "needs TX0_TS_CORPUS"]
fn corpus_agrees_with_typescript() {
    let roots = std::env::var("TX0_TS_CORPUS").expect("TX0_TS_CORPUS names directories");
    let known = known_disagreements();
    let mut unexplained = Vec::new();
    for root in roots.split(':').filter(|root| !root.is_empty()) {
        let mut paths = Vec::new();
        sources(Path::new(root), &mut paths);
        // The compiler reads text; bytes that are not UTF-8 would be compared as different
        // inputs, so such files are left out.
        paths.retain(|path| fs::read(path).is_ok_and(|bytes| std::str::from_utf8(&bytes).is_ok()));
        let verdicts = match reference::verdicts(&paths) {
            Ok(verdicts) => verdicts,
            Err(reason) => {
                println!("skipped: {reason}");
                return;
            }
        };
        let (mut rejected, mut false_errors, mut missed_errors, mut explained) = (0, 0, 0, 0);
        for (path, verdict) in paths.iter().zip(&verdicts) {
            let text = fs::read(path).expect("read a source file");
            let dialect = Dialect::from_path(&path.to_string_lossy()).expect("a source file has a dialect");
            let tree = support::check(&text, dialect);
            rejected += usize::from(verdict.rejected);
            let ours = tree.errors().first();
            if verdict.rejected == ours.is_some() {
                continue;
            }
            let shown = path.to_string_lossy();
            if known.iter().any(|known| shown.ends_with(known.as_str())) {
                explained += 1;
                continue;
            }
            if verdict.rejected {
                missed_errors += 1;
                unexplained
                    .push(format!("accepted, but rejected by TypeScript: {shown}: {}", verdict.message));
            } else {
                false_errors += 1;
                unexplained.push(format!("rejected, but accepted by TypeScript: {shown}: {}", ours.unwrap()));
            }
        }
        let agreeing = paths.len() - false_errors - missed_errors - explained;
        #[allow(clippy::cast_precision_loss)]
        let share = agreeing as f64 * 100.0 / paths.len().max(1) as f64;
        println!(
            "{root}: {} files, {} accepted and {rejected} rejected by TypeScript; {false_errors} wrongly \
             rejected, {missed_errors} wrongly accepted, {explained} known; {share:.2} % agree",
            paths.len(),
            paths.len() - rejected,
        );
    }
    for line in &unexplained {
        println!("{line}");
    }
    assert!(unexplained.is_empty(), "{} disagreements with the TypeScript parser", unexplained.len());
}
