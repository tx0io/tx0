//! Real code from outside the repository, compared with `CPython`. Ignored by default; run
//! it with a directory of Python sources and stubs, such as the standard library:
//!
//! ```text
//! TX0_PY_CORPUS=/usr/lib/python3.14 cargo test --release --test corpus -- --ignored --nocapture
//! ```
//!
//! Every file must give a valid tree that prints back to it. If `python3` 3.14 or later is
//! installed, every file `CPython`'s parser accepts must parse without errors, and every
//! file it rejects must get errors. Without it, files with errors are listed. The speed of
//! parsing all files is reported too.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use support::python::{self, Verdict};
use tx0_testkit::TempDir;

fn python_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() && !path.is_symlink() {
            python_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "py" || extension == "pyi")
            && path.is_file()
        {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_PY_CORPUS"]
fn corpus() {
    let root = std::env::var_os("TX0_PY_CORPUS").expect("TX0_PY_CORPUS names a directory");
    let mut files = Vec::new();
    python_files(Path::new(&root), &mut files);
    let texts: Vec<Vec<u8>> = files.iter().map(|path| fs::read(path).expect("read a source")).collect();
    let start = Instant::now();
    for text in &texts {
        std::hint::black_box(tx0_python::parse(text));
    }
    #[allow(clippy::cast_precision_loss)]
    let megabytes = texts.iter().map(Vec::len).sum::<usize>() as f64 / 1e6;
    println!("parsed {megabytes:.1} MB at {:.0} MB/s", megabytes / start.elapsed().as_secs_f64());
    let scratch = TempDir::new();
    let verdicts = python::verdicts(&files, scratch.path());
    let (mut accepted, mut rejected, mut skipped, mut gaps) = (0, 0, 0, 0);
    let mut disagreements = Vec::new();
    for (index, (path, text)) in files.iter().zip(&texts).enumerate() {
        let tree = support::check(text);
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
            (Verdict::Reject(message), None) if python::known_gap(message) => gaps += 1,
            (Verdict::Reject(message), None) => {
                disagreements.push(format!("{}: CPython rejects: {message}", path.display()));
            }
            (Verdict::Accept, Some(error)) => {
                disagreements.push(format!("{}: CPython accepts, here {error}", path.display()));
            }
        }
    }
    if verdicts.is_none() {
        println!("{} files; no python3 of version 3.14 or later to compare with", files.len());
        return;
    }
    println!(
        "{} files: {accepted} accepted and {rejected} rejected by both, {skipped} skipped, \
         {gaps} rejected by CPython for a known gap, {} disagreements",
        files.len(),
        disagreements.len()
    );
    assert!(disagreements.is_empty(), "{}", disagreements.join("\n"));
}
