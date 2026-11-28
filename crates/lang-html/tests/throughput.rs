//! Lexing and parsing speed, reported in MB/s. Release builds must stay above a floor far
//! below what the parser reaches, so that only a real regression fails, not a busy machine.
//! `cargo test --release -p tx0-html --test throughput -- --nocapture` shows the numbers.

mod support;

use std::time::{Duration, Instant};

/// Size of one file. Files are parsed one after another, as an editor or a build would.
const FILE_SIZE: usize = 64 << 10;

/// Handwritten markup in the usual style: the snapshots without errors, repeated.
fn conventional() -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots/");
    let mut body = String::new();
    for name in ["page.html", "table.html", "forms.html", "raw_text.html"] {
        body.push_str(&std::fs::read_to_string(format!("{dir}{name}")).expect("read a snapshot"));
    }
    let mut text = String::new();
    while text.len() < FILE_SIZE {
        text.push_str(&body);
    }
    text
}

/// Best of several rounds over all files, in MB/s.
fn measure(files: &[String]) -> f64 {
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        for file in files {
            let tree = tx0_html::parse(file.as_bytes());
            assert!(tree.nodes().len() > 1);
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
    let files = vec![conventional(); count];
    let rate = measure(&files);
    println!("conventional: {count} files of {} KiB at {rate:.0} MB/s", FILE_SIZE >> 10);
    if !cfg!(debug_assertions) {
        assert!(rate > 20.0, "{rate:.0} MB/s is below the floor");
    }
}
