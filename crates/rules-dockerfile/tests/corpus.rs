//! Real files from outside the repository. Ignored by default; run it with directories of
//! checked-out projects:
//!
//! ```text
//! TX0_DOCKERFILE_RULES_CORPUS=/path/a:/path/b cargo test --release -p tx0-dockerfile-rules --test corpus -- --ignored --nocapture
//! ```
//!
//! Prints one line per finding, `rule<TAB>path:line<TAB>message`, then how many files and
//! bytes were read and how long the rules took.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tx0_config::{Effective, Level};
use tx0_diagnostics::LineIndex;

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::path);
    for entry in entries {
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() && entry.file_name() != ".git" {
            files(&path, out);
        } else if kind.is_file() {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_DOCKERFILE_RULES_CORPUS"]
fn corpus() {
    let roots =
        std::env::var("TX0_DOCKERFILE_RULES_CORPUS").expect("TX0_DOCKERFILE_RULES_CORPUS names directories");
    let pack = tx0_dockerfile_rules::pack();
    let effective: Vec<Effective> = pack
        .rules
        .iter()
        .map(|r| Effective {
            rule: r.info().id.clone(),
            level: Level::Warning,
            params: std::collections::BTreeMap::default(),
            because: Vec::new(),
        })
        .collect();
    let rules: Vec<_> = pack.rules.iter().map(AsRef::as_ref).zip(&effective).collect();
    let mut all = Vec::new();
    for root in roots.split(':') {
        files(Path::new(root), &mut all);
    }
    let next = AtomicUsize::new(0);
    let read = AtomicUsize::new(0);
    let bytes = AtomicUsize::new(0);
    let spent = Mutex::new(Duration::ZERO);
    let lines = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                let mut own = Vec::new();
                let mut time = Duration::ZERO;
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = all.get(i) else { break };
                    let shown = path.to_string_lossy();
                    if !pack.handles(&shown) {
                        continue;
                    }
                    let Ok(raw) = fs::read(path) else { continue };
                    let Ok(text) = String::from_utf8(raw) else { continue };
                    read.fetch_add(1, Ordering::Relaxed);
                    bytes.fetch_add(text.len(), Ordering::Relaxed);
                    let start = Instant::now();
                    let analysis = tx0_rule::analyze(&pack, &rules, &shown, &text);
                    time += start.elapsed();
                    if analysis.findings.is_empty() {
                        continue;
                    }
                    let index = LineIndex::new(&text);
                    for finding in analysis.findings {
                        let line = index.position(&text, finding.span.start).line + 1;
                        own.push(format!("{}\t{shown}:{line}\t{}", finding.rule, finding.message));
                    }
                }
                lines.lock().unwrap().extend(own);
                *spent.lock().unwrap() += time;
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    for line in &lines {
        println!("{line}");
    }
    eprintln!(
        "{} files, {} MB, {} findings, rules {:.1} s of thread time",
        read.load(Ordering::Relaxed),
        bytes.load(Ordering::Relaxed) / 1_000_000,
        lines.len(),
        spent.lock().unwrap().as_secs_f64()
    );
}
