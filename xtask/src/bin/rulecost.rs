//! What each rule costs, measured inside one process while all rules of a pack run together
//! at tier `all`, as a check does.
//!
//! Every rule is wrapped in a rule that reads the processor time and the allocation count of
//! its thread before and after the real rule runs. Each file is analysed with the list of
//! rules twice in a row: in the first pass a rule also pays for the shared facts it is the
//! first to ask for (scopes, lowering, the kind index), in the second pass every fact is
//! already there and a rule pays only for its own work. The difference shows which rules
//! carry a fact. Everything that is neither pass is parsing, comments and the framework.
//!
//! The rules of the secrets overlay run on every file it handles after the rules of the
//! file's own pack, as in a check, and are reported together as `secrets`; files only the
//! overlay handles are read as plain text for it.
//!
//! `rulecost [--jobs N] [--top N] [--out FILE] [--budget PERCENT] [--tier T] DIR...`
//! measures the files of real trees (at tier `all` unless another is given); `rulecost --samples ROOT [--budget PERCENT]` measures the sample
//! files of the repository many times over, for `cargo xtask bench`. With `--budget`, a rule
//! whose own cost (second pass) is above that share of its language's analysis time fails
//! the run.

// Times and counts become floating point only for the shares that are printed.
#![allow(clippy::cast_precision_loss)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;
use std::{env, fs, thread};

use tx0_config::{Catalog, Config, Effective, RuleInfo, Tier, resolve};
use tx0_rule::{Context, LanguagePack, Overlay, Rule, Triggers, analyze};
use tx0_sys::counting::{Counting, thread_allocations};

#[path = "../samples.rs"]
mod samples;

#[global_allocator]
static ALLOCATOR: Counting = Counting::new();

/// The stack of each worker thread.
const STACK: usize = 256 << 20;

/// Each sample is analysed as many times as it takes to make about this many bytes.
const SAMPLE_BYTES: usize = 4 << 20;

fn main() -> ExitCode {
    let Some(options) = Options::parse(env::args().skip(1)) else {
        eprintln!(
            "usage: rulecost [--jobs N] [--top N] [--out FILE] [--budget PERCENT] [--tier T] DIR... | \
             rulecost --samples ROOT [--budget PERCENT]"
        );
        return ExitCode::FAILURE;
    };
    let Overlay { handles, plain, rules: overlay, .. } = tx0_secrets_rules::overlay();
    let mut packs = packs();
    let groups = groups(&packs);
    let files = match &options.samples {
        Some(root) => sample_files(root, &packs),
        None => tree_files(&options.dirs, &packs, handles),
    };
    packs.push(plain);
    let plans = plans(&packs, &overlay, options.tier);
    let totals = measure(&packs, &plans, &files, options.jobs);
    let mut failed = false;
    let mut out = String::new();
    for (group, members) in &groups {
        let Some(cost) = merge(&plans, &totals, members, *group == SECRETS) else { continue };
        print_group(group, &cost, options.top);
        for rule in &cost.rules {
            let _ = writeln!(
                out,
                "{group}\t{}\t{}\t{}\t{}\t{}",
                rule.id, rule.first.nanos, rule.warm.nanos, rule.first.allocations, rule.warm.allocations
            );
        }
        let _ = writeln!(out, "{group}\t#analysis\t{}\t0\t{}\t0", cost.analysis, cost.analysis_allocations);
        let _ = writeln!(out, "{group}\t#files\t{}\t0\t{}\t0", cost.files, cost.bytes);
        if let Some(budget) = options.budget {
            for rule in &cost.rules {
                let share = percent(rule.warm.nanos, cost.analysis);
                if share > budget {
                    println!(
                        "budget: {} costs {share:.1} % of the {group} analysis, above {budget:.1} %",
                        rule.id
                    );
                    failed = true;
                }
            }
        }
    }
    if let Some(path) = &options.out
        && let Err(error) = fs::write(path, out)
    {
        eprintln!("rulecost: cannot write {}: {error}", path.display());
        return ExitCode::FAILURE;
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

struct Options {
    dirs: Vec<PathBuf>,
    samples: Option<PathBuf>,
    jobs: usize,
    top: usize,
    out: Option<PathBuf>,
    budget: Option<f64>,
    tier: Tier,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Option<Self> {
        let mut options = Self {
            dirs: Vec::new(),
            samples: None,
            jobs: tx0_parallel::threads(),
            top: 40,
            out: None,
            budget: None,
            tier: Tier::All,
        };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--jobs" => options.jobs = args.next()?.parse().ok().filter(|&n| n > 0)?,
                "--top" => options.top = args.next()?.parse().ok()?,
                "--out" => options.out = Some(args.next()?.into()),
                "--budget" => options.budget = Some(args.next()?.parse().ok()?),
                "--samples" => options.samples = Some(args.next()?.into()),
                "--tier" => options.tier = Tier::parse(&args.next()?)?,
                flag if flag.starts_with("--") => return None,
                dir => options.dirs.push(dir.into()),
            }
        }
        (options.samples.is_some() == options.dirs.is_empty()).then_some(options)
    }
}

fn packs() -> Vec<LanguagePack> {
    let mut packs = vec![
        tx0_go_rules::pack(),
        tx0_python_rules::pack(),
        tx0_java_rules::pack(),
        tx0_c_rules::pack(),
        tx0_cpp_rules::pack(),
        tx0_php_rules::pack(),
        tx0_rust_rules::pack(),
        tx0_csharp_rules::pack(),
        tx0_kotlin_rules::pack(),
        tx0_html_rules::pack(),
        tx0_xml_rules::pack(),
    ];
    packs.extend(tx0_ts_rules::packs());
    packs.extend(tx0_sql_rules::packs());
    packs.extend(tx0_css_rules::packs());
    packs
}

/// Packs that share their rules are reported together: JavaScript, TypeScript and TSX as
/// `ts`, the dialects of SQL as `sql`, CSS and its preprocessors as `css`. The rules of the
/// overlay are reported as `secrets`, over the files of all packs and the plain ones (the
/// slot after the last pack).
fn groups(packs: &[LanguagePack]) -> BTreeMap<&'static str, Vec<usize>> {
    let mut groups: BTreeMap<&'static str, Vec<usize>> = BTreeMap::new();
    for (i, pack) in packs.iter().enumerate() {
        groups.entry(group_of(pack)).or_default().push(i);
    }
    groups.insert(SECRETS, (0..=packs.len()).collect());
    groups
}

const SECRETS: &str = "secrets";

fn group_of(pack: &LanguagePack) -> &'static str {
    match pack.language.name {
        "javascript" | "typescript" | "tsx" => "ts",
        "css" | "scss" | "less" => "css",
        name if name.starts_with("sql") => "sql",
        name => name,
    }
}

/// A file to analyse: the pack (or the plain slot after the last pack), the path relative to
/// its tree, its text, how often, and whether the overlay checks it.
struct File {
    pack: usize,
    path: String,
    text: String,
    repeat: usize,
    overlay: bool,
}

fn tree_files(dirs: &[PathBuf], packs: &[LanguagePack], overlay: fn(&str) -> bool) -> Vec<File> {
    let mut files = Vec::new();
    for dir in dirs {
        let mut stack = vec![dir.clone()];
        while let Some(current) = stack.pop() {
            let Ok(entries) = fs::read_dir(&current) else { continue };
            for entry in entries.flatten() {
                let Ok(kind) = entry.file_type() else { continue };
                let path = entry.path();
                if kind.is_dir() {
                    if entry.file_name() != ".git" {
                        stack.push(path);
                    }
                    continue;
                }
                if !kind.is_file() {
                    continue;
                }
                let Some(relative) = path.strip_prefix(dir).ok().and_then(Path::to_str) else { continue };
                let covered = overlay(relative);
                let Some(pack) =
                    packs.iter().position(|p| p.handles(relative)).or(covered.then_some(packs.len()))
                else {
                    continue;
                };
                let Ok(text) = fs::read_to_string(&path) else { continue };
                files.push(File { pack, path: relative.to_owned(), text, repeat: 1, overlay: covered });
            }
        }
    }
    // Largest first, so that the last file to finish is a small one.
    files.sort_by_key(|f| std::cmp::Reverse(f.text.len()));
    files
}

fn sample_files(root: &Path, packs: &[LanguagePack]) -> Vec<File> {
    samples::SAMPLES
        .iter()
        .map(|(_, path)| {
            let text = fs::read_to_string(root.join(path)).expect("read a sample");
            let pack = packs.iter().position(|p| p.handles(path)).expect("a pack for every sample");
            let repeat = SAMPLE_BYTES.div_ceil(text.len().max(1));
            File { pack, path: (*path).to_owned(), text, repeat, overlay: false }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default)]
struct Cost {
    nanos: u64,
    allocations: u64,
}

impl Cost {
    fn add(&mut self, other: Self) {
        self.nanos += other.nanos;
        self.allocations += other.allocations;
    }
}

/// Where a wrapped rule adds up what it cost. Each thread has its own, so they are never
/// shared and the atomics are only there because rules must be `Sync`.
#[derive(Default)]
struct Slot {
    nanos: AtomicU64,
    allocations: AtomicU64,
}

impl Slot {
    fn take(&self) -> Cost {
        Cost {
            nanos: self.nanos.load(Ordering::Relaxed),
            allocations: self.allocations.load(Ordering::Relaxed),
        }
    }
}

struct Timed<'r> {
    rule: &'r dyn Rule,
    slot: &'r Slot,
}

impl Rule for Timed<'_> {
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
        let (time, allocations) = (now(), thread_allocations());
        self.rule.check(cx);
        let elapsed = now().saturating_sub(time);
        self.slot.nanos.fetch_add(nanos(elapsed), Ordering::Relaxed);
        self.slot.allocations.fetch_add(thread_allocations() - allocations, Ordering::Relaxed);
    }
}

fn now() -> Duration {
    tx0_sys::cpu::thread_time().unwrap_or_default()
}

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// What one pack cost over all files.
#[derive(Default)]
struct PackCost {
    files: u64,
    bytes: u64,
    /// The whole analysis of every file, both passes included.
    analyze: Cost,
    first: Vec<Cost>,
    warm: Vec<Cost>,
}

/// The rules of one analysis, with their configuration.
type RuleList<'r> = Vec<(&'r dyn Rule, &'r Effective)>;

/// A rule to run on the files of a slot, with its configuration, and whether it is a rule of
/// the overlay.
struct Planned<'r> {
    rule: &'r dyn Rule,
    effective: Effective,
    overlay: bool,
}

/// The rules of each slot (each pack, then the plain files) that run at `tier`, with their
/// configuration: the pack's own, then the overlay's.
fn plans<'r>(packs: &'r [LanguagePack], overlay: &'r [Box<dyn Rule>], tier: Tier) -> Vec<Vec<Planned<'r>>> {
    let mut catalog = Catalog::new();
    for rule in packs.iter().flat_map(|p| &p.rules).chain(overlay) {
        catalog.add_rule(rule.info().clone());
    }
    let config = Config { tier, ..Config::default() };
    packs
        .iter()
        .map(|pack| {
            let path = pack.extensions.first().map_or_else(|| "file.txt".to_owned(), |e| format!("file.{e}"));
            let resolved = resolve(&catalog, &config, &path);
            let mut effective: std::collections::HashMap<&str, &Effective> = std::collections::HashMap::new();
            for e in &resolved {
                effective.entry(e.rule.as_str()).or_insert(e);
            }
            let own = pack.rules.iter().map(|r| (r, false));
            own.chain(overlay.iter().map(|r| (r, true)))
                .filter_map(|(r, overlay)| {
                    let effective = (*effective.get(r.info().id.as_str())?).clone();
                    Some(Planned { rule: r.as_ref(), effective, overlay })
                })
                .collect()
        })
        .collect()
}

fn measure(packs: &[LanguagePack], plans: &[Vec<Planned<'_>>], files: &[File], jobs: usize) -> Vec<PackCost> {
    let next = AtomicUsize::new(0);
    let totals: Mutex<Vec<PackCost>> = Mutex::new(
        plans
            .iter()
            .map(|plan| PackCost {
                first: vec![Cost::default(); plan.len()],
                warm: vec![Cost::default(); plan.len()],
                ..PackCost::default()
            })
            .collect(),
    );
    thread::scope(|scope| {
        for _ in 0..jobs.min(files.len()).max(1) {
            // The real trees have files nested deeper than the parsers of a default stack
            // reach, and the measuring wrapper adds frames of its own.
            thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, || worker(packs, plans, files, &next, &totals))
                .expect("a worker thread starts");
        }
    });
    totals.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn worker(
    packs: &[LanguagePack],
    plans: &[Vec<Planned<'_>>],
    files: &[File],
    next: &AtomicUsize,
    totals: &Mutex<Vec<PackCost>>,
) {
    let slots: Vec<(Vec<Slot>, Vec<Slot>)> = plans
        .iter()
        .map(|plan| {
            (plan.iter().map(|_| Slot::default()).collect(), plan.iter().map(|_| Slot::default()).collect())
        })
        .collect();
    let timed: Vec<Vec<(Timed<'_>, &Planned<'_>)>> = plans
        .iter()
        .zip(&slots)
        .map(|(plan, (first, warm))| {
            plan.iter()
                .chain(plan)
                .zip(first.iter().chain(warm))
                .map(|(planned, slot)| (Timed { rule: planned.rule, slot }, planned))
                .collect::<Vec<_>>()
        })
        .collect();
    // For each slot, the rules for files the overlay leaves alone and for those it checks.
    let lists: Vec<[RuleList<'_>; 2]> = timed
        .iter()
        .map(|timed| {
            let list = |with_overlay: bool| {
                timed
                    .iter()
                    .filter(|(_, p)| with_overlay || !p.overlay)
                    .map(|(t, p)| (t as &dyn Rule, &p.effective))
                    .collect::<Vec<_>>()
            };
            [list(false), list(true)]
        })
        .collect();
    let mut mine: Vec<PackCost> = plans.iter().map(|_| PackCost::default()).collect();
    loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let Some(file) = files.get(i) else { break };
        let cost = &mut mine[file.pack];
        let list = &lists[file.pack][usize::from(file.overlay)];
        for _ in 0..file.repeat {
            let (time, allocations) = (now(), thread_allocations());
            drop(analyze(&packs[file.pack], list, &file.path, &file.text));
            cost.analyze.add(Cost {
                nanos: nanos(now().saturating_sub(time)),
                allocations: thread_allocations() - allocations,
            });
            cost.files += 1;
            cost.bytes += file.text.len() as u64;
        }
    }
    let mut totals = totals.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for ((total, own), (first, warm)) in totals.iter_mut().zip(mine).zip(&slots) {
        total.files += own.files;
        total.bytes += own.bytes;
        total.analyze.add(own.analyze);
        for (t, s) in total.first.iter_mut().zip(first) {
            t.add(s.take());
        }
        for (t, s) in total.warm.iter_mut().zip(warm) {
            t.add(s.take());
        }
    }
}

struct RuleCost {
    id: String,
    first: Cost,
    warm: Cost,
}

/// One language: its rules, and the analysis as a check does it (one pass of the rules).
struct GroupCost {
    files: u64,
    bytes: u64,
    analysis: u64,
    analysis_allocations: u64,
    rules: Vec<RuleCost>,
}

/// The cost of a group over its slots: of the overlay's rules for `secrets` (whose
/// analysis is then that of every file), of the packs' own rules for the others.
fn merge(
    plans: &[Vec<Planned<'_>>],
    totals: &[PackCost],
    members: &[usize],
    overlay: bool,
) -> Option<GroupCost> {
    let mut rules: BTreeMap<String, (Cost, Cost)> = BTreeMap::new();
    let mut group = GroupCost { files: 0, bytes: 0, analysis: 0, analysis_allocations: 0, rules: Vec::new() };
    for &m in members {
        let total = &totals[m];
        group.files += total.files;
        group.bytes += total.bytes;
        let warm: Cost = total.warm.iter().fold(Cost::default(), |mut a, c| {
            a.add(*c);
            a
        });
        // The second pass is not part of a real check.
        group.analysis += total.analyze.nanos.saturating_sub(warm.nanos);
        group.analysis_allocations += total.analyze.allocations.saturating_sub(warm.allocations);
        for (k, planned) in plans[m].iter().enumerate().filter(|(_, p)| p.overlay == overlay) {
            let entry = rules.entry(planned.rule.info().id.clone()).or_default();
            entry.0.add(total.first[k]);
            entry.1.add(total.warm[k]);
        }
    }
    if group.files == 0 {
        return None;
    }
    group.rules = rules.into_iter().map(|(id, (first, warm))| RuleCost { id, first, warm }).collect();
    group.rules.sort_by(|a, b| b.first.nanos.cmp(&a.first.nanos).then_with(|| a.id.cmp(&b.id)));
    Some(group)
}

fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 * 100.0 / whole as f64 }
}

fn print_group(group: &str, cost: &GroupCost, top: usize) {
    let rules: u64 = cost.rules.iter().map(|r| r.first.nanos).sum();
    println!(
        "\n{group}: {} files, {:.1} MB, analysis {:.2} s CPU ({:.1} % in {} rules, the rest is parsing, \
         comments and the framework), {} allocations",
        cost.files,
        cost.bytes as f64 / 1e6,
        cost.analysis as f64 / 1e9,
        percent(rules, cost.analysis),
        cost.rules.len(),
        cost.analysis_allocations,
    );
    println!(
        "{:>4} {:<48} {:>9} {:>7} {:>9} {:>7} {:>12} {:>12}",
        "#", "rule", "ms", "share", "own ms", "own %", "allocations", "own allocs"
    );
    for (rank, rule) in cost.rules.iter().take(top).enumerate() {
        println!(
            "{:>4} {:<48} {:>9.1} {:>6.2}% {:>9.1} {:>6.2}% {:>12} {:>12}",
            rank + 1,
            rule.id,
            rule.first.nanos as f64 / 1e6,
            percent(rule.first.nanos, cost.analysis),
            rule.warm.nanos as f64 / 1e6,
            percent(rule.warm.nanos, cost.analysis),
            rule.first.allocations,
            rule.warm.allocations,
        );
    }
}
