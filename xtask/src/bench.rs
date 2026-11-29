//! Latency measurements of `tx0 status` on real trees.
//!
//! Each tree is measured cold (empty cache, every file read) and unchanged (warm cache,
//! nothing read). The results are printed as a table, and a run fails if the unchanged case
//! exceeds its budget at the 99th percentile.

use std::path::{Path, PathBuf};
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
    if !build(root, &["tx0"]) {
        return vec!["building tx0 failed".into()];
    }
    let cache = env::temp_dir().join(format!("tx0-bench-{}", std::process::id()));
    let problems = measure_all(&target_dir(root).join("release/tx0"), &cache, dirs, UNCHANGED_BUDGET);
    let _ = fs::remove_dir_all(&cache);
    problems
}

/// The directory cargo builds into: `CARGO_TARGET_DIR` if set (relative to `root` when
/// relative), otherwise `target` under `root`.
pub(crate) fn target_dir(root: &Path) -> PathBuf {
    match env::var_os("CARGO_TARGET_DIR") {
        Some(dir) if !dir.is_empty() => root.join(dir),
        _ => root.join("target"),
    }
}

/// Builds the binaries of `packages` in release mode.
pub(crate) fn build(root: &Path, packages: &[&str]) -> bool {
    let mut command = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    command.args(["build", "--quiet", "--release", "--bins"]).current_dir(root);
    for package in packages {
        command.args(["--package", package]);
    }
    command.status().is_ok_and(|s| s.success())
}

/// Measures each tree with `binary`, keeping its cache in `cache`, prints the table and
/// returns the trees that failed or exceeded their budget of `per_unit` per started
/// [`FILES_PER_BUDGET`] files.
fn measure_all(binary: &Path, cache: &Path, dirs: &[String], per_unit: Duration) -> Vec<String> {
    let mut problems = Vec::new();
    println!(
        "{:<40} {:>9} {:>11} {:>11} {:>11} {:>11}",
        "tree", "files", "cold p50", "cold max", "warm p50", "warm p99"
    );
    for dir in dirs {
        match measure(binary, cache, Path::new(dir)) {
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
                if let Some(budget) = over_budget(m.files, &m.warm, per_unit) {
                    problems.push(format!("{dir}: unchanged refresh above its budget of {}", ms(budget)));
                }
            }
            Err(error) => problems.push(format!("{dir}: {error}")),
        }
    }
    problems
}

/// The budget of a tree of `files` files, if the 99th percentile of its sorted unchanged
/// refreshes `warm` exceeds it.
fn over_budget(files: usize, warm: &[Duration], per_unit: Duration) -> Option<Duration> {
    let units = u32::try_from(files.div_ceil(FILES_PER_BUDGET).max(1)).unwrap_or(u32::MAX);
    let budget = per_unit.saturating_mul(units);
    (percentile(warm, 99) > budget).then_some(budget)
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
    shorten_to(dir, 40)
}

/// `dir`, or its last characters after `...` if it is longer than `width`.
pub(crate) fn shorten_to(dir: &str, width: usize) -> String {
    let chars: Vec<char> = dir.chars().collect();
    if chars.len() <= width {
        dir.to_owned()
    } else {
        format!("...{}", chars[chars.len() - (width - 3)..].iter().collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{FILES_PER_BUDGET, count_files, ms, over_budget, percentile, shorten};

    #[test]
    fn budgets_grow_with_the_files_and_look_at_the_99th_percentile() {
        let unit = Duration::from_millis(50);
        let fast: Vec<Duration> = (1..=100).map(|_| Duration::from_millis(10)).collect();
        assert_eq!(over_budget(10, &fast, unit), None);
        let mut one_slow = fast.clone();
        one_slow[99] = Duration::from_secs(1);
        assert_eq!(over_budget(10, &one_slow, unit), None, "one outlier in a hundred is allowed");
        let slow: Vec<Duration> = (1..=100).map(|_| Duration::from_millis(80)).collect();
        assert_eq!(over_budget(10, &slow, unit), Some(unit));
        assert_eq!(over_budget(0, &slow, unit), Some(unit), "an empty tree still has one unit");
        assert_eq!(over_budget(FILES_PER_BUDGET + 1, &slow, unit), None, "two units for 20 001 files");
        assert_eq!(over_budget(usize::MAX, &slow, Duration::MAX), None);
    }

    #[test]
    fn percentiles_pick_ranks_from_sorted_samples() {
        let samples: Vec<Duration> = (1..=10).map(Duration::from_millis).collect();
        assert_eq!(percentile(&samples, 50), Duration::from_millis(5));
        assert_eq!(percentile(&samples, 99), Duration::from_millis(10));
        assert_eq!(percentile(&samples, 100), Duration::from_millis(10));
        assert_eq!(percentile(&samples, 0), Duration::from_millis(1), "the rank is at least one");
        assert_eq!(percentile(&samples[..1], 50), Duration::from_millis(1));
    }

    #[test]
    fn output_is_read_and_written() {
        assert_eq!(count_files("A x\n1234 files, 1 added, 0 modified, 0 removed, 1 read\n"), 1234);
        assert_eq!(count_files(""), 0);
        assert_eq!(count_files("no number here"), 0);
        assert_eq!(ms(Duration::from_micros(1250)), "1.2 ms");
        assert_eq!(shorten("short"), "short");
        let long = "é".repeat(50);
        let shortened = shorten(&long);
        assert_eq!(shortened.chars().count(), 40);
        assert!(shortened.starts_with("...é"));
    }

    #[cfg(unix)]
    #[test]
    fn trees_are_measured_with_the_given_binary() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let dir = tx0_testkit::TempDir::new();
        let script = |name: &str, body: &str| {
            let path = dir.path().join(name);
            fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let good = script("good", "echo 'A a'; echo '3 files, 1 added, 0 modified, 0 removed, 1 read'");
        let bad = script("bad", "echo 'no such tree' >&2; exit 1");
        let tree = dir.path().to_string_lossy().into_owned();
        let measurement = super::measure(&good, &dir.path().join("cache"), dir.path()).unwrap();
        assert_eq!(measurement.files, 3);
        assert_eq!((measurement.cold.len(), measurement.warm.len()), (super::COLD_RUNS, super::WARM_RUNS));
        assert!(measurement.warm.is_sorted());
        let long_name = format!("{tree}/{}", "x".repeat(40));
        fs::create_dir_all(&long_name).unwrap();
        // Budgets are tested above with fixed times; starting a shell on a loaded machine can
        // take longer than any budget meant for tx0.
        let unbounded = Duration::MAX;
        assert!(super::measure_all(&good, &dir.path().join("cache"), &[long_name], unbounded).is_empty());

        let problems =
            super::measure_all(&bad, &dir.path().join("cache"), std::slice::from_ref(&tree), unbounded);
        assert_eq!(problems, [format!("{tree}: no such tree\n")]);
        let missing =
            super::measure_all(&dir.path().join("missing"), &dir.path().join("cache"), &[tree], unbounded);
        assert!(missing[0].contains("cannot run tx0"), "{missing:?}");
    }
}
