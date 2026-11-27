//! Preprocesses C files from the command line, or records a toolchain profile.
//!
//! ```text
//! cargo run --release -p tx0-c-preprocess --example cpp -- capture gcc > gcc.profile
//! cargo run --release -p tx0-c-preprocess --example cpp -- [--profile gcc.profile] [-I dir] [-D X] ... file.c [file.c ...]
//! ```
//!
//! Several files share one session, so headers are cached across them. With `--stats`,
//! timings and cache numbers go to standard error and the output is not printed.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use tx0_c_preprocess::{Config, Profile, Session, Severity};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("capture") {
        let compiler = args.get(1).map_or("gcc", String::as_str);
        return match Profile::capture(compiler) {
            Ok(profile) => {
                print!("{}", profile.to_text());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let mut profile = Profile::gcc();
    let mut flags = Vec::new();
    let mut files = Vec::new();
    let (mut stats, mut no_cache) = (false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--profile" => {
                i += 1;
                let text = std::fs::read_to_string(&args[i]).expect("read the profile");
                profile = Profile::parse(&text).expect("a valid profile");
            }
            "--stats" => stats = true,
            "--no-cache" => no_cache = true,
            "-I" | "-D" | "-U" | "-include" | "-isystem" | "-iquote" | "-idirafter" | "-imacros" => {
                flags.push(args[i].clone());
                i += 1;
                flags.push(args[i].clone());
            }
            a if a.starts_with('-') => flags.push(a.to_owned()),
            a => files.push(PathBuf::from(a)),
        }
        i += 1;
    }
    let config = Config::from_args(Arc::new(profile), &flags, Path::new("."));
    let mut session = Session::new();
    session.set_caching(!no_cache);
    let mut failed = false;
    let start = Instant::now();
    let (mut tokens, mut entries, mut hits, mut read, mut uncacheable) = (0usize, 0usize, 0u32, 0u32, 0u32);
    for file in &files {
        let unit = session.preprocess(&config, file);
        tokens += unit.tokens.len();
        entries += unit.map.entry_count();
        hits += unit.stats.cache_hits;
        read += unit.stats.headers_read;
        uncacheable += unit.stats.uncacheable;
        for d in &unit.diagnostics {
            if d.severity >= Severity::Error {
                failed = true;
            }
            if !stats {
                eprintln!("{}: {:?}: {}", file.display(), d.severity, d.message);
            }
        }
        if !stats {
            print!("{}", String::from_utf8_lossy(&unit.render(&session).text));
        }
    }
    if stats {
        let elapsed = start.elapsed();
        eprintln!(
            "{} files, {tokens} tokens, {entries} macro locations, {} MB read, {:.1} ms, headers read {read} ({uncacheable} not cacheable), from cache {hits}",
            files.len(),
            session.bytes_read() / 1_000_000,
            elapsed.as_secs_f64() * 1000.0
        );
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
