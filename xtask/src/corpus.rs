//! `cargo xtask bench check`: cold and warm `tx0 check` on real trees, for the regular
//! performance pass.
//!
//! Every tree is checked with a fresh cache (cold) and then again with nothing changed
//! (warm), for each binary given with `--binary` (the release build of this checkout by
//! default). Runs of several binaries are interleaved, so that a busy machine slows all of
//! them alike. The table shows medians of the elapsed time, of the processor time and of
//! the peak memory that `--timings` reports, and a hash of the output, which must be equal
//! for binaries that are meant to find the same.
//!
//! ```text
//! cargo xtask bench check [--binary PATH]... [--tier T]... [--runs N] DIR...
//! ```

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One run of `tx0 check`.
#[derive(Clone, Debug, Default, PartialEq)]
struct Run {
    total_ms: f64,
    cpu_ms: f64,
    peak_mb: f64,
    findings: usize,
    output: u64,
    /// The steps of `--timings`, in milliseconds, in the order printed.
    steps: Vec<(String, f64)>,
}

pub(crate) struct Options {
    binaries: Vec<PathBuf>,
    tiers: Vec<String>,
    runs: usize,
    dirs: Vec<String>,
}

pub(crate) fn parse(args: &[String]) -> Option<Options> {
    let mut options = Options { binaries: Vec::new(), tiers: Vec::new(), runs: 3, dirs: Vec::new() };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--binary" => options.binaries.push(PathBuf::from(args.next()?)),
            "--tier" => options.tiers.push(args.next()?.clone()),
            "--runs" => options.runs = args.next()?.parse().ok().filter(|n| *n > 0)?,
            flag if flag.starts_with("--") => return None,
            dir => options.dirs.push(dir.to_owned()),
        }
    }
    if options.tiers.is_empty() {
        options.tiers = vec!["default".into(), "all".into()];
    }
    (!options.dirs.is_empty()).then_some(options)
}

pub(crate) fn run(root: &Path, mut options: Options) -> Vec<String> {
    if options.binaries.is_empty() {
        if !crate::bench::build(root, &["tx0"]) {
            return vec!["building tx0 failed".into()];
        }
        options.binaries.push(crate::bench::target_dir(root).join("release/tx0"));
    }
    let cache = crate::bench::target_dir(root).join(format!("bench-cache-{}", std::process::id()));
    let problems = measure_all(&options, &cache);
    let _ = fs::remove_dir_all(&cache);
    problems
}

fn measure_all(options: &Options, cache: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    println!(
        "{:<28} {:<8} {:<4} {:>9} {:>9} {:>9} {:>9} {:>8} {:>8} {:>9}  output",
        "tree", "tier", "bin", "findings", "cold", "cold cpu", "warm", "warm cpu", "warm MB", "cold MB"
    );
    for dir in &options.dirs {
        for tier in &options.tiers {
            let mut cold: Vec<Vec<Run>> = vec![Vec::new(); options.binaries.len()];
            let mut warm: Vec<Vec<Run>> = vec![Vec::new(); options.binaries.len()];
            for _ in 0..options.runs {
                for (b, binary) in options.binaries.iter().enumerate() {
                    let cache = cache.join(b.to_string());
                    let _ = fs::remove_dir_all(&cache);
                    match check(binary, &cache, dir, tier)
                        .and_then(|c| Ok((c, check(binary, &cache, dir, tier)?)))
                    {
                        Ok((c, w)) => {
                            cold[b].push(c);
                            warm[b].push(w);
                        }
                        Err(error) => problems.push(format!("{dir} with {}: {error}", binary.display())),
                    }
                }
            }
            for b in 0..options.binaries.len() {
                let (Some(c), Some(w)) = (median(&cold[b]), median(&warm[b])) else { continue };
                let outputs: Vec<u64> = cold[b].iter().chain(&warm[b]).map(|r| r.output).collect();
                let stable = outputs.iter().all(|o| *o == outputs[0]);
                println!(
                    "{:<28} {:<8} {:<4} {:>9} {:>9} {:>9} {:>9} {:>8} {:>8} {:>9}  {:016x}{}",
                    crate::bench::shorten_to(dir, 28),
                    tier,
                    b,
                    c.findings,
                    format!("{:.0} ms", c.total_ms),
                    format!("{:.0} ms", c.cpu_ms),
                    format!("{:.0} ms", w.total_ms),
                    format!("{:.0} ms", w.cpu_ms),
                    format!("{:.0}", w.peak_mb),
                    format!("{:.0}", c.peak_mb),
                    c.output,
                    if stable { "" } else { " (differs between runs)" },
                );
                if !stable {
                    problems.push(format!("{dir} tier {tier}: binary {b} gave different outputs"));
                }
            }
            let firsts: Vec<u64> = cold.iter().filter_map(|runs| runs.first().map(|r| r.output)).collect();
            if firsts.windows(2).any(|w| w[0] != w[1]) {
                problems.push(format!("{dir} tier {tier}: the binaries disagree on the output"));
            }
            for (b, runs) in warm.iter().enumerate() {
                if let Some(line) = steps_line(runs) {
                    println!("{:<28} {:<8} {b:<4} warm steps: {line}", "", "");
                }
            }
        }
    }
    problems
}

/// The median of each step over several runs, on one line.
fn steps_line(runs: &[Run]) -> Option<String> {
    let first = runs.first()?;
    let mut line = String::new();
    for (i, (name, _)) in first.steps.iter().enumerate() {
        let mut values: Vec<f64> = runs.iter().filter_map(|r| r.steps.get(i).map(|s| s.1)).collect();
        values.sort_by(f64::total_cmp);
        let _ = write!(line, "{name} {:.0}, ", values[values.len() / 2]);
    }
    Some(line.trim_end_matches(", ").to_owned())
}

/// The run with the median elapsed time, with the medians of the other numbers.
fn median(runs: &[Run]) -> Option<Run> {
    if runs.is_empty() {
        return None;
    }
    let pick = |f: fn(&Run) -> f64| {
        let mut values: Vec<f64> = runs.iter().map(f).collect();
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    };
    Some(Run {
        total_ms: pick(|r| r.total_ms),
        cpu_ms: pick(|r| r.cpu_ms),
        peak_mb: pick(|r| r.peak_mb),
        ..runs[0].clone()
    })
}

fn check(binary: &Path, cache: &Path, dir: &str, tier: &str) -> Result<Run, String> {
    let output = Command::new(binary)
        .args(["check", dir, "--tier", tier, "--format", "json", "--timings"])
        .env("TX0_CACHE", cache)
        .env_remove("TX0_THREADS")
        .output()
        .map_err(|e| format!("cannot run {}: {e}", binary.display()))?;
    // Exit code 1 means that findings failed the gate, which is the normal case here.
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let mut run = read_timings(&String::from_utf8_lossy(&output.stderr));
    run.findings = output.stdout.iter().fold(0, |n, &b| n + usize::from(b == b'\n'));
    run.output = fnv1a(&output.stdout);
    Ok(run)
}

/// The numbers of `--timings`: `step: 12.3 ms (cpu 10 ms)` lines, `total: 45.6 ms` and
/// `cpu: user 30 ms, system 10 ms, peak memory 200 MB`.
fn read_timings(text: &str) -> Run {
    let mut run = Run::default();
    let number = |s: &str| s.trim().split(' ').next().and_then(|n| n.parse::<f64>().ok());
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("cpu: user ") {
            let parts: Vec<&str> = rest.split(", ").collect();
            if let [user, system, peak] = parts.as_slice() {
                let system = system.strip_prefix("system ").and_then(number);
                let peak = peak.strip_prefix("peak memory ").and_then(number);
                run.cpu_ms = number(user).unwrap_or(0.0) + system.unwrap_or(0.0);
                run.peak_mb = peak.unwrap_or(0.0);
            }
        } else if let Some(rest) = line.strip_prefix("total: ") {
            run.total_ms = number(rest).unwrap_or(0.0);
        } else if let Some((step, rest)) = line.split_once(": ")
            && let Some(ms) = number(rest)
        {
            run.steps.push((step.to_owned(), ms));
        }
    }
    run
}

/// FNV-1a, enough to tell outputs apart in a table.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::{fnv1a, parse, read_timings};

    #[test]
    fn timings_are_read() {
        let run = read_timings(
            "load index: 1.5 ms (cpu 0 ms)\nrefresh: 20.0 ms (cpu 30 ms)\ntotal: 100.5 ms\n\
             cpu: user 120 ms, system 30 ms, peak memory 45 MB\n",
        );
        assert_eq!(format!("{} {} {}", run.total_ms, run.cpu_ms, run.peak_mb), "100.5 150 45");
        assert_eq!(run.steps, [("load index".to_owned(), 1.5), ("refresh".to_owned(), 20.0)]);
        assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
    }

    #[test]
    fn options_are_read() {
        let args: Vec<String> = ["--binary", "a", "--binary", "b", "--runs", "5", "x", "--tier", "all"]
            .map(String::from)
            .to_vec();
        let options = parse(&args).unwrap();
        assert_eq!(options.binaries.len(), 2);
        assert_eq!(
            (options.runs, options.tiers.as_slice(), options.dirs.as_slice()),
            (5, &["all".to_owned()][..], &["x".to_owned()][..])
        );
        assert!(parse(&["--runs".to_owned(), "0".to_owned(), "x".to_owned()]).is_none());
        assert!(parse(&["--what".to_owned()]).is_none());
        assert!(parse(&[]).is_none());
        assert_eq!(parse(&["x".to_owned()]).unwrap().tiers, ["default", "all"]);
    }
}
