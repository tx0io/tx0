//! Lexing and parsing speed, reported in MB/s. Release builds must stay above a floor
//! far below what the parser reaches, so that only a real regression fails, not a busy
//! machine. `cargo test --release --test throughput -- --nocapture` shows the numbers.
//!
//! Real code is measured on request, with one or more directories separated by `:`:
//!
//! ```text
//! TX0_CSHARP_CORPUS=~/src/roslyn cargo test --release --test throughput -- --ignored --nocapture
//! ```

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use support::generate::Program;

/// Size of one file. Files are parsed one after another, as an editor or a build would.
const FILE_SIZE: usize = 64 << 10;

/// Generated declarations and statements, laid out with comments and line breaks.
fn generated(seed: &mut u64) -> String {
    let mut text = String::new();
    while text.len() < FILE_SIZE {
        text.push_str(&Program::random(*seed).render(*seed));
        *seed += 1;
    }
    text
}

/// Handwritten code in the usual style.
fn conventional(name: &str) -> String {
    let path = format!("{}/tests/snapshots/{name}", env!("CARGO_MANIFEST_DIR"));
    let file = fs::read_to_string(path).expect("read a snapshot");
    file.repeat(FILE_SIZE.div_ceil(file.len()))
}

/// Best of several rounds over all files, in MB/s.
fn measure(files: &[Vec<u8>], rounds: usize) -> f64 {
    let mut best = Duration::MAX;
    for _ in 0..rounds {
        let start = Instant::now();
        for file in files {
            std::hint::black_box(tx0_csharp::parse(file));
        }
        best = best.min(start.elapsed());
    }
    #[allow(clippy::cast_precision_loss)]
    let megabytes = files.iter().map(Vec::len).sum::<usize>() as f64 / 1e6;
    megabytes / best.as_secs_f64()
}

#[test]
fn throughput() {
    let count = if cfg!(debug_assertions) { 4 } else { 128 };
    let mut seed = 0;
    let generated: Vec<Vec<u8>> = (0..count).map(|_| generated(&mut seed).into_bytes()).collect();
    for file in &generated {
        let tree = tx0_csharp::parse(file);
        assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
    }
    let conventional = vec![conventional("real_service.cs").into_bytes(); count];
    for (name, files) in [("generated", generated), ("conventional", conventional)] {
        let rate = measure(&files, 5);
        println!("{name}: {count} files of {} KiB at {rate:.0} MB/s", FILE_SIZE >> 10);
        if !cfg!(debug_assertions) {
            assert!(rate > 20.0, "{name}: {rate:.0} MB/s is below the floor");
        }
    }
}

/// Nanoseconds the current thread has run on a CPU, where the system reports it.
fn cpu_nanos() -> Option<u64> {
    let stat = fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    stat.split_whitespace().next()?.parse().ok()
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "cs") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_CSHARP_CORPUS"]
fn corpus_throughput() {
    let roots = std::env::var("TX0_CSHARP_CORPUS").expect("TX0_CSHARP_CORPUS names directories");
    for root in roots.split(':').filter(|root| !root.is_empty()) {
        let mut paths = Vec::new();
        sources(Path::new(root), &mut paths);
        let files: Vec<Vec<u8>> = paths.iter().filter_map(|path| fs::read(path).ok()).collect();
        #[allow(clippy::cast_precision_loss)]
        let megabytes = files.iter().map(Vec::len).sum::<usize>() as f64 / 1e6;
        let rate = measure(&files, 3);
        println!("{root}: {} files, {megabytes:.1} MB at {rate:.0} MB/s", files.len());
        // Wall time is unreliable on a busy machine; the time the thread spent on a CPU
        // is not, where Linux reports it.
        let before = cpu_nanos();
        for file in &files {
            std::hint::black_box(tx0_csharp::parse(file));
        }
        if let (Some(before), Some(after)) = (before, cpu_nanos()) {
            #[allow(clippy::cast_precision_loss)]
            let seconds = (after - before) as f64 / 1e9;
            println!("    {:.0} MB/s of CPU time", megabytes / seconds);
        }
    }
}
