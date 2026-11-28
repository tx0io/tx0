//! How long each rule of the pack takes on the C files of a tree, the least of several
//! runs, with the time for parsing and the shared facts taken off:
//!
//! ```text
//! cargo run --release -p tx0-c-rules --example rule_costs -- ROOT [MAX_FILES] [RUNS]
//! ```

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn sources(dir: &Path, out: &mut Vec<PathBuf>, max: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if out.len() >= max {
            return;
        }
        if path.is_dir() {
            sources(&path, out, max);
        } else if path.extension().is_some_and(|e| e == "c" || e == "h") {
            out.push(path);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(args.first().expect("a root"));
    let max: usize = args.get(1).and_then(|t| t.parse().ok()).unwrap_or(2000);
    let runs: usize = args.get(2).and_then(|t| t.parse().ok()).unwrap_or(3);
    let mut files = Vec::new();
    sources(&root, &mut files, max);
    let texts: Vec<(String, String)> = files
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok().map(|t| (p.to_string_lossy().into_owned(), t)))
        .collect();
    let today = tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 };
    let pack = tx0_c_rules::pack_with(Vec::new());
    let time = |rules: &[Box<dyn tx0_rule::Rule>]| -> Duration {
        let effective: Vec<tx0_config::Effective> = rules
            .iter()
            .map(|r| tx0_config::Effective {
                rule: r.info().id.clone(),
                level: tx0_config::Level::Warning,
                params: r.info().params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
                because: Vec::new(),
            })
            .collect();
        let pairs: Vec<(&dyn tx0_rule::Rule, &tx0_config::Effective)> =
            rules.iter().map(AsRef::as_ref).zip(effective.iter()).collect();
        (0..runs)
            .map(|_| {
                let start = Instant::now();
                for (path, text) in &texts {
                    let _ = tx0_rule::check_file(&pack, &pairs, path, text, today);
                }
                start.elapsed()
            })
            .min()
            .unwrap_or_default()
    };
    // Scopes and the kind index are shared facts: a cheap rule that asks for them pays for
    // them, so the baseline is a rule that asks for both.
    let baseline = time(&[]);
    println!("{} files, baseline {:?}", texts.len(), baseline);
    // With a file of rule ids, one per line: the time of all rules but those, and of all.
    if let Some(list) = args.get(3) {
        let named: Vec<String> = std::fs::read_to_string(list)
            .unwrap_or_default()
            .lines()
            .map(|l| format!("tx0/c:{}", l.trim()))
            .collect();
        let others: Vec<Box<dyn tx0_rule::Rule>> =
            tx0_c_rules::rules().into_iter().filter(|r| !named.contains(&r.info().id)).collect();
        let without = time(&others);
        let all = time(&tx0_c_rules::rules());
        println!("without the listed rules {without:?}, with all {all:?}");
        return;
    }
    let mut costs: Vec<(Duration, String)> = tx0_c_rules::rules()
        .into_iter()
        .map(|rule| {
            let id = rule.info().id.clone();
            (time(&[rule]).saturating_sub(baseline), id)
        })
        .collect();
    costs.sort();
    let total: Duration = costs.iter().map(|c| c.0).sum();
    for (cost, id) in &costs {
        println!("{:>10.1} ms  {id}", cost.as_secs_f64() * 1000.0);
    }
    println!("total {:.1} ms", total.as_secs_f64() * 1000.0);
}
