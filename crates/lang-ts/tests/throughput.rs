//! Lexing and parsing speed, reported in MB/s. Release builds must stay above a floor
//! far below what the parser reaches, so that only a real regression fails, not a busy
//! machine. `cargo test --release --test throughput -- --nocapture` shows the numbers.

mod support;

use std::time::{Duration, Instant};

use support::generate::Program;
use tx0_ts::Dialect;

/// Size of one file. Files are parsed one after another, as an editor or a build would.
const FILE_SIZE: usize = 64 << 10;

/// Generated statements and declarations, laid out with comments and line breaks.
fn generated(seed: &mut u64, dialect: Dialect) -> String {
    let mut text = String::new();
    while text.len() < FILE_SIZE {
        text.push_str(&Program::random(*seed, dialect).render(*seed));
        *seed += 1;
    }
    text
}

/// Handwritten code in the usual style.
fn conventional(name: &str) -> String {
    let path = format!("{}/tests/snapshots/{name}", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::read_to_string(path).expect("read a snapshot");
    file.repeat(FILE_SIZE.div_ceil(file.len()))
}

/// Best of several rounds over all files, in MB/s.
fn measure(files: &[String], dialect: Dialect) -> f64 {
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        for file in files {
            let tree = tx0_ts::parse(file.as_bytes(), dialect);
            assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
        }
        best = best.min(start.elapsed());
    }
    #[allow(clippy::cast_precision_loss)]
    let megabytes = files.iter().map(String::len).sum::<usize>() as f64 / 1e6;
    megabytes / best.as_secs_f64()
}

#[test]
fn throughput() {
    let count = if cfg!(debug_assertions) { 4 } else { 128 };
    let mut seed = 0;
    let cases = [
        (
            "generated TypeScript",
            Dialect::TYPESCRIPT,
            (0..count).map(|_| generated(&mut seed, Dialect::TYPESCRIPT)).collect::<Vec<_>>(),
        ),
        ("generated TSX", Dialect::TSX, (0..count).map(|_| generated(&mut seed, Dialect::TSX)).collect()),
        ("conventional TypeScript", Dialect::TYPESCRIPT, vec![conventional("real_service.ts"); count]),
        ("conventional TSX", Dialect::TSX, vec![conventional("real_component.tsx"); count]),
    ];
    for (name, dialect, files) in cases {
        let rate = measure(&files, dialect);
        println!("{name}: {count} files of {} KiB at {rate:.0} MB/s", FILE_SIZE >> 10);
        if !cfg!(debug_assertions) {
            assert!(rate > 20.0, "{name}: {rate:.0} MB/s is below the floor");
        }
    }
}
