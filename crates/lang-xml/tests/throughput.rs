//! Lexing and parsing speed, reported in MB/s. Release builds must stay above a floor far
//! below what the parser reaches, so that only a real regression fails, not a busy machine.
//! `cargo test --release -p tx0-xml --test throughput -- --nocapture` shows the numbers.

mod support;

use std::time::{Duration, Instant};

const FILE_SIZE: usize = 64 << 10;

fn conventional() -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots/");
    let body = std::fs::read_to_string(format!("{dir}pom.xml")).expect("read a snapshot");
    let start = body.find("<dependencies>").expect("dependencies");
    let end = body.find("</dependencies>").expect("dependencies end");
    let mut text = String::from("<project>");
    while text.len() < FILE_SIZE {
        text.push_str(&body[start..end + 15]);
    }
    text.push_str("</project>");
    text
}

fn measure(files: &[String]) -> f64 {
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        for file in files {
            let tree = tx0_xml::parse(file.as_bytes());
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
    let files = vec![conventional(); count];
    let rate = measure(&files);
    println!("conventional: {count} files of {} KiB at {rate:.0} MB/s", FILE_SIZE >> 10);
    if !cfg!(debug_assertions) {
        assert!(rate > 20.0, "{rate:.0} MB/s is below the floor");
    }
}
