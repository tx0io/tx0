//! What a file costs as the number of installed rules grows, with rules that find nothing.
//!
//! For each pack, a few hundred files of the given trees are analysed with 0, 100, 500 and
//! 1000 synthetic rules added, in five shapes: rules whose `check` does nothing, the same
//! rules declaring as their trigger one node kind that occurs in the files, or one that
//! occurs in none, rules that walk the nodes of one kind as most rules begin, and those
//! rules declaring that kind as their trigger. The kinds are taken in turn from those that occur in the files, so some
//! are common and some rare. The table shows the processor time per file and, from the
//! difference to no rules, per rule and file.
//!
//! `rulecount [--files N] [--runs N] DIR...`

// Times become floating point only for the figures that are printed.
#![allow(clippy::cast_precision_loss)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use std::{env, fs};

use tx0_config::{Effective, Level, RuleInfo, Tier};
use tx0_rule::{Context, LanguagePack, Plan, Rule, Triggers, analyze_planned};
use tx0_syntax::SyntaxKind;

const COUNTS: [usize; 4] = [0, 100, 500, 1000];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Empty,
    EmptyTriggered,
    EmptyAbsent,
    Walk,
    WalkTriggered,
}

impl Shape {
    fn name(self) -> &'static str {
        match self {
            Self::Empty => "no-op",
            Self::EmptyTriggered => "no-op+trigger",
            Self::EmptyAbsent => "no-op+absent",
            Self::Walk => "walk",
            Self::WalkTriggered => "walk+trigger",
        }
    }
}

struct Synthetic {
    info: RuleInfo,
    kinds: &'static [SyntaxKind],
    shape: Shape,
}

impl Rule for Synthetic {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn triggers(&self) -> Triggers {
        match self.shape {
            Shape::EmptyTriggered | Shape::EmptyAbsent | Shape::WalkTriggered => Triggers::nodes(self.kinds),
            Shape::Empty | Shape::Walk => Triggers::ALWAYS,
        }
    }

    fn check(&self, cx: &mut Context<'_>) {
        if matches!(self.shape, Shape::Empty | Shape::EmptyTriggered | Shape::EmptyAbsent) {
            return;
        }
        for node in cx.nodes_of(self.kinds[0]) {
            std::hint::black_box(node);
        }
    }
}

fn main() -> ExitCode {
    let mut files_per_pack = 300;
    let mut runs = 3;
    let mut dirs = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--files" => files_per_pack = args.next().and_then(|n| n.parse().ok()).unwrap_or(files_per_pack),
            "--runs" => runs = args.next().and_then(|n| n.parse().ok()).unwrap_or(runs),
            dir => dirs.push(PathBuf::from(dir)),
        }
    }
    if dirs.is_empty() {
        eprintln!("usage: rulecount [--files N] [--runs N] DIR...");
        return ExitCode::FAILURE;
    }
    let mut packs =
        vec![tx0_go_rules::pack(), tx0_python_rules::pack(), tx0_java_rules::pack(), tx0_c_rules::pack()];
    packs.extend(tx0_ts_rules::packs().into_iter().filter(|p| p.language.name == "typescript"));
    println!(
        "{:<12} {:>6} {:<13} {:>7} {:>12} {:>14}",
        "language", "files", "shape", "rules", "µs/file", "ns/rule/file"
    );
    for pack in &mut packs {
        let files = files_of(&dirs, pack, files_per_pack);
        if files.is_empty() {
            continue;
        }
        let kinds = node_kinds(pack, &files);
        let base = cost(pack, &[], &files, runs);
        for shape in
            [Shape::Empty, Shape::EmptyTriggered, Shape::EmptyAbsent, Shape::Walk, Shape::WalkTriggered]
        {
            for &count in &COUNTS {
                let rules = synthetic(&kinds, shape, count);
                let elapsed = if count == 0 { base } else { cost(pack, &rules, &files, runs) };
                let per_file = elapsed.as_nanos() as f64 / files.len() as f64;
                let per_rule = if count == 0 {
                    String::from("-")
                } else {
                    format!("{:.1}", (per_file - base.as_nanos() as f64 / files.len() as f64) / count as f64)
                };
                println!(
                    "{:<12} {:>6} {:<13} {:>7} {:>12.1} {:>14}",
                    pack.language.name,
                    files.len(),
                    shape.name(),
                    count,
                    per_file / 1000.0,
                    per_rule
                );
            }
        }
    }
    println!();
    println!("{:<12} {:>6} {:>10} {:>10} {:>14}", "language", "files", "rules", "triggered", "run per file");
    for pack in &packs {
        let files = files_of(&dirs, pack, files_per_pack);
        if files.is_empty() {
            continue;
        }
        let (installed, triggered, per_file) = own_rules(pack, &files);
        println!(
            "{:<12} {:>6} {installed:>10} {triggered:>10} {per_file:>14.1}",
            pack.language.name,
            files.len()
        );
    }
    ExitCode::SUCCESS
}

/// A rule of a pack whose runs are counted.
struct Counted<'r> {
    rule: &'r dyn Rule,
    runs: &'r AtomicUsize,
}

impl Rule for Counted<'_> {
    fn info(&self) -> &RuleInfo {
        self.rule.info()
    }

    fn triggers(&self) -> Triggers {
        self.rule.triggers()
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        self.rule.as_any()
    }

    fn check(&self, cx: &mut Context<'_>) {
        self.runs.fetch_add(1, Ordering::Relaxed);
        self.rule.check(cx);
    }
}

/// The rules of the pack that check single files, how many of them state triggers, and how
/// many run on a file on average with all of them on. Before rules stated triggers, every
/// one of them ran on every file.
fn own_rules(pack: &LanguagePack, files: &[(String, String)]) -> (usize, usize, f64) {
    let runs = AtomicUsize::new(0);
    let own: Vec<&dyn Rule> =
        pack.rules.iter().map(AsRef::as_ref).filter(|r| r.project().is_none()).collect();
    let counted: Vec<Counted<'_>> = own.iter().map(|&rule| Counted { rule, runs: &runs }).collect();
    let effective: Vec<Effective> = own
        .iter()
        .map(|r| Effective {
            rule: r.info().id.clone(),
            level: Level::Warning,
            params: r.info().params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
            because: Vec::new(),
        })
        .collect();
    let list: Vec<(&dyn Rule, &Effective)> = counted.iter().map(|r| r as &dyn Rule).zip(&effective).collect();
    let plan = Plan::new(&list);
    let mut checked = 0usize;
    for (path, text) in files {
        if (pack.generated)(text) {
            continue;
        }
        checked += 1;
        std::hint::black_box(analyze_planned(pack, &list, &plan, path, text, &[], None));
    }
    let triggered = own.iter().filter(|r| r.triggers() != Triggers::ALWAYS).count();
    (own.len(), triggered, runs.load(Ordering::Relaxed) as f64 / checked.max(1) as f64)
}

/// The first files of the trees in path order that the pack handles.
fn files_of(dirs: &[PathBuf], pack: &LanguagePack, limit: usize) -> Vec<(String, String)> {
    let mut paths = Vec::new();
    for dir in dirs {
        collect(dir, dir, pack, &mut paths);
    }
    paths.sort();
    paths
        .into_iter()
        .filter_map(|(relative, path)| Some((relative, fs::read_to_string(path).ok()?)))
        .take(limit)
        .collect()
}

fn collect(root: &Path, dir: &Path, pack: &LanguagePack, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() && entry.file_name() != ".git" {
            collect(root, &path, pack, out);
        } else if kind.is_file()
            && let Some(relative) = path.strip_prefix(root).ok().and_then(Path::to_str)
            && pack.handles(relative)
        {
            out.push((relative.to_owned(), path.clone()));
        }
    }
}

/// The node kinds that occur in the files, in the order of their numbers.
fn node_kinds(pack: &LanguagePack, files: &[(String, String)]) -> Vec<SyntaxKind> {
    let mut kinds = BTreeSet::new();
    for (_, text) in files {
        for node in (pack.parse)(text.as_bytes()).nodes() {
            kinds.insert(node.kind.raw());
        }
    }
    kinds.into_iter().map(SyntaxKind::new).collect()
}

fn synthetic(kinds: &[SyntaxKind], shape: Shape, count: usize) -> Vec<Synthetic> {
    // A kind that no file holds, for rules whose trigger never fires.
    let absent = SyntaxKind::new(kinds.last().map_or(0, |k| k.raw() + 1));
    (0..count)
        .map(|i| Synthetic {
            info: RuleInfo {
                id: format!("bench/x:rule-{i}"),
                tier: Tier::Default,
                level: Level::Warning,
                tags: Vec::new(),
                params: Vec::new(),
                summary: String::new(),
                version: 1,
                depth: tx0_config::Depth::Fast,
            },
            kinds: Box::leak(
                vec![if shape == Shape::EmptyAbsent { absent } else { kinds[i % kinds.len()] }]
                    .into_boxed_slice(),
            ),
            shape,
        })
        .collect()
}

/// The least processor time of `runs` analyses of all files with the rules alone.
fn cost(pack: &LanguagePack, rules: &[Synthetic], files: &[(String, String)], runs: usize) -> Duration {
    let effective: Vec<Effective> = rules
        .iter()
        .map(|r| Effective {
            rule: r.info.id.clone(),
            level: Level::Warning,
            params: std::collections::BTreeMap::default(),
            because: Vec::new(),
        })
        .collect();
    let list: Vec<(&dyn Rule, &Effective)> = rules.iter().map(|r| r as &dyn Rule).zip(&effective).collect();
    let plan = Plan::new(&list);
    (0..runs.max(1))
        .map(|_| {
            let start = tx0_sys::cpu::thread_time().unwrap_or_default();
            for (path, text) in files {
                std::hint::black_box(analyze_planned(pack, &list, &plan, path, text, &[], None));
            }
            tx0_sys::cpu::thread_time().unwrap_or_default().saturating_sub(start)
        })
        .min()
        .unwrap_or_default()
}
