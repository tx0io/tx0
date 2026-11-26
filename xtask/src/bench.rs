//! Latency measurements of `tx0 status` on real trees.
//!
//! Each tree is measured cold (empty cache, every file read) and unchanged (warm cache,
//! nothing read). The results are printed as a table, and a run fails if the unchanged case
//! exceeds its budget at the 99th percentile.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use std::{env, fs};

/// Budget for refreshing an unchanged tree without a daemon, per started 20 000 files.
///
/// Without a daemon every file has to be looked at once with `stat`, which costs a few
/// microseconds per file on current laptops even when spread over all cores. A daemon that
/// is told about changes by the file system skips that step, and is measured separately.
const UNCHANGED_BUDGET: Duration = Duration::from_millis(50);
const FILES_PER_BUDGET: usize = 20_000;

const COLD_RUNS: usize = 5;
const WARM_RUNS: usize = 30;

pub(crate) fn run(root: &Path, dirs: &[String]) -> Vec<String> {
    let status = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["build", "--quiet", "--release", "--package", "tx0"])
        .current_dir(root)
        .status();
    if !status.is_ok_and(|s| s.success()) {
        return vec!["building tx0 failed".into()];
    }
    let binary = root.join("target/release/tx0");
    let cache = env::temp_dir().join(format!("tx0-bench-{}", std::process::id()));
    let mut problems = Vec::new();
    println!(
        "{:<40} {:>9} {:>11} {:>11} {:>11} {:>11}",
        "tree", "files", "cold p50", "cold max", "warm p50", "warm p99"
    );
    for dir in dirs {
        match measure(&binary, &cache, Path::new(dir)) {
            Ok(m) => {
                println!(
                    "{:<40} {:>9} {:>11} {:>11} {:>11} {:>11}",
                    shorten(dir),
                    m.files,
                    ms(percentile(&m.cold, 50)),
                    ms(percentile(&m.cold, 100)),
                    ms(percentile(&m.warm, 50)),
                    ms(percentile(&m.warm, 99)),
                );
                let units = u32::try_from(m.files.div_ceil(FILES_PER_BUDGET).max(1)).unwrap_or(u32::MAX);
                let budget = UNCHANGED_BUDGET * units;
                if percentile(&m.warm, 99) > budget {
                    problems.push(format!("{dir}: unchanged refresh above its budget of {}", ms(budget)));
                }
            }
            Err(error) => problems.push(format!("{dir}: {error}")),
        }
    }
    let _ = fs::remove_dir_all(&cache);
    problems
}

struct Measurement {
    files: usize,
    cold: Vec<Duration>,
    warm: Vec<Duration>,
}

fn measure(binary: &Path, cache: &Path, dir: &Path) -> Result<Measurement, String> {
    let mut cold = Vec::new();
    let mut files = 0;
    for _ in 0..COLD_RUNS {
        let _ = fs::remove_dir_all(cache);
        let (time, output) = time_status(binary, cache, dir)?;
        files = count_files(&output);
        cold.push(time);
    }
    let mut warm = Vec::new();
    for _ in 0..WARM_RUNS {
        warm.push(time_status(binary, cache, dir)?.0);
    }
    cold.sort_unstable();
    warm.sort_unstable();
    Ok(Measurement { files, cold, warm })
}

fn time_status(binary: &Path, cache: &Path, dir: &Path) -> Result<(Duration, String), String> {
    let start = Instant::now();
    let output = Command::new(binary)
        .arg("status")
        .arg(dir)
        .env("TX0_CACHE", cache)
        .output()
        .map_err(|e| format!("cannot run tx0: {e}"))?;
    let time = start.elapsed();
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok((time, String::from_utf8_lossy(&output.stdout).into_owned()))
}

/// The file count from the summary line `<n> files, ...`.
fn count_files(output: &str) -> usize {
    output.lines().last().and_then(|line| line.split(' ').next()).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn percentile(sorted: &[Duration], p: usize) -> Duration {
    let rank = (sorted.len() * p).div_ceil(100).clamp(1, sorted.len());
    sorted[rank - 1]
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

fn shorten(dir: &str) -> String {
    let chars: Vec<char> = dir.chars().collect();
    if chars.len() <= 40 {
        dir.to_owned()
    } else {
        format!("...{}", chars[chars.len() - 37..].iter().collect::<String>())
    }
}
