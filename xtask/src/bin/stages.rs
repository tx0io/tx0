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
        stage_analyze(label, pack, &catalog, &config, path, &sample);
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
