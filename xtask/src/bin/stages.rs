//! Speed of single stages of the analyzer on the sample files in the repository, for
//! `cargo xtask bench`, which builds this in release mode and checks the numbers against
//! budgets.
//!
//! Each measurement is one line, `<stage> <subject> <value> <unit>`. Times are the best of
//! several rounds, which is the least disturbed by other work on the machine; allocations
//! are counted exactly.

// Sizes and counts become floating point only for the rates that are printed.
#![allow(clippy::cast_precision_loss)]

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};
use std::{env, fs};

use tx0_config::{Catalog, Config, Tier, resolve};
use tx0_diagnostics::{Finding, Severity, Span, finding_ids, identity, json_lines, sort_findings};
use tx0_rule::{LanguagePack, analyze};
use tx0_sys::counting::Counting;

#[path = "../samples.rs"]
mod samples;
use samples::SAMPLES;

#[global_allocator]
static ALLOCATOR: Counting = Counting::new();

/// Each sample is processed as many times as it takes to make about this many bytes, so
/// that one round takes long enough to time.
const ROUND_SIZE: usize = 512 << 10;
const ROUNDS: usize = 7;

fn main() {
    let root = env::args().nth(1).expect("the repository root as the first argument");
    if env::args().nth(2).as_deref() == Some("corpus") {
        let dir = env::args().nth(3).expect("a directory of Go files after `corpus`");
        let limit = env::args().nth(4).and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
        corpus(&dir, limit, env::args().nth(5).as_deref() == Some("rules"));
        return;
    }
    let mut packs =
        vec![tx0_go_rules::pack(), tx0_python_rules::pack(), tx0_java_rules::pack(), tx0_c_rules::pack()];
    packs.extend(tx0_ts_rules::packs());
    let mut catalog = Catalog::new();
    for pack in &packs {
        for rule in &pack.rules {
            catalog.add_rule(rule.info().clone());
        }
    }
    let config = Config { tier: Tier::All, ..Config::default() };
    for (label, path) in SAMPLES {
        let sample = fs::read_to_string(Path::new(&root).join(path)).expect("read a sample");
        let pack = packs.iter().find(|p| p.handles(path)).expect("a pack for every sample");
        assert!(
            (pack.parse)(sample.as_bytes()).errors().is_empty(),
            "the sample of {label} has syntax errors"
        );
        stage_parse(label, pack, &sample);
        if *label == "go" {
            stage_lower(&sample);
        }
        stage_analyze(label, pack, &catalog, &config, path, &sample);
        for tier in [Tier::Default, Tier::Recommended, Tier::Strict] {
            stage_analyze_tier(label, pack, &catalog, tier, path, &sample);
        }
    }
    stage_findings(&packs[0], &root);
}

fn stage_parse(label: &str, pack: &LanguagePack, text: &str) {
    let times = ROUND_SIZE.div_ceil(text.len());
    let time = best(|| {
        for _ in 0..times {
            drop((pack.parse)(text.as_bytes()));
        }
    });
    report("parse", label, megabytes(text) * times as f64 / time.as_secs_f64(), "MB/s");
    let counts = counted(|| drop((pack.parse)(text.as_bytes())));
    report("parse-allocations", label, per_kib(counts.allocations, text), "per-KiB");
}

/// Lowering every function of a Go file to the IR, after parsing and name resolution.
fn stage_lower(text: &str) {
    let tree = tx0_go_rules::pack().parse;
    let tree = tree(text.as_bytes());
    let scopes = tx0_go_rules::scope::Scopes::new(&tree);
    let times = ROUND_SIZE.div_ceil(text.len());
    let time = best(|| {
        for _ in 0..times {
            drop(tx0_go_rules::lower::Lowered::with_scopes(&tree, &scopes));
        }
    });
    report("lower", "go", megabytes(text) * times as f64 / time.as_secs_f64(), "MB/s");
    let counts = counted(|| drop(tx0_go_rules::lower::Lowered::with_scopes(&tree, &scopes)));
    report("lower-allocations", "go", per_kib(counts.allocations, text), "per-KiB");
}

/// The Go files of a directory that are not generated, up to `limit` bytes in path order,
/// with their paths.
fn go_files(dir: &str, limit: usize) -> Vec<(String, String)> {
    let mut paths = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(dir)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(t) if t.is_file() && path.extension().is_some_and(|e| e == "go") => paths.push(path),
                _ => {}
            }
        }
    }
    paths.sort();
    let pack = tx0_go_rules::pack();
    let mut files = Vec::new();
    let mut total = 0;
    for path in paths {
        let Ok(text) = fs::read_to_string(&path) else { continue };
        if (pack.generated)(&text) || total + text.len() > limit {
            continue;
        }
        total += text.len();
        files.push((path.to_string_lossy().into_owned(), text));
    }
    files
}

/// The rules of the Go pack that lower functions to the IR.
const LOWERING_RULES: [&str; 2] = ["tx0/go:nil-dereference", "tx0/go:unread-error"];

/// Which rules of a pack a pass runs.
#[derive(Clone, Copy)]
enum Which {
    All,
    One(usize),
    WithoutLowering,
}

/// The rules of a pack that are on for a path at tier `all`, of those in `which`.
fn rules_for<'p>(
    pack: &'p LanguagePack,
    effective: &'p [tx0_config::Effective],
    which: Which,
) -> Vec<(&'p dyn tx0_rule::Rule, &'p tx0_config::Effective)> {
    pack.rules
        .iter()
        .enumerate()
        .filter(|(i, r)| match which {
            Which::All => true,
            Which::One(only) => only == *i,
            Which::WithoutLowering => !LOWERING_RULES.contains(&&*r.info().id),
        })
        .filter_map(|(_, r)| effective.iter().find(|e| e.rule == r.info().id).map(|e| (r.as_ref(), e)))
        .collect()
}

/// The stages on the Go files of a directory, up to `limit` bytes in path order: parsing,
/// name resolution, lowering and the analysis at tier `all`, each as the processor time of
/// a whole pass, so that a busy machine distorts it little. Lowering is the difference of
/// the passes with and without it, and what the rules that lower add to the analysis is
/// the difference of the analysis with and without them. With `per_rule`, the processor
/// time of each rule instead, as the difference to parsing alone.
fn corpus(dir: &str, limit: usize, per_rule: bool) {
    let files = go_files(dir, limit);
    let total: usize = files.iter().map(|(_, text)| text.len()).sum();
    let pack = tx0_go_rules::pack();
    let mut catalog = Catalog::new();
    for rule in &pack.rules {
        catalog.add_rule(rule.info().clone());
    }
    let config = Config { tier: Tier::All, ..Config::default() };
    let analyze_all = |which: Which| {
        for (path, text) in &files {
            let effective = resolve(&catalog, &config, path);
            drop(analyze(&pack, &rules_for(&pack, &effective, which), path, text));
        }
    };
    if per_rule {
        let time = |only: usize| {
            let cpu = cpu_ms();
            analyze_all(Which::One(only));
            cpu_ms() - cpu
        };
        let base = time(usize::MAX);
        let mut costs: Vec<(u64, &str)> = (0..pack.rules.len())
            .map(|i| (time(i).saturating_sub(base), &*pack.rules[i].info().id))
            .collect();
        costs.sort_unstable_by(|a, b| b.cmp(a));
        println!("base {base} ms");
        for (ms, id) in costs.iter().take(25) {
            println!("{ms:>8} ms {id}");
        }
        return;
    }
    let pass = |phase: u8| {
        let (cpu, before) = (cpu_ms(), ALLOCATOR.counts());
        if phase == 3 {
            analyze_all(Which::All);
        } else if phase == 4 {
            analyze_all(Which::WithoutLowering);
        }
        for (_, text) in files.iter().filter(|_| phase < 3) {
            let tree = (pack.parse)(text.as_bytes());
            if phase >= 1 {
                let scopes = tx0_go_rules::scope::Scopes::new(&tree);
                if phase == 2 {
                    drop(tx0_go_rules::lower::Lowered::with_scopes(&tree, &scopes));
                }
            }
        }
        (cpu_ms() - cpu, ALLOCATOR.counts().allocations - before.allocations)
    };
    let (parse, parse_allocs) = pass(0);
    let (scopes, scopes_allocs) = pass(1);
    let (lower, lower_allocs) = pass(2);
    let (analysis, analysis_allocs) = pass(3);
    let (without, _) = pass(4);
    let mb = total as f64 / 1e6;
    let rate = |ms: u64| mb / (ms.max(1) as f64 / 1e3);
    let n = files.len().max(1) as f64;
    println!("files {} bytes {total}", files.len());
    println!("parse {:.1} MB/s {:.0} allocations-per-file", rate(parse), parse_allocs as f64 / n);
    println!(
        "scopes {:.1} MB/s {:.0} allocations-per-file",
        rate(scopes.saturating_sub(parse)),
        scopes_allocs.saturating_sub(parse_allocs) as f64 / n
    );
    println!(
        "lower {:.1} MB/s {:.0} allocations-per-file",
        rate(lower.saturating_sub(scopes)),
        lower_allocs.saturating_sub(scopes_allocs) as f64 / n
    );
    println!("analyze {:.1} MB/s {:.0} allocations-per-file", rate(analysis), analysis_allocs as f64 / n);
    println!(
        "lowering-rules {:.1} MB/s, {:.2} of parsing",
        rate(analysis.saturating_sub(without)),
        analysis.saturating_sub(without) as f64 / parse.max(1) as f64
    );
}

/// The processor time of this process in milliseconds, on Linux.
fn cpu_ms() -> u64 {
    let Ok(stat) = fs::read_to_string("/proc/self/stat") else { return 0 };
    let fields = stat.rfind(')').map_or("", |i| &stat[i + 2..]);
    let mut fields = fields.split(' ').skip(11);
    let user: u64 = fields.next().and_then(|f| f.parse().ok()).unwrap_or(0);
    let system: u64 = fields.next().and_then(|f| f.parse().ok()).unwrap_or(0);
    (user + system) * 10
}

/// Parsing and every rule of the pack at tier `all`, as a check of a file does.
fn stage_analyze(
    label: &str,
    pack: &LanguagePack,
    catalog: &Catalog,
    config: &Config,
    path: &str,
    text: &str,
) {
    let effective = resolve(catalog, config, path);
    let rules: Vec<_> = pack
        .rules
        .iter()
        .filter_map(|r| effective.iter().find(|e| e.rule == r.info().id).map(|e| (r.as_ref(), e)))
        .collect();
    let times = ROUND_SIZE.div_ceil(text.len());
    let time = best(|| {
        for _ in 0..times {
            drop(analyze(pack, &rules, path, text));
        }
    });
    report("analyze", label, megabytes(text) * times as f64 / time.as_secs_f64(), "MB/s");
    let counts = counted(|| drop(analyze(pack, &rules, path, text)));
    report("analyze-allocations", label, per_kib(counts.allocations, text), "per-KiB");
}

/// Parsing and the rules of the pack up to `tier`: the whole pack has a budget per tier,
/// so that a tier does not get slower by rules that are added to it one at a time.
fn stage_analyze_tier(
    label: &str,
    pack: &LanguagePack,
    catalog: &Catalog,
    tier: Tier,
    path: &str,
    text: &str,
) {
    let config = Config { tier, ..Config::default() };
    let effective = resolve(catalog, &config, path);
    let rules: Vec<_> = pack
        .rules
        .iter()
        .filter_map(|r| effective.iter().find(|e| e.rule == r.info().id).map(|e| (r.as_ref(), e)))
        .collect();
    let times = ROUND_SIZE.div_ceil(text.len());
    let time = best(|| {
        for _ in 0..times {
            drop(analyze(pack, &rules, path, text));
        }
    });
    let stage = format!("analyze-{}", tier.as_str());
    report(&stage, label, megabytes(text) * times as f64 / time.as_secs_f64(), "MB/s");
}

/// What every finding costs after the analysis: sorting, ids and the JSON output.
fn stage_findings(pack: &LanguagePack, root: &str) {
    const FILES: usize = 200;
    const PER_FILE: usize = 100;
    let sample = fs::read_to_string(Path::new(root).join(SAMPLES[0].1)).expect("read a sample");
    let text = sample.repeat(8);
    let paths: Vec<String> = (0..FILES).map(|i| format!("dir{}/file{i}.go", i % 17)).collect();
    let len = u32::try_from(text.len()).expect("a short sample");
    let mut findings = Vec::new();
    for path in &paths {
        for k in 0..PER_FILE {
            let start = u32::try_from(k * 7919).unwrap_or(0) % (len - 40);
            let rule = format!("tx0/go:rule-{}", k % 23);
            findings.push(Finding {
                identity: identity(&rule, "pkg.Function", &text[start as usize..start as usize + 20], 0),
                rule,
                severity: [Severity::Warning, Severity::Note, Severity::Error][k % 3],
                path: path.clone(),
                span: Span::new(start, start + 17),
                message: format!("`thing{k}` is \"quoted\" and longer than it needs to be"),
                labels: Vec::new(),
                notes: vec!["a note that explains why".to_owned()],
                fix: None,
            });
        }
    }
    findings.reverse();
    let sources: BTreeMap<&str, &str> = paths.iter().map(|p| (p.as_str(), text.as_str())).collect();
    let count = findings.len();
    let time = best(|| {
        let mut all = findings.clone();
        sort_findings(&mut all);
        let ids = finding_ids(&all);
        let out = json_lines(&all, &ids, None, &sources);
        assert!(out.len() > count);
    });
    let nanos = time.as_secs_f64() * 1e9 / count as f64;
    report("findings", "json", nanos, "ns-per-finding");
    let _ = pack;
}

fn best(mut f: impl FnMut()) -> Duration {
    f();
    (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            f();
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn counted(f: impl FnOnce()) -> tx0_sys::counting::Counts {
    let before = ALLOCATOR.counts();
    f();
    let after = ALLOCATOR.counts();
    tx0_sys::counting::Counts {
        allocations: after.allocations - before.allocations,
        bytes: after.bytes - before.bytes,
    }
}

fn megabytes(text: &str) -> f64 {
    text.len() as f64 / 1e6
}

fn per_kib(n: u64, text: &str) -> f64 {
    n as f64 * 1024.0 / text.len() as f64
}

fn report(stage: &str, subject: &str, value: f64, unit: &str) {
    println!("{stage} {subject} {value:.1} {unit}");
}
