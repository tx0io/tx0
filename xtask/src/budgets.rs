//! `cargo xtask bench` without trees: per-stage budgets on the sample files of the
//! repository, small enough for CI.
//!
//! The stages are measured in process by the `stages` binary of this package: parsing and
//! analysing each language in MB/s, allocations per KiB, and what a finding costs after
//! the analysis. The warm path is measured end to end, with `tx0 check` on a tree of copies
//! of the samples. Budgets have wide margins, so that a slow or busy machine does not
//! fail them and a real regression of several times does.
//!
//! The hook is measured end to end too: `tx0 hook` after an edit of one file of a git
//! repository of the samples, at the 95th percentile.
//!
//! The `rulecost` binary measures what each rule costs on the samples, and no rule may take
//! more than [`RULE_SHARE`] of its language's analysis by itself. Facts that several rules
//! share, such as scopes, are not counted against the rule that happens to ask first.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::samples::SAMPLES;

/// A bound that a measurement must keep.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Limit {
    AtLeast(f64),
    AtMost(f64),
}

/// The budgets: stage, subject, bound. Speeds are floors, costs are ceilings. Allocation
/// counts do not depend on the machine, so their ceilings are close to what they are.
const BUDGETS: &[(&str, &str, Limit)] = &[
    ("parse", "go", Limit::AtLeast(8.0)),
    ("parse", "python", Limit::AtLeast(12.0)),
    ("parse", "typescript", Limit::AtLeast(8.0)),
    ("parse", "tsx", Limit::AtLeast(8.0)),
    ("parse", "java", Limit::AtLeast(12.0)),
    ("parse", "c", Limit::AtLeast(7.0)),
    ("analyze", "go", Limit::AtLeast(0.8)),
    ("analyze", "python", Limit::AtLeast(5.0)),
    ("analyze", "typescript", Limit::AtLeast(2.0)),
    ("analyze", "tsx", Limit::AtLeast(2.0)),
    ("analyze", "java", Limit::AtLeast(3.0)),
    ("analyze", "c", Limit::AtLeast(1.5)),
    // Each tier of a pack as a whole, so that a tier does not get slow by rules added to it
    // one at a time, each within its own budget.
    ("analyze-default", "go", Limit::AtLeast(TIER_FLOORS[0][0])),
    ("analyze-default", "python", Limit::AtLeast(TIER_FLOORS[0][1])),
    ("analyze-default", "typescript", Limit::AtLeast(TIER_FLOORS[0][2])),
    ("analyze-default", "tsx", Limit::AtLeast(TIER_FLOORS[0][3])),
    ("analyze-default", "java", Limit::AtLeast(TIER_FLOORS[0][4])),
    ("analyze-default", "c", Limit::AtLeast(TIER_FLOORS[0][5])),
    ("analyze-recommended", "go", Limit::AtLeast(TIER_FLOORS[1][0])),
    ("analyze-recommended", "python", Limit::AtLeast(TIER_FLOORS[1][1])),
    ("analyze-recommended", "typescript", Limit::AtLeast(TIER_FLOORS[1][2])),
    ("analyze-recommended", "tsx", Limit::AtLeast(TIER_FLOORS[1][3])),
    ("analyze-recommended", "java", Limit::AtLeast(TIER_FLOORS[1][4])),
    ("analyze-recommended", "c", Limit::AtLeast(TIER_FLOORS[1][5])),
    ("analyze-strict", "go", Limit::AtLeast(TIER_FLOORS[2][0])),
    ("analyze-strict", "python", Limit::AtLeast(TIER_FLOORS[2][1])),
    ("analyze-strict", "typescript", Limit::AtLeast(TIER_FLOORS[2][2])),
    ("analyze-strict", "tsx", Limit::AtLeast(TIER_FLOORS[2][3])),
    ("analyze-strict", "java", Limit::AtLeast(TIER_FLOORS[2][4])),
    ("analyze-strict", "c", Limit::AtLeast(TIER_FLOORS[2][5])),
    ("parse-allocations", "go", Limit::AtMost(15.0)),
    ("parse-allocations", "python", Limit::AtMost(8.0)),
    ("parse-allocations", "typescript", Limit::AtMost(10.0)),
    ("parse-allocations", "tsx", Limit::AtMost(28.0)),
    ("parse-allocations", "java", Limit::AtMost(6.5)),
    ("parse-allocations", "c", Limit::AtMost(31.0)),
    ("analyze-allocations", "go", Limit::AtMost(1200.0)),
    ("analyze-allocations", "python", Limit::AtMost(485.0)),
    ("analyze-allocations", "typescript", Limit::AtMost(400.0)),
    ("analyze-allocations", "tsx", Limit::AtMost(1000.0)),
    ("analyze-allocations", "java", Limit::AtMost(1165.0)),
    ("analyze-allocations", "c", Limit::AtMost(965.0)),
    ("findings", "json", Limit::AtMost(15_000.0)),
    ("warm", "sample", Limit::AtMost(250.0)),
    // The hook after an edit of one file, p95 in milliseconds, without a daemon as in CI.
    // The target on a quiet machine is 50; the ceiling leaves room for slow and busy ones.
    ("hook", "sample", Limit::AtMost(150.0)),
];

/// Floors in MB/s for the analysis with the rules of `default`, `recommended` and `strict`,
/// for go, python, typescript, tsx, java and c. A tier is a part of the next one, so its
/// floor is at least the floor of the whole pack at `all`.
const TIER_FLOORS: [[f64; 6]; 3] =
    [[0.8, 5.0, 2.0, 2.0, 3.0, 1.5], [0.8, 5.0, 2.0, 2.0, 3.0, 1.5], [0.8, 5.0, 2.0, 2.0, 3.0, 1.5]];

/// The most that one rule may cost of the analysis of its language on the samples, in
/// percent, without the shared facts it asks for. The costliest takes about 2.5 % now.
const RULE_SHARE: f64 = 10.0;

/// Copies of each sample in the tree for the warm path.
const COPIES: usize = 300;
const WARM_RUNS: usize = 15;

pub(crate) fn run(root: &Path) -> Vec<String> {
    if !crate::bench::build(root, &["tx0", "xtask"]) {
        return vec!["building tx0 and the stages benchmark failed".into()];
    }
    let mut measured = match stages(root) {
        Ok(measured) => measured,
        Err(error) => return vec![error],
    };
    match warm(root) {
        Ok(ms) => measured.push(("warm".into(), "sample".into(), ms, "ms".into())),
        Err(error) => return vec![error],
    }
    let work = crate::bench::target_dir(root).join(format!("bench-hook-{}", std::process::id()));
    let hook = crate::hookbench::sample_p95(root, &work);
    let _ = fs::remove_dir_all(&work);
    match hook {
        Ok(p95) => {
            measured.push(("hook".into(), "sample".into(), p95.as_secs_f64() * 1000.0, "ms-p95".into()));
        }
        Err(error) => return vec![error],
    }
    let mut problems = check(&measured);
    match rules(root) {
        Ok(over) => problems.extend(over),
        Err(error) => problems.push(error),
    }
    problems
}

/// Runs the `rulecost` binary on the samples with the budget per rule, prints its tables and
/// returns the rules above the budget.
fn rules(root: &Path) -> Result<Vec<String>, String> {
    let output = Command::new(crate::bench::target_dir(root).join("release/rulecost"))
        .arg("--samples")
        .arg(root)
        .args(["--top", "5", "--budget", &RULE_SHARE.to_string()])
        .output()
        .map_err(|e| format!("cannot run the rule cost benchmark: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    print!("{text}");
    let over: Vec<String> =
        text.lines().filter_map(|line| line.strip_prefix("budget: ")).map(str::to_owned).collect();
    if !output.status.success() && over.is_empty() {
        return Err(format!("the rule cost benchmark failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    Ok(over)
}

/// Prints every measurement with its budget and returns those that miss it.
fn check(measured: &[(String, String, f64, String)]) -> Vec<String> {
    let mut problems = Vec::new();
    println!("{:<20} {:<12} {:>10} {:<15} {:>12}", "stage", "subject", "value", "unit", "budget");
    for (stage, subject, value, unit) in measured {
        let limit = BUDGETS.iter().find(|(s, t, _)| s == stage && t == subject).map(|b| b.2);
        let (budget, ok) = match limit {
            Some(Limit::AtLeast(floor)) => (format!(">= {floor}"), *value >= floor),
            Some(Limit::AtMost(ceiling)) => (format!("<= {ceiling}"), *value <= ceiling),
            None => (String::new(), true),
        };
        println!(
            "{stage:<20} {subject:<12} {value:>10.1} {unit:<15} {budget:>12}{}",
            if ok { "" } else { "  FAILED" }
        );
        if !ok {
            problems.push(format!("{stage} {subject}: {value:.1} {unit}, budget {budget}"));
        }
    }
    for (stage, subject, _) in BUDGETS {
        if !measured.iter().any(|(s, t, ..)| s == stage && t == subject) {
            problems.push(format!("{stage} {subject}: not measured"));
        }
    }
    problems
}

/// The lines of the `stages` binary: `<stage> <subject> <value> <unit>`.
fn stages(root: &Path) -> Result<Vec<(String, String, f64, String)>, String> {
    let output = Command::new(crate::bench::target_dir(root).join("release/stages"))
        .arg(root)
        .output()
        .map_err(|e| format!("cannot run the stages benchmark: {e}"))?;
    if !output.status.success() {
        return Err(format!("the stages benchmark failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    Ok(read_stages(&String::from_utf8_lossy(&output.stdout)))
}

fn read_stages(text: &str) -> Vec<(String, String, f64, String)> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split(' ');
            let (stage, subject, value, unit) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            Some((stage.to_owned(), subject.to_owned(), value.parse().ok()?, unit.to_owned()))
        })
        .collect()
}

/// The median time of `tx0 check --tier all` on a tree of copies of the samples with
/// nothing changed, in milliseconds.
fn warm(root: &Path) -> Result<f64, String> {
    let work = crate::bench::target_dir(root).join(format!("bench-sample-{}", std::process::id()));
    let result = warm_in(root, &work);
    let _ = fs::remove_dir_all(&work);
    result
}

fn warm_in(root: &Path, work: &Path) -> Result<f64, String> {
    let tree = work.join("tree");
    for (_, path) in SAMPLES {
        let text = fs::read(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        let name = Path::new(path).file_name().unwrap_or_default();
        for i in 0..COPIES {
            let dir = tree.join(format!("d{}", i % 30)).join(format!("p{i}"));
            fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            fs::write(dir.join(name), &text).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    let binary = crate::bench::target_dir(root).join("release/tx0");
    let cache = work.join("cache");
    let check = || -> Result<Duration, String> {
        let start = Instant::now();
        let output = Command::new(&binary)
            .args(["check", "--tier", "all", "--format", "json"])
            .arg(&tree)
            .env("TX0_CACHE", &cache)
            .output()
            .map_err(|e| format!("cannot run tx0: {e}"))?;
        let elapsed = start.elapsed();
        if !matches!(output.status.code(), Some(0 | 1)) {
            return Err(format!("tx0 check failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        Ok(elapsed)
    };
    let cold = check()?;
    let mut times = (0..WARM_RUNS).map(|_| check()).collect::<Result<Vec<_>, _>>()?;
    times.sort_unstable();
    println!(
        "sample tree: {} files, cold {:.0} ms, warm median of {WARM_RUNS} runs {:.0} ms",
        SAMPLES.len() * COPIES,
        cold.as_secs_f64() * 1000.0,
        times[WARM_RUNS / 2].as_secs_f64() * 1000.0
    );
    Ok(times[WARM_RUNS / 2].as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::{BUDGETS, check, read_stages};
    use crate::samples::SAMPLES;

    #[test]
    fn stage_lines_are_read_and_checked() {
        let lines = read_stages("parse go 80.5 MB/s\nnot a line\nfindings json 900.0 ns-per-finding\n");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], ("parse".into(), "go".into(), 80.5, "MB/s".into()));
        let problems = check(&lines);
        assert!(problems.iter().any(|p| p == "parse python: not measured"), "{problems:?}");
        assert!(!problems.iter().any(|p| p.starts_with("parse go")), "{problems:?}");
        let slow = read_stages("parse go 1.0 MB/s\n");
        assert!(check(&slow).iter().any(|p| p.starts_with("parse go: 1.0 MB/s, budget >= ")));
        let costly = read_stages("findings json 99999.0 ns-per-finding\n");
        assert!(check(&costly).iter().any(|p| p.starts_with("findings json: 99999.0")));
    }

    #[test]
    fn every_sample_has_budgets() {
        for (label, _) in SAMPLES {
            for stage in [
                "parse",
                "analyze",
                "analyze-default",
                "analyze-recommended",
                "analyze-strict",
                "parse-allocations",
                "analyze-allocations",
            ] {
                assert!(BUDGETS.iter().any(|(s, t, _)| s == &stage && t == label), "{stage} {label}");
            }
        }
    }
}
