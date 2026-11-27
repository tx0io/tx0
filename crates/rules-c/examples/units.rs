//! How many source files of a tree get a translation-unit view, in all and by top-level
//! directory, and how long making the views takes:
//!
//! ```text
//! cargo run --release -p tx0-c-rules --example units -- ROOT [THREADS]
//! ```

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn sources(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            sources(root, &path, out);
        } else if path.extension().is_some_and(|e| e == "c")
            && let Ok(rest) = path.strip_prefix(root)
        {
            out.push(rest.to_string_lossy().into_owned());
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(args.first().expect("a root"));
    let threads: usize = args.get(1).and_then(|t| t.parse().ok()).unwrap_or(8);
    let Some(environment) = tx0_c_rules::environment(&root) else {
        println!("no compile_commands.json or compile_flags.txt");
        return;
    };
    let mut files = Vec::new();
    sources(&root, &root, &mut files);
    files.retain(|f| environment.covers(f));
    let next = AtomicUsize::new(0);
    let counts = Mutex::new((0usize, 0usize));
    let by_top: Mutex<std::collections::BTreeMap<String, (usize, usize)>> =
        Mutex::new(std::collections::BTreeMap::new());
    let start = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(file) = files.get(i) else { return };
                    let Ok(text) = std::fs::read_to_string(root.join(file)) else { continue };
                    let unit = environment.view(file, &text).is_some_and(|v| tx0_c_rules::unit::is_unit(&v));
                    let top = file.split('/').next().unwrap_or("").to_owned();
                    let mut c = counts.lock().expect("lock");
                    let mut t = by_top.lock().expect("lock");
                    let entry = t.entry(top).or_insert((0, 0));
                    if unit {
                        c.0 += 1;
                        entry.0 += 1;
                    } else {
                        c.1 += 1;
                        entry.1 += 1;
                    }
                }
            });
        }
    });
    let (units, stopped) = *counts.lock().expect("lock");
    for (top, (u, s)) in by_top.lock().expect("lock").iter() {
        println!("{top}: {u} viewed as units, {s} fell back");
    }
    println!(
        "{} covered files: {units} viewed as units, {stopped} fell back; {:.1} s with {threads} threads",
        files.len(),
        start.elapsed().as_secs_f64()
    );
}
