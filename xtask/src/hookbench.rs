//! `cargo xtask bench hook`: the latency of `tx0 hook` after one edit, end to end, as a
//! coding agent's hook runner sees it.
//!
//! ```text
//! cargo xtask bench hook [--binary PATH] [--runs N] DIR[=FILE]...
//! ```
//!
//! Each DIR must be a git work tree. FILE (relative to DIR) is the file that is edited; by
//! default the first tracked file of 2 to 16 KiB in a language tx0 checks. Every run appends
//! a different comment line to the file, so the content is new and has to be analysed, and
//! runs `tx0 hook` with the JSON that Claude Code sends after an edit. The file is restored
//! afterwards. Runs are timed with a daemon (started first and waited for) and without
//! (`TX0_DAEMON=0`), each after a few runs to warm up, and reported as p50, p95 and max.

use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Runs per case unless `--runs` says otherwise.
const RUNS: usize = 40;
const WARMUP: usize = 3;

/// Processor time of the children of process `pid` that ended and were waited for, in
/// milliseconds, from `/proc` on Linux; clock ticks are hundredths of a second there.
fn children_cpu(pid: &str) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = stat.get(stat.rfind(')')? + 2..)?.split(' ');
    let user: u64 = fields.nth(13)?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some((user + system) * 10)
}

/// The target of the hook's p95 on the benchmark trees.
pub(crate) const TARGET: Duration = Duration::from_millis(50);

pub(crate) struct Options {
    binary: Option<PathBuf>,
    runs: usize,
    trees: Vec<(PathBuf, Option<String>)>,
}

pub(crate) fn parse(args: &[String]) -> Option<Options> {
    let mut options = Options { binary: None, runs: RUNS, trees: Vec::new() };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--binary" => options.binary = Some(PathBuf::from(rest.next()?)),
            "--runs" => options.runs = rest.next()?.parse().ok().filter(|n| *n > 0)?,
            other if other.starts_with('-') => return None,
            tree => {
                let (dir, file) = match tree.split_once('=') {
                    Some((dir, file)) => (dir, Some(file.to_owned())),
                    None => (tree, None),
                };
                options.trees.push((PathBuf::from(dir), file));
            }
        }
    }
    (!options.trees.is_empty()).then_some(options)
}

pub(crate) fn run(root: &Path, options: &Options) -> Vec<String> {
    let binary = if let Some(binary) = &options.binary {
        fs::canonicalize(binary).unwrap_or_else(|_| binary.clone())
    } else {
        if !crate::bench::build(root, &["tx0"]) {
            return vec!["building tx0 failed".into()];
        }
        crate::bench::target_dir(root).join("release/tx0")
    };
    let cache = crate::bench::target_dir(root).join(format!("bench-hook-cache-{}", std::process::id()));
    let mut problems = Vec::new();
    println!(
        "{:<32} {:<8} {:>5} {:>10} {:>10} {:>10} {:>10}",
        "tree", "daemon", "runs", "p50", "p95", "max", "cpu mean"
    );
    for (dir, file) in &options.trees {
        match measure_tree(&binary, &cache, dir, file.as_deref(), options.runs) {
            Ok(results) => {
                for (mode, times, cpu) in results {
                    println!(
                        "{:<32} {:<8} {:>5} {:>10} {:>10} {:>10} {:>10}",
                        crate::bench::shorten_to(&dir.to_string_lossy(), 32),
                        mode,
                        times.len(),
                        ms(percentile(&times, 50)),
                        ms(percentile(&times, 95)),
                        ms(percentile(&times, 100)),
                        cpu.map_or_else(|| "-".to_owned(), |c| format!("{c:.1} ms")),
                    );
                    if percentile(&times, 95) > TARGET {
                        println!("  p95 above the target of {}", ms(TARGET));
                    }
                }
            }
            Err(error) => problems.push(format!("{}: {error}", dir.display())),
        }
    }
    let _ = fs::remove_dir_all(&cache);
    problems
}

/// The times of a mode, sorted, and the mean processor time of a hook, where it is known.
type Times = (&'static str, Vec<Duration>, Option<f64>);

/// The times of both modes on one tree.
fn measure_tree(
    binary: &Path,
    cache: &Path,
    dir: &Path,
    file: Option<&str>,
    runs: usize,
) -> Result<Vec<Times>, String> {
    let dir = fs::canonicalize(dir).map_err(|e| e.to_string())?;
    let file = match file {
        Some(file) => file.to_owned(),
        None => pick_file(&dir)?,
    };
    let path = dir.join(&file);
    let original = fs::read(&path).map_err(|e| format!("{file}: {e}"))?;
    let result = (|| {
        let mut bench = Bench { binary, cache, dir: &dir, path: &path, original: &original, counter: 0 };
        let mut results = Vec::new();
        // A daemon may not start, for example when the system's watches run out; the hook
        // then works alone, which is measured anyway.
        match bench.with_daemon(runs) {
            Ok((daemon, cpu)) => results.push(("yes", daemon, cpu)),
            Err(error) => println!("{}: no daemon: {error}", dir.display()),
        }
        let (alone, cpu) = bench.alone(runs)?;
        results.push(("no", alone, cpu));
        Ok(results)
    })();
    fs::write(&path, &original).map_err(|e| format!("cannot restore {file}: {e}"))?;
    result
}

/// The first tracked file of 2 to 16 KiB with an extension tx0 checks.
fn pick_file(dir: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(dir)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !output.status.success() {
        return Err("not a git work tree".into());
    }
    let listing = String::from_utf8_lossy(&output.stdout);
    let mut names: Vec<&str> = listing.split('\0').filter(|p| comment_of(p).is_some()).collect();
    names.sort_unstable();
    names
        .into_iter()
        .find(|name| {
            !name.contains("test")
                && fs::metadata(dir.join(name)).is_ok_and(|m| (2048..=16384).contains(&m.len()))
        })
        .map(str::to_owned)
        .ok_or_else(|| "no file to edit; name one as DIR=FILE".into())
}

/// The line comment of a file's language, for the languages tx0 checks.
fn comment_of(path: &str) -> Option<&'static str> {
    let extension = path.rsplit_once('.')?.1;
    match extension {
        "go" | "c" | "h" | "java" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some("//"),
        "py" => Some("#"),
        _ => None,
    }
}

struct Bench<'a> {
    binary: &'a Path,
    cache: &'a Path,
    dir: &'a Path,
    path: &'a Path,
    original: &'a [u8],
    counter: usize,
}

impl Bench<'_> {
    fn command(&self) -> Command {
        let mut command = Command::new(self.binary);
        command
            .env("TX0_CACHE", self.cache)
            .env("TX0_SESSION", format!("bench-{}", std::process::id()))
            .current_dir(self.dir);
        command.env_remove("CI");
        command
    }

    /// Edits the file, so that its content is one the cache has not seen.
    fn edit(&mut self) -> Result<(), String> {
        self.counter += 1;
        let comment = comment_of(&self.path.to_string_lossy()).unwrap_or("//");
        let mut text = self.original.to_vec();
        if !text.ends_with(b"\n") {
            text.push(b'\n');
        }
        let line = format!("{comment} tx0 bench edit {} {}\n", std::process::id(), self.counter);
        text.extend_from_slice(line.as_bytes());
        fs::write(self.path, text).map_err(|e| e.to_string())
    }

    /// One hook after one edit, timed from the start of the process to its end.
    fn hook(&mut self, daemon: bool) -> Result<(Duration, String), String> {
        self.edit()?;
        let input = format!(
            "{{\"session_id\":\"bench\",\"cwd\":{},\"hook_event_name\":\"PostToolUse\",\"tool_name\":\"Edit\",\"tool_input\":{{\"file_path\":{}}}}}",
            json_string(&self.dir.to_string_lossy()),
            json_string(&self.path.to_string_lossy())
        );
        let mut command = self.command();
        command.arg("hook").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if !daemon {
            command.env("TX0_DAEMON", "0");
        }
        let start = Instant::now();
        let mut child = command.spawn().map_err(|e| format!("cannot run tx0: {e}"))?;
        child.stdin.take().expect("piped").write_all(input.as_bytes()).map_err(|e| e.to_string())?;
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        let elapsed = start.elapsed();
        if !matches!(output.status.code(), Some(0 | 2)) {
            return Err(format!("tx0 hook failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        Ok((elapsed, String::from_utf8_lossy(&output.stderr).into_owned()))
    }

    /// Sorted times and the mean processor time of the hook processes, and of the requests
    /// of the daemon `daemon` when there is one.
    fn times(&mut self, runs: usize, daemon: Option<u32>) -> Result<(Vec<Duration>, Option<f64>), String> {
        for _ in 0..WARMUP {
            self.hook(daemon.is_some())?;
        }
        let cpu = || {
            let own = children_cpu("self")?;
            let served = match daemon {
                Some(pid) => children_cpu(&pid.to_string())?,
                None => 0,
            };
            Some(own + served)
        };
        let before = cpu();
        let mut times =
            (0..runs).map(|_| self.hook(daemon.is_some()).map(|(t, _)| t)).collect::<Result<Vec<_>, _>>()?;
        #[allow(clippy::cast_precision_loss)]
        let mean = before.zip(cpu()).map(|(a, b)| (b - a) as f64 / runs as f64);
        times.sort_unstable();
        Ok((times, mean))
    }

    fn alone(&mut self, runs: usize) -> Result<(Vec<Duration>, Option<f64>), String> {
        self.times(runs, None)
    }

    /// Starts a daemon, waits until it answers, measures and stops it.
    fn with_daemon(&mut self, runs: usize) -> Result<(Vec<Duration>, Option<f64>), String> {
        let mut daemon = Daemon(
            self.command()
                .args(["daemon", "--idle", "10m"])
                .arg(self.dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("cannot start the daemon: {e}"))?,
        );
        let deadline = Instant::now() + Duration::from_secs(300);
        loop {
            let mut probe = self.command();
            let answered = probe
                .args(["check", "--timings", "--format", "json"])
                .arg(self.path)
                .output()
                .is_ok_and(|o| String::from_utf8_lossy(&o.stderr).contains("answered by the daemon"));
            if answered {
                break;
            }
            if let Ok(Some(status)) = daemon.0.try_wait() {
                return Err(format!("the daemon ended: {status}"));
            }
            if Instant::now() > deadline {
                return Err("the daemon did not answer within 5 minutes".into());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let times = self.times(runs, Some(daemon.0.id()));
        daemon.stop();
        times
    }
}

/// A daemon that is stopped when dropped.
struct Daemon(Child);

impl Daemon {
    fn stop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.stop();
    }
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(crate) fn percentile(sorted: &[Duration], p: usize) -> Duration {
    let rank = (sorted.len() * p).div_ceil(100).clamp(1, sorted.len());
    sorted[rank - 1]
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

/// The p95 of the hook on a git repository of the sample files, without a daemon, as CI
/// runs it; for the budget of `cargo xtask bench`.
pub(crate) fn sample_p95(root: &Path, work: &Path) -> Result<Duration, String> {
    let tree = work.join("hook-tree");
    fs::create_dir_all(&tree).map_err(|e| e.to_string())?;
    for (_, path) in crate::samples::SAMPLES {
        let name = Path::new(path).file_name().unwrap_or_default();
        fs::copy(root.join(path), tree.join(name)).map_err(|e| format!("{path}: {e}"))?;
    }
    let git = |args: &[&str]| -> Result<(), String> {
        let status = Command::new("git")
            .args(["-c", "user.name=bench", "-c", "user.email=bench@example.com"])
            .args(args)
            .current_dir(&tree)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if status.success() { Ok(()) } else { Err(format!("git {} failed", args.join(" "))) }
    };
    git(&["init", "-q"])?;
    git(&["add", "."])?;
    git(&["commit", "-q", "-m", "samples"])?;
    let binary = crate::bench::target_dir(root).join("release/tx0");
    let cache = work.join("hook-cache");
    let path = tree.join("real_server.go");
    let original = fs::read(&path).map_err(|e| e.to_string())?;
    let mut bench =
        Bench { binary: &binary, cache: &cache, dir: &tree, path: &path, original: &original, counter: 0 };
    let (times, _) = bench.alone(RUNS)?;
    println!(
        "hook after an edit, sample repository: p50 {}, p95 {}, max {}",
        ms(percentile(&times, 50)),
        ms(percentile(&times, 95)),
        ms(percentile(&times, 100))
    );
    Ok(percentile(&times, 95))
}

#[cfg(test)]
mod tests {
    use super::{comment_of, json_string, parse};

    #[test]
    fn options_and_helpers() {
        let options = parse(&["--runs".into(), "5".into(), "a".into(), "b=src/x.go".into()]).unwrap();
        assert_eq!(options.runs, 5);
        assert_eq!(options.trees.len(), 2);
        assert_eq!(options.trees[1].1.as_deref(), Some("src/x.go"));
        assert!(parse(&[]).is_none());
        assert!(parse(&["--bad".into(), "a".into()]).is_none());
        assert_eq!(comment_of("a/b.py"), Some("#"));
        assert_eq!(comment_of("a/b.rs"), None);
        assert_eq!(json_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }
}
