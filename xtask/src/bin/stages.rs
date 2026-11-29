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
        let dir = env::args().nth(3).expect("a directory or file after `corpus`");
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

/// The files of a directory, or the one file named, that some pack handles and that are
/// not generated, up to `limit` bytes per pack. Files are taken in an order fixed by a hash
/// of their paths, so that a limit samples the whole tree rather than its first directory.
fn corpus_files(dir: &str, limit: usize, packs: &[LanguagePack]) -> Vec<(usize, String, String)> {
    let mut paths = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(dir)];
    while let Some(path) = stack.pop() {
        if path.is_file() {
            paths.push(path);
            continue;
        }
        let Ok(entries) = fs::read_dir(&path) else { continue };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(entry.path()),
                Ok(t) if t.is_file() => paths.push(entry.path()),
                _ => {}
            }
        }
    }
    let spread = |path: &std::path::Path| {
        // FNV-1a.
        path.as_os_str()
            .as_encoded_bytes()
            .iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    };
    paths.sort_by_key(|p| (spread(p), p.clone()));
    let mut totals = vec![0usize; packs.len()];
    let mut files = Vec::new();
    for path in paths {
        let name = path.to_string_lossy().into_owned();
        let Some(p) = packs.iter().position(|pack| pack.handles(&name)) else { continue };
        if totals[p] >= limit {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else { continue };
        if (packs[p].generated)(&text) || totals[p] + text.len() > limit {
            continue;
        }
        totals[p] += text.len();
        files.push((p, name, text));
    }
    files
}

/// Name resolution of a file with the scopes of its language, where it has one.
fn resolve_names(language: &str, tree: &tx0_syntax::SyntaxTree) {
    match language {
        "go" => drop(tx0_go_rules::scope::Scopes::new(tree)),
        "python" => drop(tx0_python_rules::scope::Scopes::new(tree)),
        "java" => drop(tx0_java_rules::scope::Scopes::new(tree)),
        "c" => drop(tx0_c_rules::scope::Scopes::new(tree)),
        "javascript" | "typescript" | "tsx" => drop(tx0_ts_rules::scope::Scopes::new(tree)),
        _ => {}
    }
}

/// The stages on the files of a directory, up to `limit` bytes per language: parsing, name
/// resolution and the analysis at tier `all`, each as the processor time of a whole pass, so
/// that a busy machine distorts it little; for Go also lowering to the IR. Name resolution
/// is the difference of the passes with and without it. With `per_rule`, the processor time
/// of each rule instead, as the difference to parsing alone, the costliest first.
// One function, so that the passes share the files and the resolved rules.
#[allow(clippy::too_many_lines)]
fn corpus(dir: &str, limit: usize, per_rule: bool) {
    let mut packs =
        vec![tx0_go_rules::pack(), tx0_python_rules::pack(), tx0_java_rules::pack(), tx0_c_rules::pack()];
    packs.extend(tx0_ts_rules::packs());
    let files = corpus_files(dir, limit, &packs);
    let mut catalog = Catalog::new();
    for pack in &packs {
        for rule in &pack.rules {
            catalog.add_rule(rule.info().clone());
        }
    }
    // `TX0_TIER=default` measures the rules of the default tier instead of all.
    let tier = if env::var("TX0_TIER").as_deref() == Ok("default") { Tier::Default } else { Tier::All };
    let config = Config { tier, ..Config::default() };
    // Without overrides every path of a pack resolves alike, as a check resolves once per
    // kind of path, so the rules are resolved once per pack.
    let effective: Vec<Vec<tx0_config::Effective>> = (0..packs.len())
        .map(|i| {
            let path = files.iter().find(|(p, _, _)| *p == i).map_or("", |(_, path, _)| path);
            resolve(&catalog, &config, path)
        })
        .collect();
    // For each pack, the position in its `effective` of each of its rules that is on.
    let on: Vec<Vec<Option<usize>>> = packs
        .iter()
        .zip(&effective)
        .map(|(pack, effective)| {
            let by_id: BTreeMap<&str, usize> =
                effective.iter().enumerate().map(|(i, e)| (e.rule.as_str(), i)).collect();
            pack.rules.iter().map(|r| by_id.get(r.info().id.as_str()).copied()).collect()
        })
        .collect();
    let mut languages: Vec<&str> = files.iter().map(|(p, _, _)| packs[*p].language.name).collect();
    languages.sort_unstable();
    languages.dedup();
    for language in languages {
        let mine: Vec<&(usize, String, String)> =
            files.iter().filter(|(p, _, _)| packs[*p].language.name == language).collect();
        let total: usize = mine.iter().map(|(_, _, text)| text.len()).sum();
        // Runs the rules of the pack for which `pick` holds on every file.
        let analyze_all = |pick: &dyn Fn(usize) -> bool| {
            for (p, path, text) in &mine {
                let pack = &packs[*p];
                let effective = &effective[*p];
                let rules: Vec<_> = pack
                    .rules
                    .iter()
                    .zip(&on[*p])
                    .enumerate()
                    .filter(|(i, _)| pick(*i))
                    .filter_map(|(_, (r, e))| Some((r.as_ref(), &effective[(*e)?])))
                    .collect();
                drop(analyze(pack, &rules, path, text));
            }
        };
        // `TX0_ROUNDS` passes of each stage, of which the fastest counts: on a busy machine
        // the least disturbed pass is the closest to the cost of the work.
        let rounds: usize = env::var("TX0_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(1).max(1);
        let timed = |f: &dyn Fn()| {
            (0..rounds)
                .map(|_| {
                    let (cpu, before) = (cpu_ms(), ALLOCATOR.counts());
                    f();
                    (cpu_ms() - cpu, ALLOCATOR.counts().allocations - before.allocations)
                })
                .min()
                .unwrap_or_default()
        };
        let mb = total as f64 / 1e6;
        let rate = |ms: u64| mb / (ms.max(1) as f64 / 1e3);
        let n = mine.len().max(1) as f64;
        println!("{language}: files {} bytes {total}", mine.len());
        if per_rule {
            // A rule named in `TX0_ANCHOR` runs in every pass, base included, so that what
            // rules share, such as name resolution, is not counted for each of them.
            let rules = &packs[mine[0].0].rules;
            let anchor =
                env::var("TX0_ANCHOR").ok().and_then(|id| rules.iter().position(|r| r.info().id == id));
            let (base, _) = timed(&|| analyze_all(&|i| Some(i) == anchor));
            let mut costs: Vec<(u64, &str)> = (0..rules.len())
                .map(|r| {
                    let (ms, _) = timed(&|| analyze_all(&|i| i == r || Some(i) == anchor));
                    (ms.saturating_sub(base), &*rules[r].info().id)
                })
                .collect();
            costs.sort_unstable_by(|a, b| b.cmp(a));
            println!("  base {base} ms");
            for (ms, id) in costs.iter().take(40) {
                println!("  {ms:>8} ms {id}");
            }
            continue;
        }
        let parse_pass = |names: bool, lower: bool| {
            for (p, _, text) in &mine {
                let tree = (packs[*p].parse)(text.as_bytes());
                if lower {
                    let scopes = tx0_go_rules::scope::Scopes::new(&tree);
                    drop(tx0_go_rules::lower::Lowered::with_scopes(&tree, &scopes));
                } else if names {
                    resolve_names(language, &tree);
                }
            }
        };
        // For sampling a profile of one stage: `TX0_ONLY=parse|scopes|analyze` runs only that
        // stage, `TX0_REPEAT` times.
        if env::var("TX0_ONLY").as_deref() == Ok("files") {
            // The files whose analysis takes longest.
            let mut slow: Vec<(Duration, usize, &str)> = mine
                .iter()
                .map(|(p, path, text)| {
                    let pack = &packs[*p];
                    let effective = &effective[*p];
                    let rules: Vec<_> = pack
                        .rules
                        .iter()
                        .zip(&on[*p])
                        .filter_map(|(r, e)| Some((r.as_ref(), &effective[(*e)?])))
                        .collect();
                    let start = Instant::now();
                    drop(analyze(pack, &rules, path, text));
                    (start.elapsed(), text.len(), path.as_str())
                })
                .collect();
            slow.sort_unstable_by(|a, b| b.cmp(a));
            for (time, len, path) in slow.iter().take(20) {
                println!("  {:>8.1} ms {len:>9} B {path}", time.as_secs_f64() * 1e3);
            }
            continue;
        }
        if let Ok(only) = env::var("TX0_ONLY") {
            let repeat: usize = env::var("TX0_REPEAT").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
            for _ in 0..repeat {
                match only.as_str() {
                    "parse" => parse_pass(false, false),
                    "scopes" => parse_pass(true, false),
                    _ => analyze_all(&|_| true),
                }
            }
            continue;
        }
        let (parse, parse_allocs) = timed(&|| parse_pass(false, false));
        // Name resolution alone, on trees parsed beforehand, so that the noise of parsing on a
        // busy machine does not end up in the difference. The Go lowering below is still the
        // difference to this pass with parsing.
        let trees: Vec<tx0_syntax::SyntaxTree> =
            mine.iter().map(|(p, _, text)| (packs[*p].parse)(text.as_bytes())).collect();
        let (resolution, resolution_allocs) = timed(&|| {
            for tree in &trees {
                resolve_names(language, tree);
            }
        });
        drop(trees);
        let (scopes, scopes_allocs) = (parse + resolution, parse_allocs + resolution_allocs);
        println!("  parse {:.1} MB/s {:.0} allocations-per-file", rate(parse), parse_allocs as f64 / n);
        println!(
            "  scopes {:.1} MB/s {} ms {:.0} allocations-per-file",
            rate(scopes.saturating_sub(parse)),
            scopes.saturating_sub(parse),
            scopes_allocs.saturating_sub(parse_allocs) as f64 / n
        );
        if language == "go" {
            let (lower, lower_allocs) = timed(&|| parse_pass(true, true));
            println!(
                "  lower {:.1} MB/s {:.0} allocations-per-file",
                rate(lower.saturating_sub(scopes)),
                lower_allocs.saturating_sub(scopes_allocs) as f64 / n
            );
        }
        // `TX0_FRONT` stops after parsing and name resolution.
        if env::var_os("TX0_FRONT").is_some() {
            continue;
        }
        let (analysis, analysis_allocs) = timed(&|| analyze_all(&|_| true));
        println!(
            "  analyze {:.1} MB/s {} ms {:.0} allocations-per-file",
            rate(analysis),
            analysis,
            analysis_allocs as f64 / n
        );
        // What a check adds to the analysis: the measures of each file and its summary.
        let (measure, _) = timed(&|| {
            for (p, _, text) in &mine {
                let tree = (packs[*p].parse)(text.as_bytes());
                drop(tx0_metrics::measure(&tree, &packs[*p].symbol));
            }
        });
        let (summary, _) = timed(&|| {
            for (p, path, text) in &mine {
                drop(tx0_rule::summarize(&packs[*p], path, text));
            }
        });
        println!(
            "  measures {} ms summaries {} ms (each beyond parsing)",
            measure.saturating_sub(parse),
            summary.saturating_sub(parse)
        );
    }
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
