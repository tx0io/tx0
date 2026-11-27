//! Preprocessing speed on real code, with and without the cache of headers. The corpora
//! are those of the oracle tests, so this runs on request:
//!
//! ```text
//! cargo test --release -p tx0-c-preprocess --test throughput -- --ignored --nocapture
//! ```
//!
//! `TX0_PP_SAMPLE=n` sets how many kernel files are preprocessed, one after another in one
//! session, as a build would.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tx0_c_preprocess::{Config, Profile, Session, split_command};

fn bench() -> PathBuf {
    std::env::var_os("TX0_BENCH").map_or_else(
        || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache/tx0-bench"),
        PathBuf::from,
    )
}

#[derive(Default)]
struct Totals {
    time: Duration,
    tokens: usize,
    bytes: u64,
    read: u32,
    hits: u32,
    guards: u32,
}

fn run(files: &[PathBuf], config: &Config, caching: bool) -> Totals {
    let mut session = Session::new();
    session.set_caching(caching);
    let mut totals = Totals::default();
    let start = Instant::now();
    for file in files {
        let unit = session.preprocess(config, file);
        totals.tokens += unit.tokens.len();
        totals.read += unit.stats.headers_read;
        totals.hits += unit.stats.cache_hits;
        totals.guards += unit.stats.guard_skips;
        for file in unit.main.iter().chain(&unit.files) {
            totals.bytes += session.file_text(*file).len() as u64;
        }
    }
    totals.time = start.elapsed();
    totals
}

#[allow(clippy::cast_precision_loss, reason = "rates for people")]
fn report(name: &str, files: usize, t: &Totals) {
    let seconds = t.time.as_secs_f64();
    println!(
        "{name}: {files} units in {:.0} ms ({:.1} ms per unit), {:.1} M output tokens/s, \
         {:.0} MB/s of source text seen; headers read {}, from cache {} ({:.0} % of inclusions), \
         skipped by guard {}",
        seconds * 1000.0,
        seconds * 1000.0 / files.max(1) as f64,
        t.tokens as f64 / seconds / 1e6,
        t.bytes as f64 / seconds / 1e6,
        t.read,
        t.hits,
        f64::from(t.hits) * 100.0 / f64::from((t.hits + t.read).max(1)),
        t.guards,
    );
}

fn kernel_args(linux: &Path) -> Option<Vec<String>> {
    let docs = PathBuf::from(std::env::var_os("HOME")?).join("code/tx0/docs/analyzer/c-oracle");
    let script = fs::read_to_string(docs.join("kflags.sh")).ok()?;
    let line = script.lines().find(|l| l.starts_with("echo "))?;
    let text = line
        .trim_start_matches("echo ")
        .trim_matches('"')
        .replace("\\\"", "\"")
        .replace("$L", &linux.to_string_lossy())
        .replace("$H", "/usr/src/linux-headers-7.0.0-43-generic");
    let mut args = split_command(&text);
    for arg in &mut args {
        if arg.starts_with("-I") && arg.ends_with("/kgen") {
            *arg = format!("-I{}", docs.join("kgen").display());
        }
    }
    Some(args)
}

#[test]
#[ignore = "needs the Linux sources"]
fn linux() {
    let linux = bench().join("linux");
    let Some(args) = kernel_args(&linux).filter(|_| linux.exists()) else {
        println!("skipped: no kernel sources or flags");
        return;
    };
    let count: usize = std::env::var("TX0_PP_SAMPLE").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    let mut files = Vec::new();
    for dir in ["kernel", "mm", "fs"] {
        let mut found: Vec<PathBuf> = fs::read_dir(linux.join(dir))
            .map(|e| e.filter_map(Result::ok).map(|e| e.path()).collect())
            .unwrap_or_default();
        found.retain(|p| p.extension().is_some_and(|e| e == "c"));
        found.sort();
        files.extend(found);
    }
    let step = (files.len() / count.max(1)).max(1);
    let files: Vec<PathBuf> = files.into_iter().step_by(step).take(count).collect();
    let config = Config::from_args(Arc::new(Profile::gcc()), &args, &linux);
    report("linux, cached", files.len(), &run(&files, &config, true));
    report("linux, not cached", files.len(), &run(&files, &config, false));
}

#[test]
#[ignore = "needs the SQLite amalgamation"]
fn sqlite() {
    let file = bench().join("c-corpus/sqlite-amalgamation/sqlite3.c");
    if !file.exists() {
        println!("skipped: no SQLite amalgamation");
        return;
    }
    let config = support::config("gnu17");
    let files = vec![file];
    // Best of three, each in a fresh session.
    let best = (0..3).map(|_| run(&files, &config, true)).min_by_key(|t| t.time).unwrap_or_default();
    report("sqlite3.c", 1, &best);
}
