#![allow(clippy::cast_possible_truncation)]

use std::fs;
use std::path::Path;

use tx0_check::{Checker, Report, Request};
use tx0_config::Config;
use tx0_diagnostics::suppress::Date;
use tx0_index::{Index, Options};
use tx0_store::{Config as StoreConfig, SegmentStore};
use tx0_testkit::{Rng, TempDir, for_each_seed};

const TODAY: Date = Date { year: 2026, month: 6, day: 1 };

fn checker() -> Checker {
    Checker::new(vec![tx0_go_rules::pack()])
}

fn run(root: &Path, config: &Config, cache: Option<&SegmentStore>, today: Date) -> Report {
    let mut index = Index::default();
    index.refresh_with(root, &root.join(".git-probe"), Options { ignore_files: true, threads: 2 }).unwrap();
    let request =
        Request { root, files: index.entries(), config, cache, today, threads: 3, tool_version: "test" };
    checker().check(&request).unwrap()
}

fn write(root: &Path, path: &str, text: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

const MAIN: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\treturn\n\tprintln(x)\n}\n";

#[test]
fn finds_suppresses_and_caches() {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    write(&root, "main.go", MAIN);
    write(
        &root,
        "lib/lib.go",
        "package lib\n\nfunc F(a bool) bool {\n\t// tx0: ignore[tx0/go:identical-operands] reason=\"kept for the demo\" until=2026-12-31\n\treturn a && a\n}\n",
    );
    write(&root, "README.md", "x = x");
    let store = SegmentStore::open(&dir.path().join("cache"), StoreConfig::default()).unwrap();
    let config = Config::default();

    let first = run(&root, &config, Some(&store), TODAY);
    let rules: Vec<(&str, &str)> =
        first.findings.iter().map(|f| (f.path.as_str(), f.rule.as_str())).collect();
    assert_eq!(rules, [("main.go", "tx0/go:self-assignment"), ("main.go", "tx0/go:unreachable-code")]);
    assert_eq!((first.checked, first.cached, first.suppressed), (2, 0, 1));

    let second = run(&root, &config, Some(&store), TODAY);
    assert_eq!(second.findings, first.findings);
    assert_eq!((second.checked, second.cached), (2, 2));

    // After the suppression expires, the cached analysis gives the finding back.
    let later = run(&root, &config, Some(&store), Date { year: 2027, month: 1, day: 1 });
    assert_eq!(later.cached, 2);
    assert_eq!(later.findings.len(), 3);
    assert_eq!(later.problems.len(), 1, "the expired suppression is reported");
}

#[test]
fn configuration_and_content_changes_are_never_served_from_the_cache() {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    write(&root, "main.go", MAIN);
    let store = SegmentStore::open(&dir.path().join("cache"), StoreConfig::default()).unwrap();
    let _ = run(&root, &Config::default(), Some(&store), TODAY);

    let quiet = Config::parse("[rules]\n\"tx0/go:self-assignment\" = \"off\"\n").unwrap();
    let report = run(&root, &quiet, Some(&store), TODAY);
    assert_eq!(report.cached, 0);
    assert_eq!(report.findings.len(), 1);

    write(&root, "main.go", &MAIN.replace("x = x", "x = 2"));
    let report = run(&root, &Config::default(), Some(&store), TODAY);
    assert_eq!(report.cached, 0);
    assert_eq!(report.findings.len(), 1);
}

/// On random trees and edits, a check served from the cache equals a check without one.
#[test]
fn cached_and_uncached_checks_agree() {
    const SNIPPETS: [&str; 5] = ["x = x", "y = x - x", "return", "x++", "if x > 0 && x > 0 { return }"];
    for_each_seed(40, |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let root = dir.path().join("repo");
        let store = SegmentStore::open(&dir.path().join("cache"), StoreConfig::default()).unwrap();
        for _ in 0..6 {
            for _ in 0..=rng.below(3) {
                let body: Vec<&str> = (0..rng.below(5)).map(|_| *rng.pick(&SNIPPETS)).collect();
                let text = format!("package p\n\nfunc f(x, y int) {{\n\t{}\n}}\n", body.join("\n\t"));
                write(&root, &format!("f{}.go", rng.below(4)), &text);
            }
            let config =
                if rng.chance(1, 3) { Config::parse("tier = \"all\"").unwrap() } else { Config::default() };
            let cached = run(&root, &config, Some(&store), TODAY);
            let fresh = run(&root, &config, None, TODAY);
            assert_eq!(cached.findings, fresh.findings);
            assert_eq!(cached.problems, fresh.problems);
            assert_eq!(cached.checked, fresh.checked);
        }
    });
}
