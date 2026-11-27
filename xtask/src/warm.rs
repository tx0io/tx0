//! `cargo xtask bench check <dir>`: the time of `tx0 check` on a tree with nothing changed,
//! on whatever system it runs on.
//!
//! One cold run fills the cache, then the warm runs are timed. The result is printed, and
//! added to the job summary when `GITHUB_STEP_SUMMARY` names one, so that the numbers of
//! each platform stand next to each other in CI. A run fails if tx0 fails (a gate failing
//! on findings is fine), or if the median warm run exceeds `--budget-ms`.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{env, fs};

use tx0_sys::process::{Usage, run};

struct Options {
    dir: String,
    runs: usize,
    budget: Option<Duration>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options { dir: String::new(), runs: 15, budget: None };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--runs" => options.runs = value()?.parse().map_err(|_| "--runs needs a number")?,
            "--budget-ms" => {
                options.budget =
                    Some(Duration::from_millis(value()?.parse().map_err(|_| "--budget-ms needs a number")?));
            }
            dir if options.dir.is_empty() && !dir.starts_with("--") => dir.clone_into(&mut options.dir),
            _ => return Err(format!("unexpected argument {arg}")),
        }
    }
    if options.dir.is_empty() || options.runs == 0 {
        return Err("usage: cargo xtask bench check <dir> [--runs N] [--budget-ms MS]".into());
    }
    Ok(options)
}

pub(crate) fn run_check(root: &Path, args: &[String]) -> Vec<String> {
    let options = match parse(args) {
        Ok(options) => options,
        Err(error) => return vec![error],
    };
    if !crate::bench::build_tx0(root) {
        return vec!["building tx0 failed".into()];
    }
    let binary = root.join("target/release").join(format!("tx0{}", env::consts::EXE_SUFFIX));
    let cache = root.join("target").join(format!("bench-check-{}", std::process::id()));
    let result = measure(&binary, &cache, &options);
    let _ = fs::remove_dir_all(&cache);
    match result {
        Ok(report) => {
            print!("{report}");
            if let Some(summary) = env::var_os("GITHUB_STEP_SUMMARY") {
                let file = fs::OpenOptions::new().append(true).create(true).open(summary);
                let _ = file.and_then(|mut f| f.write_all(report.as_bytes()));
            }
            Vec::new()
        }
        Err(problem) => vec![problem],
    }
}

fn measure(binary: &Path, cache: &Path, options: &Options) -> Result<String, String> {
    let cold = check(binary, cache, &options.dir)?;
    let mut warm = Vec::with_capacity(options.runs);
    for _ in 0..options.runs {
        warm.push(check(binary, cache, &options.dir)?);
    }
    warm.sort_by_key(|u| u.wall);
    let median = warm[warm.len() / 2];
    let p90 = warm[(warm.len() * 9).div_ceil(10).clamp(1, warm.len()) - 1];
    let mut report = String::new();
    let _ = writeln!(
        report,
        "\n| {} {} | wall | CPU | peak RSS |\n|---|---:|---:|---:|",
        env::consts::OS,
        env::consts::ARCH
    );
    for (label, usage) in [("cold", &cold), ("warm median", &median), ("warm p90", &p90)] {
        let _ =
            writeln!(report, "| {label} | {} | {} | {} |", ms(Some(usage.wall)), ms(usage.cpu()), mib(usage));
    }
    if let Some(budget) = options.budget
        && median.wall > budget
    {
        return Err(format!(
            "{report}\nwarm check took {}, above the budget of {}",
            ms(Some(median.wall)),
            ms(Some(budget))
        ));
    }
    Ok(report)
}

fn check(binary: &Path, cache: &Path, dir: &str) -> Result<Usage, String> {
    let usage = run(Command::new(binary)
        .args(["check", dir])
        .env("TX0_CACHE", cache)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null()))
    .map_err(|e| format!("cannot run tx0: {e}"))?;
    // 1 is a gate failing on findings, which is no failure of the check itself.
    if matches!(usage.status.code(), Some(0 | 1)) {
        return Ok(usage);
    }
    let again = Command::new(binary).args(["check", dir]).env("TX0_CACHE", cache).output();
    let stderr = again.map(|o| String::from_utf8_lossy(&o.stderr).into_owned()).unwrap_or_default();
    Err(format!("tx0 check {dir} failed: {}\n{stderr}", usage.status))
}

fn ms(duration: Option<Duration>) -> String {
    duration.map_or_else(|| "-".into(), |d| format!("{:.1} ms", d.as_secs_f64() * 1000.0))
}

#[allow(clippy::cast_precision_loss)]
fn mib(usage: &Usage) -> String {
    usage.peak_rss.map_or_else(|| "-".into(), |b| format!("{:.1} MiB", b as f64 / f64::from(1 << 20)))
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn arguments_are_read() {
        let options =
            parse(&["tree".into(), "--runs".into(), "3".into(), "--budget-ms".into(), "900".into()]).unwrap();
        assert_eq!((options.dir.as_str(), options.runs), ("tree", 3));
        assert_eq!(options.budget.unwrap().as_millis(), 900);
        assert!(parse(&[]).is_err());
        assert!(parse(&["a".into(), "b".into()]).is_err());
        assert!(parse(&["a".into(), "--runs".into(), "0".into()]).is_err());
    }
}
