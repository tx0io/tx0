//! Encoding speed and size of random summaries, on request:
//!
//! ```text
//! cargo test --release -p tx0-summary --test bench -- --ignored --nocapture
//! ```
//!
//! `TX0_BENCH_SUMMARIES` sets the number of summaries (default 1 000 000). Times are CPU
//! time of the measuring thread, from `/proc`, so a loaded machine does not inflate them.

#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

mod support;

use std::hint::black_box;

use tx0_summary::{Component, Summary};
use tx0_testkit::Gen;

/// CPU time of this thread in seconds, from `/proc/thread-self/stat` (clock ticks of 10 ms).
fn cpu() -> f64 {
    let stat = std::fs::read_to_string("/proc/thread-self/stat").unwrap_or_default();
    let fields: Vec<&str> = stat.rsplit(')').next().unwrap_or("").split_whitespace().collect();
    let tick = |i: usize| fields.get(i).and_then(|f| f.parse::<f64>().ok()).unwrap_or(0.0);
    (tick(11) + tick(12)) / 100.0
}

/// Batches keep memory flat: a million summaries at once would take gigabytes.
const BATCH: usize = 10_000;

fn percentile(sorted: &[usize], p: f64) -> usize {
    let at = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[at]
}

#[test]
#[ignore = "benchmark"]
fn encode_and_decode_random_summaries() {
    let n: usize =
        std::env::var("TX0_BENCH_SUMMARIES").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let (mut canonical, mut encode, mut decode, mut fingerprint) = (0.0, 0.0, 0.0, 0.0);
    let mut sizes: Vec<usize> = Vec::with_capacity(n);
    let mut specs = 0usize;
    let mut seed = 0u64;
    while sizes.len() < n {
        let take = BATCH.min(n - sizes.len());
        let t = cpu();
        let summaries: Vec<Summary> = (0..take)
            .map(|_| {
                seed += 1;
                support::summary(&mut Gen::from_seed(seed)).canonical()
            })
            .collect();
        canonical += cpu() - t;
        let t = cpu();
        let encoded: Vec<Vec<u8>> = summaries.iter().map(Summary::encode).collect();
        encode += cpu() - t;
        let t = cpu();
        for bytes in &encoded {
            black_box(Summary::decode(bytes).expect("decodes"));
        }
        decode += cpu() - t;
        let t = cpu();
        for s in &summaries {
            black_box(s.fingerprint(Component::Nullness));
        }
        fingerprint += cpu() - t;
        specs += summaries.iter().map(|s| s.specs.len()).sum::<usize>();
        sizes.extend(encoded.iter().map(Vec::len));
    }
    sizes.sort_unstable();
    let total: usize = sizes.iter().sum();
    let per = |secs: f64| secs * 1e9 / n as f64;
    println!("summaries: {n}, specs per summary {:.2}", specs as f64 / n as f64);
    println!(
        "canonical (incl. generation) {:.0} ns, encode {:.0} ns, decode {:.0} ns, one component fingerprint {:.0} ns per summary",
        per(canonical),
        per(encode),
        per(decode),
        per(fingerprint)
    );
    println!(
        "encode {:.0} MB/s, decode {:.0} MB/s",
        total as f64 / encode.max(1e-9) / 1e6,
        total as f64 / decode.max(1e-9) / 1e6
    );
    println!(
        "size bytes: mean {:.1}, p50 {}, p90 {}, p99 {}, p99.9 {}, max {}",
        total as f64 / n as f64,
        percentile(&sizes, 0.5),
        percentile(&sizes, 0.9),
        percentile(&sizes, 0.99),
        percentile(&sizes, 0.999),
        sizes[n - 1]
    );
}
