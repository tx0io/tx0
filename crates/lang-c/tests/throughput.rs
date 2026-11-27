//! Lexing and parsing speed, reported in MB/s. Release builds must stay above a floor
//! far below what the parser reaches, so that only a real regression fails, not a busy
//! machine. `cargo test --release --test throughput -- --nocapture` shows the numbers.
//!
//! Real code is measured on request, with one or more directories separated by `:`:
//!
//! ```text
//! TX0_C_CORPUS=~/src/linux cargo test --release --test throughput -- --ignored --nocapture
//! ```

mod support;

use std::fs;
use std::time::{Duration, Instant};

use support::corpus;
use support::generate::Program;

/// Size of one file. Files are parsed one after another, as an editor or a build would.
const FILE_SIZE: usize = 64 << 10;

/// Generated declarations, functions and directives, laid out with comments and line
/// breaks.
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
            std::hint::black_box(tx0_c::parse(file));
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
    let conventional = vec![conventional("real_driver.c").into_bytes(); count];
    for (name, files) in [("generated", generated), ("conventional", conventional)] {
        let rate = measure(&files, 5);
        println!("{name}: {count} files of {} KiB at {rate:.0} MB/s", FILE_SIZE >> 10);
        if !cfg!(debug_assertions) {
            assert!(rate > 20.0, "{name}: {rate:.0} MB/s is below the floor");
        }
    }
}

#[test]
#[ignore = "needs TX0_C_CORPUS"]
fn corpus_throughput() {
    for root in corpus::roots("TX0_C_CORPUS") {
        let files: Vec<Vec<u8>> =
            corpus::sources(&root, true).iter().filter_map(|path| fs::read(path).ok()).collect();
        #[allow(clippy::cast_precision_loss)]
        let megabytes = files.iter().map(Vec::len).sum::<usize>() as f64 / 1e6;
        let rate = measure(&files, 3);
        println!("{}: {} files, {megabytes:.1} MB at {rate:.0} MB/s", root.display(), files.len());
    }
}
