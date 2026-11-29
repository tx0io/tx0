//! The validation run: what tx0 does on a fixed selection of projects of the corpus, as the
//! numbers that public claims about it rest on.
//!
//! For each project it records the files and lines, a cold and a warm check at the default
//! tier (wall time, CPU time and peak memory, measured with `/usr/bin/time`), every crash,
//! panic or timeout, the findings outside test code per thousand lines, how many of them
//! were judged true in `docs/calibration/verdicts.tsv`, and the time the agent hook takes
//! for one edited file. `docs/calibration/validation.md` and `validation.json` hold the
//! results with medians, 90th percentiles, worst cases and summaries per language.

// Counts become floating point only for rates and percentiles.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tx0_fingerprint::Fingerprint;
use tx0_rule::LanguagePack;

use super::paths::{excluded, is_test};
use super::run::{config, config_at, count_lines, packs};
use super::stats::{Stored, Verdict, compact, read_verdicts};
use super::{Corpus, Options, Project};

pub(crate) const MARKDOWN: &str = "docs/calibration/validation.md";
pub(crate) const JSON: &str = "docs/calibration/validation.json";

/// How many projects are validated unless `--count` says otherwise.
const COUNT: usize = 100;

/// One measured run of the binary.
#[derive(Clone, Debug, Default)]
struct Run {
    wall: f64,
    cpu: f64,
    rss_mb: f64,
    /// What went wrong: a panic, a crash, an exit code that means an error, a timeout.
    failure: Option<String>,
}

/// What the validation found for one project.
#[derive(Clone, Debug, Default)]
struct Result {
    files: u64,
    lines: u64,
    code_lines: u64,
    cold: Run,
    warm: Run,
    hook: Option<Run>,
    hook_file: String,
    /// Findings at the default tier outside test code.
    findings: usize,
    judged: usize,
    judged_true: usize,
    load_before: f64,
    load_after: f64,
}

impl Result {
    fn failures(&self) -> Vec<String> {
        [Some(&self.cold), Some(&self.warm), self.hook.as_ref()]
            .into_iter()
            .flatten()
            .filter_map(|r| r.failure.clone())
            .collect()
    }

    fn per_kloc(&self) -> f64 {
        if self.code_lines == 0 { 0.0 } else { self.findings as f64 * 1000.0 / self.code_lines as f64 }
    }

    /// One line of `key=value` fields, kept between runs.
    fn store(&self) -> String {
        let run = |r: &Run| {
            format!("{:.3},{:.3},{:.1},{}", r.wall, r.cpu, r.rss_mb, r.failure.clone().unwrap_or_default())
        };
        format!(
            "files={}\tlines={}\tcode_lines={}\tcold={}\twarm={}\thook={}\thook_file={}\tfindings={}\t\
             judged={}\tjudged_true={}\tload_before={:.2}\tload_after={:.2}\n",
            self.files,
            self.lines,
            self.code_lines,
            run(&self.cold),
            run(&self.warm),
            self.hook.as_ref().map_or_else(String::new, run),
            self.hook_file,
            self.findings,
            self.judged,
            self.judged_true,
            self.load_before,
            self.load_after
        )
    }

    fn load(text: &str) -> Option<Self> {
        let fields: BTreeMap<&str, &str> =
            text.trim_end().split('\t').filter_map(|f| f.split_once('=')).collect();
        let run = |text: &str| -> Option<Run> {
            let mut parts = text.splitn(4, ',');
            Some(Run {
                wall: parts.next()?.parse().ok()?,
                cpu: parts.next()?.parse().ok()?,
                rss_mb: parts.next()?.parse().ok()?,
                failure: parts.next().filter(|f| !f.is_empty()).map(str::to_owned),
            })
        };
        Some(Self {
            files: fields.get("files")?.parse().ok()?,
            lines: fields.get("lines")?.parse().ok()?,
            code_lines: fields.get("code_lines")?.parse().ok()?,
            cold: run(fields.get("cold")?)?,
            warm: run(fields.get("warm")?)?,
            hook: fields.get("hook").and_then(|h| run(h)),
            hook_file: (*fields.get("hook_file")?).to_owned(),
            findings: fields.get("findings")?.parse().ok()?,
            judged: fields.get("judged")?.parse().ok()?,
            judged_true: fields.get("judged_true")?.parse().ok()?,
            load_before: fields.get("load_before")?.parse().ok()?,
            load_after: fields.get("load_after")?.parse().ok()?,
        })
    }
}

/// The projects to validate: as many from each language as the count allows, spread evenly
/// over the sizes of that language's projects, from the smallest to the largest. The
/// choice depends only on `corpus.tsv` and on which trees are there.
fn select<'a>(corpus: &'a Corpus, options: &'a Options) -> Vec<&'a Project> {
    let mut by_lang: BTreeMap<&str, Vec<&Project>> = BTreeMap::new();
    for project in corpus.present(options) {
        by_lang.entry(project.lang.as_str()).or_default().push(project);
    }
    let count = options.count.unwrap_or(COUNT);
    let langs = by_lang.len().max(1);
    let mut chosen = Vec::new();
    for (i, projects) in by_lang.values_mut().enumerate() {
        projects.sort_by(|a, b| (a.size_kb, &a.name).cmp(&(b.size_kb, &b.name)));
        let quota = (count / langs + usize::from(i < count % langs)).min(projects.len());
        let n = projects.len();
        let mut picked = BTreeSet::new();
        for k in 0..quota {
            let index = if quota == 1 { n / 2 } else { (k * (n - 1) + (quota - 1) / 2) / (quota - 1) };
            picked.insert(index);
        }
        chosen.extend(picked.into_iter().map(|i| projects[i]));
    }
    chosen
}

pub(crate) fn run(root: &Path, corpus: &Corpus, options: &Options) -> Vec<String> {
    let binary = if let Some(binary) = &options.binary {
        binary.clone()
    } else {
        if !crate::bench::build(root, &["tx0"]) {
            return vec!["building tx0 failed".into()];
        }
        crate::bench::target_dir(root).join("release/tx0")
    };
    let Ok(bytes) = fs::read(&binary) else { return vec![format!("cannot read {}", binary.display())] };
    let version = Fingerprint::of_bytes("tx0 validate binary", &bytes).to_hex();
    let projects = select(corpus, options);
    if projects.is_empty() {
        return vec![format!(
            "no projects under {}; run `cargo xtask calibrate fetch`",
            corpus.dir.display()
        )];
    }
    let packs = packs();
    let verdicts = read_verdicts(root);
    let timeout = options.timeout.unwrap_or(1800);
    let mut problems = Vec::new();
    let mut results = Vec::new();
    for project in &projects {
        let stored = corpus.work().join("validate").join(&project.lang).join(format!("{}.txt", project.name));
        let key = format!(
            "{version} {}",
            fs::read_to_string(corpus.tree(project).join(super::fetch::MARKER)).unwrap_or_default().trim()
        );
        let previous = fs::read_to_string(&stored).ok().and_then(|text| {
            let (first, rest) = text.split_once('\n')?;
            (first == key).then(|| Result::load(rest)).flatten()
        });
        let result = if let Some(result) = previous {
            result
        } else {
            match validate(corpus, project, &binary, &packs, &verdicts, timeout) {
                Ok(result) => {
                    let _ = fs::create_dir_all(stored.parent().expect("has a parent"));
                    let _ = fs::write(&stored, format!("{key}\n{}", result.store()));
                    println!(
                        "validated {} ({:.1} s cold, {:.1} s warm)",
                        project.key(),
                        result.cold.wall,
                        result.warm.wall
                    );
                    result
                }
                Err(error) => {
                    problems.push(format!("{}: {error}", project.key()));
                    continue;
                }
            }
        };
        for failure in result.failures() {
            problems.push(format!("{}: {failure}", project.key()));
        }
        results.push((*project, result));
    }
    let machine = machine(&binary, root);
    let summary = Summary::of(&results);
    let written = fs::write(root.join(JSON), json(&machine, &summary, &results))
        .and_then(|()| fs::write(root.join(MARKDOWN), markdown(&machine, &summary, &results, timeout)));
    if let Err(error) = written {
        problems.push(format!("cannot write the validation: {error}"));
    }
    if let Err(error) = mark_manifest(corpus, &projects) {
        problems.push(error);
    }
    problems
}

/// Measures one project: a cold check with an empty cache, a warm check, and the hook for
/// one edited file.
fn validate(
    corpus: &Corpus,
    project: &Project,
    binary: &Path,
    packs: &[LanguagePack],
    verdicts: &[Stored],
    timeout: u64,
) -> std::result::Result<Result, String> {
    let tree = corpus.tree(project);
    let work = corpus.work().join("validate-run");
    let cache = work.join("cache");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    fs::write(tree.join("tx0.toml"), config_at("default"))
        .map_err(|e| format!("cannot write tx0.toml: {e}"))?;
    let mut result = Result { load_before: load(), ..Result::default() };
    for line in count_lines(&tree, packs).lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [_, kind, files, lines] = f[..] else { continue };
        let (files, lines): (u64, u64) = (files.parse().unwrap_or(0), lines.parse().unwrap_or(0));
        result.files += files;
        result.lines += lines;
        if kind == "code" {
            result.code_lines += lines;
        }
    }
    let check = |out: &Path| {
        let mut command = Command::new(binary);
        command.arg("check").arg(&tree).arg("--root").arg(&tree).args([
            "--tier",
            "default",
            "--format",
            "json",
            "--max-findings",
            "0",
        ]);
        measure(&command, &cache, &work, timeout, Some(out), &[0, 1])
    };
    let output = work.join("cold.json");
    result.cold = check(&output);
    let compacted = compact(&fs::read_to_string(&output).unwrap_or_default());
    let key = project.key();
    let judged: BTreeMap<(&str, &str), Verdict> = verdicts
        .iter()
        .filter(|v| v.project == key)
        .map(|v| ((v.rule.as_str(), v.identity.as_str()), v.verdict))
        .collect();
    for line in compacted.lines() {
        let f: Vec<&str> = line.splitn(6, '\t').collect();
        let [rule, path, _, identity, ..] = f[..] else { continue };
        if is_test(path) {
            continue;
        }
        result.findings += 1;
        if let Some(verdict) = judged.get(&(rule, identity)) {
            result.judged += 1;
            result.judged_true += usize::from(*verdict == Verdict::True);
        }
    }
    result.warm = check(&work.join("warm.json"));
    if let Some(file) = edited_file(&tree, packs) {
        result.hook_file = file.strip_prefix(&tree).unwrap_or(&file).display().to_string();
        result.hook = Some(hook(binary, &tree, &file, &cache, &work, timeout)?);
    }
    result.load_after = load();
    let _ = fs::write(tree.join("tx0.toml"), config());
    let _ = fs::remove_dir_all(&work);
    Ok(result)
}

/// Runs the hook for `file` as if an agent had just changed it: the file gets a new line
/// at its end, written as a new file so that a tree of hard links keeps its original, and
/// is put back afterwards.
fn hook(
    binary: &Path,
    tree: &Path,
    file: &Path,
    cache: &Path,
    work: &Path,
    timeout: u64,
) -> std::result::Result<Run, String> {
    let original = file.with_extension("tx0-original");
    let edited = file.with_extension("tx0-edited");
    let mut text = fs::read(file).map_err(|e| e.to_string())?;
    text.push(b'\n');
    fs::hard_link(file, &original).map_err(|e| format!("cannot keep {}: {e}", file.display()))?;
    let edit = fs::write(&edited, &text).and_then(|()| fs::rename(&edited, file));
    let run = edit.map(|()| {
        let mut command = Command::new(binary);
        command.arg("hook").arg("--root").arg(tree).arg(file);
        measure(&command, cache, work, timeout, None, &[0, 2])
    });
    let restored = fs::rename(&original, file);
    let _ = fs::remove_file(&edited);
    restored.map_err(|e| format!("cannot restore {}: {e}", file.display()))?;
    run.map_err(|e| format!("cannot edit {}: {e}", file.display()))
}

/// A source file to edit for the hook: of the files outside test code that a pack reads,
/// between 2 and 64 kilobytes, the one in the middle by path.
fn edited_file(tree: &Path, packs: &[LanguagePack]) -> Option<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![tree.to_owned()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_dir() {
                if entry.file_name() != ".git" {
                    stack.push(path);
                }
                continue;
            }
            let Some(relative) = path.strip_prefix(tree).ok().and_then(Path::to_str) else { continue };
            let size = entry.metadata().map_or(0, |m| m.len());
            if kind.is_file()
                && (2048..=65536).contains(&size)
                && !excluded(relative)
                && !is_test(relative)
                && packs.iter().any(|p| p.handles(relative))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found.get(found.len() / 2).cloned()
}

/// Runs a command under `timeout`, measured by `/usr/bin/time`, with `cache` as its cache.
fn measure(
    command: &Command,
    cache: &Path,
    work: &Path,
    timeout: u64,
    stdout: Option<&Path>,
    ok: &[i32],
) -> Run {
    let times = work.join("time.txt");
    let _ = fs::remove_file(&times);
    let program = command.get_program().to_owned();
    let args: Vec<_> = command.get_args().map(ToOwned::to_owned).collect();
    // `time` outside `timeout`, so that it counts the checker, which `timeout` waits for.
    let mut wrapped = Command::new("/usr/bin/time");
    wrapped
        .args(["-f", "%e %U %S %M %x", "-o"])
        .arg(&times)
        .args(["timeout", "-k", "10", &timeout.to_string()])
        .arg(program)
        .args(args)
        .env("TX0_CACHE", cache);
    let output = match wrapped.output() {
        Ok(output) => output,
        Err(error) => return Run { failure: Some(format!("cannot run: {error}")), ..Run::default() },
    };
    if let Some(path) = stdout {
        let _ = fs::write(path, &output.stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = fs::read_to_string(&times).unwrap_or_default();
    // `time` writes a line about a signal before its own line when the command was killed.
    let fields: Vec<f64> =
        text.lines().last().unwrap_or("").split_whitespace().filter_map(|f| f.parse().ok()).collect();
    let mut run = Run::default();
    if let [wall, user, system, rss, ..] = fields[..] {
        run = Run { wall, cpu: user + system, rss_mb: rss / 1024.0, failure: None };
    }
    let code = output.status.code();
    run.failure = if matches!(code, Some(124 | 137)) {
        Some(format!("timeout after {timeout} s"))
    } else if stderr.contains("panicked at") {
        Some(format!("panic: {}", first_line(&stderr)))
    } else if text.contains("signal") || code.is_none() {
        Some(format!("crash: {}", first_line(&text)))
    } else if !code.is_some_and(|c| ok.contains(&c)) {
        Some(format!("exit code {}: {}", code.unwrap_or(-1), first_line(&stderr)))
    } else {
        None
    };
    run
}

fn first_line(text: &str) -> String {
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .chars()
        .take(160)
        .collect::<String>()
        .replace('\t', " ")
}

/// The load average of the last minute.
fn load() -> f64 {
    fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|t| t.split_whitespace().next()?.parse().ok())
        .unwrap_or(0.0)
}

/// The machine and the binary the numbers were measured with.
struct Machine {
    cpu: String,
    threads: usize,
    memory_gb: f64,
    kernel: String,
    tx0: String,
    commit: String,
    date: String,
}

fn machine(binary: &Path, root: &Path) -> Machine {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let cpu = cpuinfo
        .lines()
        .find_map(|l| {
            l.strip_prefix("model name").and_then(|r| r.split_once(':')).map(|(_, v)| v.trim().to_owned())
        })
        .unwrap_or_default();
    let memory_kb: f64 = fs::read_to_string("/proc/meminfo")
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse().ok())
        .unwrap_or(0.0);
    let text = |mut command: Command| {
        command
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default()
    };
    let mut version = Command::new(binary);
    version.arg("--version");
    let mut commit = Command::new("git");
    commit.args(["rev-parse", "--short", "HEAD"]).current_dir(root);
    let mut date = Command::new("date");
    date.args(["-u", "+%Y-%m-%d"]);
    Machine {
        cpu,
        threads: std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
        memory_gb: memory_kb / 1024.0 / 1024.0,
        kernel: fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().to_owned(),
        tx0: text(version),
        commit: text(commit),
        date: text(date),
    }
}

/// Median, 90th percentile and worst value of one measure.
#[derive(Clone, Copy, Debug, Default)]
struct Spread {
    median: f64,
    p90: f64,
    worst: f64,
}

impl Spread {
    /// Nearest-rank percentiles; `higher_is_worse` picks the worst end.
    fn of(mut values: Vec<f64>, higher_is_worse: bool) -> Option<Self> {
        if values.is_empty() {
            return None;
        }
        values.sort_by(f64::total_cmp);
        if !higher_is_worse {
            values.reverse();
        }
        let rank = |p: f64| values[((p * values.len() as f64).ceil() as usize).clamp(1, values.len()) - 1];
        Some(Self { median: rank(0.5), p90: rank(0.9), worst: values[values.len() - 1] })
    }
}

/// The measures over a group of projects.
#[derive(Debug, Default)]
struct Group {
    projects: usize,
    files: u64,
    lines: u64,
    failures: usize,
    findings: usize,
    judged: usize,
    judged_true: usize,
    measures: Vec<(&'static str, Option<Spread>)>,
}

/// The run, if it did not fail.
fn ok(r: &Run) -> Option<&Run> {
    r.failure.is_none().then_some(r)
}

impl Group {
    fn of(results: &[&(&Project, Result)]) -> Self {
        let get = |f: &dyn Fn(&Result) -> Option<f64>, worse_high: bool| {
            Spread::of(results.iter().filter_map(|(_, r)| f(r)).collect(), worse_high)
        };
        let measures = vec![
            ("cold_wall_s", get(&|r| ok(&r.cold).map(|c| c.wall), true)),
            ("cold_cpu_s", get(&|r| ok(&r.cold).map(|c| c.cpu), true)),
            ("cold_peak_rss_mb", get(&|r| ok(&r.cold).map(|c| c.rss_mb), true)),
            (
                "cold_kloc_per_s",
                get(
                    &|r| ok(&r.cold).filter(|c| c.wall > 0.0).map(|c| r.lines as f64 / 1000.0 / c.wall),
                    false,
                ),
            ),
            ("warm_wall_s", get(&|r| ok(&r.warm).map(|c| c.wall), true)),
            ("warm_cpu_s", get(&|r| ok(&r.warm).map(|c| c.cpu), true)),
            ("warm_peak_rss_mb", get(&|r| ok(&r.warm).map(|c| c.rss_mb), true)),
            ("hook_wall_s", get(&|r| r.hook.as_ref().and_then(ok).map(|c| c.wall), true)),
            ("default_findings_per_kloc", get(&|r| Some(r.per_kloc()), true)),
            (
                "judged_true_share",
                get(&|r| (r.judged > 0).then(|| r.judged_true as f64 / r.judged as f64), false),
            ),
        ];
        Self {
            projects: results.len(),
            files: results.iter().map(|(_, r)| r.files).sum(),
            lines: results.iter().map(|(_, r)| r.lines).sum(),
            failures: results.iter().map(|(_, r)| r.failures().len()).sum(),
            findings: results.iter().map(|(_, r)| r.findings).sum(),
            judged: results.iter().map(|(_, r)| r.judged).sum(),
            judged_true: results.iter().map(|(_, r)| r.judged_true).sum(),
            measures,
        }
    }

    fn judged_share(&self) -> Option<f64> {
        (self.judged > 0).then(|| self.judged_true as f64 / self.judged as f64)
    }
}

struct Summary {
    all: Group,
    langs: BTreeMap<String, Group>,
}

impl Summary {
    fn of(results: &[(&Project, Result)]) -> Self {
        let all: Vec<&(&Project, Result)> = results.iter().collect();
        let mut by_lang: BTreeMap<String, Vec<&(&Project, Result)>> = BTreeMap::new();
        for result in results {
            by_lang.entry(result.0.lang.clone()).or_default().push(result);
        }
        Self { all: Group::of(&all), langs: by_lang.into_iter().map(|(l, r)| (l, Group::of(&r))).collect() }
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn number(value: f64) -> String {
    if value.is_finite() { format!("{}", (value * 1000.0).round() / 1000.0) } else { "null".into() }
}

fn group_json(group: &Group) -> String {
    let mut out = format!(
        "{{\"projects\": {}, \"files\": {}, \"lines\": {}, \"failures\": {}, \"default_findings\": {}, \
         \"judged\": {}, \"judged_true\": {}, \"judged_true_share\": {}",
        group.projects,
        group.files,
        group.lines,
        group.failures,
        group.findings,
        group.judged,
        group.judged_true,
        group.judged_share().map_or_else(|| "null".into(), number)
    );
    for (name, spread) in &group.measures {
        let _ = match spread {
            Some(s) => write!(
                out,
                ", {}: {{\"median\": {}, \"p90\": {}, \"worst\": {}}}",
                escape(name),
                number(s.median),
                number(s.p90),
                number(s.worst)
            ),
            None => write!(out, ", {}: null", escape(name)),
        };
    }
    out.push('}');
    out
}

fn run_json(run: Option<&Run>) -> String {
    run.map_or_else(
        || "null".into(),
        |r| {
            format!(
                "{{\"wall_s\": {}, \"cpu_s\": {}, \"peak_rss_mb\": {}, \"failure\": {}}}",
                number(r.wall),
                number(r.cpu),
                number(r.rss_mb),
                r.failure.as_deref().map_or_else(|| "null".into(), escape)
            )
        },
    )
}

fn json(machine: &Machine, summary: &Summary, results: &[(&Project, Result)]) -> String {
    let mut out = String::from("{\n");
    let _ = writeln!(
        out,
        "  \"generated_by\": \"cargo xtask calibrate --validate\",\n  \"date\": {},\n  \"tx0\": {},\n  \
         \"commit\": {},\n  \"tier\": \"default\",\n  \"machine\": {{\"cpu\": {}, \"threads\": {}, \
         \"memory_gb\": {}, \"kernel\": {}}},",
        escape(&machine.date),
        escape(&machine.tx0),
        escape(&machine.commit),
        escape(&machine.cpu),
        machine.threads,
        number(machine.memory_gb),
        escape(&machine.kernel)
    );
    let _ = writeln!(out, "  \"summary\": {},", group_json(&summary.all));
    out.push_str("  \"languages\": {");
    for (i, (lang, group)) in summary.langs.iter().enumerate() {
        let _ = write!(out, "{}\n    {}: {}", if i == 0 { "" } else { "," }, escape(lang), group_json(group));
    }
    out.push_str("\n  },\n  \"projects\": [");
    for (i, (project, r)) in results.iter().enumerate() {
        let _ = write!(
            out,
            "{}\n    {{\"lang\": {}, \"repo\": {}, \"commit\": {}, \"files\": {}, \"lines\": {}, \"code_lines\": {}, \
             \"cold\": {}, \"warm\": {}, \"hook\": {}, \"hook_file\": {}, \"default_findings\": {}, \
             \"default_findings_per_kloc\": {}, \"judged\": {}, \"judged_true\": {}, \"failures\": {}, \
             \"load_before\": {}, \"load_after\": {}}}",
            if i == 0 { "" } else { "," },
            escape(&project.lang),
            escape(&project.repo),
            escape(&project.commit),
            r.files,
            r.lines,
            r.code_lines,
            run_json(Some(&r.cold)),
            run_json(Some(&r.warm)),
            run_json(r.hook.as_ref()),
            escape(&r.hook_file),
            r.findings,
            number(r.per_kloc()),
            r.judged,
            r.judged_true,
            r.failures().len(),
            number(r.load_before),
            number(r.load_after)
        );
    }
    out.push_str("\n  ]\n}\n");
    out
}

fn cell(spread: Option<Spread>, digits: usize, percent: bool) -> String {
    spread.map_or_else(String::new, |s| {
        let f = |v: f64| if percent { format!("{:.0} %", v * 100.0) } else { format!("{v:.digits$}") };
        format!("{} / {} / {}", f(s.median), f(s.p90), f(s.worst))
    })
}

fn markdown(machine: &Machine, summary: &Summary, results: &[(&Project, Result)], timeout: u64) -> String {
    let mut out = String::from(
        "# Validation\n\nThis file is generated by `cargo xtask calibrate --validate`; the same numbers are in\n\
         [validation.json](validation.json). They are what public claims about tx0's speed, memory,\n\
         robustness and findings rest on. [README.md](README.md) describes the corpus they come from.\n\n",
    );
    let loads: Vec<f64> = results.iter().flat_map(|(_, r)| [r.load_before, r.load_after]).collect();
    let load = Spread::of(loads, true).unwrap_or_default();
    let _ = write!(
        out,
        "## Method\n\n\
         - {} projects of the corpus, as many from each language as the count allows, spread evenly over\n  \
         the sizes of that language's projects. The choice depends only on `corpus.tsv`.\n\
         - Release build `{}` at commit `{}`, measured on {}.\n\
         - Machine: {}, {} threads, {:.0} GB of memory, Linux {}. Other work ran on the machine at the same\n  \
         time: the load average of the last minute was {:.1} in the median and {:.1} at most, so the times are\n  \
         upper bounds for an idle machine.\n\
         - Each project is checked at tier `default` with an empty cache (cold), then again with the cache of\n  \
         the first check (warm). Wall time, CPU time (user and system) and peak resident memory come from\n  \
         `/usr/bin/time`. A run that panics, is killed by a signal, exits with an error code or takes longer\n  \
         than {timeout} s counts as a failure.\n\
         - Hook: after the warm check, one source file outside test code (between 2 and 64 KB) gets a new\n  \
         line, and `tx0 hook --root <project> <file>` is timed, as an agent's edit hook would run it.\n\
         - Findings are those at tier `default` outside test code, per thousand lines of code outside tests.\n  \
         Judged findings are those with a verdict in [verdicts.tsv](verdicts.tsv).\n\n",
        results.len(),
        machine.tx0,
        machine.commit,
        machine.date,
        machine.cpu,
        machine.threads,
        machine.memory_gb,
        machine.kernel,
        load.median,
        load.worst
    );
    let groups: Vec<(&str, &Group)> = std::iter::once(("all", &summary.all))
        .chain(summary.langs.iter().map(|(l, g)| (l.as_str(), g)))
        .collect();
    out.push_str(
        "## Summary\n\nEach cell shows the median, the 90th percentile and the worst project.\n\n\
         | Projects | Files | Lines | Failures | Cold wall (s) | Cold CPU (s) | Cold RSS (MB) | Warm wall (s) | \
         Hook (s) | Default findings per KLOC | Judged true |\n|---|---:|---:|---:|---|---|---|---|---|---|---|\n",
    );
    for (name, g) in &groups {
        let m = |key: &str| g.measures.iter().find(|(k, _)| *k == key).and_then(|(_, s)| *s);
        let _ = writeln!(
            out,
            "| {name} ({}) | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            g.projects,
            g.files,
            g.lines,
            g.failures,
            cell(m("cold_wall_s"), 2, false),
            cell(m("cold_cpu_s"), 2, false),
            cell(m("cold_peak_rss_mb"), 0, false),
            cell(m("warm_wall_s"), 2, false),
            cell(m("hook_wall_s"), 2, false),
            cell(m("default_findings_per_kloc"), 3, false),
            g.judged_share()
                .map_or_else(|| "none judged".into(), |s| format!("{:.0} % of {}", s * 100.0, g.judged)),
        );
    }
    out.push_str(
        "\n## Projects\n\n| Project | Files | Lines | Cold wall / CPU (s) | Cold RSS (MB) | Warm wall (s) | \
         Hook (s) | Default findings | Per KLOC | Judged true | Failures |\n\
         |---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|\n",
    );
    for (project, r) in results {
        let failures = r.failures();
        let _ = writeln!(
            out,
            "| {} `{}` | {} | {} | {:.2} / {:.2} | {:.0} | {:.2} | {} | {} | {:.3} | {} | {} |",
            project.lang,
            project.repo,
            r.files,
            r.lines,
            r.cold.wall,
            r.cold.cpu,
            r.cold.rss_mb,
            r.warm.wall,
            r.hook.as_ref().map_or_else(String::new, |h| format!("{:.2}", h.wall)),
            r.findings,
            r.per_kloc(),
            if r.judged == 0 { String::new() } else { format!("{} of {}", r.judged_true, r.judged) },
            if failures.is_empty() { "0".into() } else { failures.join("; ").replace('|', "\\|") },
        );
    }
    out
}

/// Marks the validated projects in `manifest.tsv` with a ninth column, `validation`.
fn mark_manifest(corpus: &Corpus, projects: &[&Project]) -> std::result::Result<(), String> {
    let path = corpus.dir.join("manifest.tsv");
    let Ok(text) = fs::read_to_string(&path) else { return Ok(()) };
    let chosen: BTreeSet<(&str, &str)> =
        projects.iter().map(|p| (p.lang.as_str(), p.repo.as_str())).collect();
    let mut out = String::new();
    for line in text.lines() {
        let mut fields: Vec<&str> = line.split('\t').collect();
        fields.truncate(8);
        if line.starts_with('#') || (fields.len() >= 2 && chosen.contains(&(fields[0], fields[1]))) {
            fields.push("validation");
        }
        out.push_str(&fields.join("\t"));
        out.push('\n');
    }
    fs::write(&path, out).map_err(|e| format!("cannot write the manifest: {e}"))
}
