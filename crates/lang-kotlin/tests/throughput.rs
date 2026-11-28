//! Lexing and parsing speed, reported in MB/s. Release builds must stay above a floor
//! far below what the parser reaches, so that only a real regression fails, not a busy
//! machine. `cargo test --release --test throughput -- --nocapture` shows the numbers.
//!
//! Real code is measured on request, with one or more directories separated by `:`:
//!
//! ```text
//! TX0_KOTLIN_CORPUS=~/src/ktor cargo test --release --test throughput -- --ignored --nocapture
//! ```

mod support;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

/// Size of one file. Files are parsed one after another, as an editor or a build would.
const FILE_SIZE: usize = 64 << 10;

/// The snapshots without errors, each repeated to the file size.
fn conventional() -> Vec<Vec<u8>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let mut paths: Vec<_> = fs::read_dir(dir)
        .expect("read the snapshot directory")
        .map(|entry| entry.expect("read an entry").path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.ends_with(".kt") && !name.starts_with("error_")
        })
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let file = fs::read_to_string(path).expect("read a snapshot");
            // Headers may only come first, so the repeated part leaves them out.
            let mut body = String::new();
            for line in file.lines() {
                if !["package ", "import ", "@file:"].iter().any(|start| line.starts_with(start)) {
                    body.push_str(line);
                    body.push('\n');
                }
            }
            let file = body;
            file.repeat(FILE_SIZE.div_ceil(file.len())).into_bytes()
        })
        .collect()
}

/// Best of several rounds over all files, in MB/s.
fn measure(files: &[Vec<u8>], rounds: usize) -> f64 {
    let mut best = Duration::MAX;
    for _ in 0..rounds {
        let start = Instant::now();
        for file in files {
            std::hint::black_box(tx0_kotlin::parse(file));
        }
        best = best.min(start.elapsed());
    }
    #[allow(clippy::cast_precision_loss)]
    let megabytes = files.iter().map(Vec::len).sum::<usize>() as f64 / 1e6;
    megabytes / best.as_secs_f64()
}

#[test]
fn throughput() {
    let copies = if cfg!(debug_assertions) { 1 } else { 16 };
    let files: Vec<Vec<u8>> =
        conventional().into_iter().flat_map(|f| std::iter::repeat_n(f, copies)).collect();
    for file in &files {
        let tree = tx0_kotlin::parse(file);
        assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
    }
    let rate = measure(&files, 5);
    println!("conventional: {} files of {} KiB at {rate:.0} MB/s", files.len(), FILE_SIZE >> 10);
    if !cfg!(debug_assertions) {
        assert!(rate > 20.0, "{rate:.0} MB/s is below the floor");
    }
}

#[test]
#[ignore = "needs TX0_KOTLIN_CORPUS"]
fn corpus_throughput() {
    for root in support::roots("TX0_KOTLIN_CORPUS") {
        let mut paths = Vec::new();
        support::sources(Path::new(&root), &mut paths);
        let files: Vec<Vec<u8>> = paths.iter().filter_map(|path| fs::read(path).ok()).collect();
        #[allow(clippy::cast_precision_loss)]
        let megabytes = files.iter().map(Vec::len).sum::<usize>() as f64 / 1e6;
        let rate = measure(&files, 3);
        println!("{root}: {} files, {megabytes:.1} MB at {rate:.0} MB/s", files.len());
    }
}
