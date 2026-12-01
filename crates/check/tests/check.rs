#![allow(clippy::cast_possible_truncation)]

use std::fs;
use std::path::Path;

use tx0_check::{Checker, Report, Request};
use tx0_config::Config;
use tx0_diagnostics::suppress::Date;
use tx0_index::{Index, Options};
use tx0_store::{Cache, Config as StoreConfig, SegmentStore};
use tx0_testkit::{Rng, TempDir, for_each_seed};

const TODAY: Date = Date { year: 2026, month: 6, day: 1 };

fn checker() -> Checker {
    Checker::new(vec![tx0_go_rules::pack()])
}

fn run(root: &Path, config: &Config, cache: Option<&Cache>, today: Date) -> Report {
    let mut index = Index::default();
    index
        .refresh_with(
            root,
            &root.join(".git-probe"),
            Options { ignore_files: true, threads: 2, relevant: None, hash_later: false },
        )
        .unwrap();
    let request = Request {
        root,
        files: index.entries(),
        config,
        cache,
        today,
        threads: 3,
        build: "test",
        measures: true,
        partial: false,
    };
    checker().check(&request).unwrap()
}

fn write(root: &Path, path: &str, text: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

const MAIN: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\tprintln(x > 0 && x > 0)\n}\n";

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
    let store = Cache::Write(SegmentStore::open(&dir.path().join("cache"), StoreConfig::default()).unwrap());
    let config = Config::default();

    let first = run(&root, &config, Some(&store), TODAY);
    let rules: Vec<(&str, &str)> =
        first.findings.iter().map(|f| (f.path.as_str(), f.rule.as_str())).collect();
    assert_eq!(rules, [("main.go", "tx0/go:self-assignment"), ("main.go", "tx0/go:identical-operands")]);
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
    let store = Cache::Write(SegmentStore::open(&dir.path().join("cache"), StoreConfig::default()).unwrap());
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
        let store =
            Cache::Write(SegmentStore::open(&dir.path().join("cache"), StoreConfig::default()).unwrap());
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

fn refreshed(root: &Path) -> Index {
    let mut index = Index::default();
    index
        .refresh_with(
            root,
            &root.join(".git-probe"),
            Options { ignore_files: true, threads: 1, relevant: None, hash_later: false },
        )
        .unwrap();
    index
}

fn request<'a>(root: &'a Path, index: &'a Index, config: &'a Config) -> Request<'a> {
    Request {
        root,
        files: index.entries(),
        config,
        cache: None,
        today: TODAY,
        threads: 2,
        build: "test",
        measures: true,
        partial: false,
    }
}

#[test]
fn a_checker_with_memory_remembers_its_analyses_without_a_cache() {
    let dir = TempDir::new();
    write(dir.path(), "main.go", MAIN);
    let index = refreshed(dir.path());
    let config = Config::default();
    let checker = Checker::with_memory(vec![tx0_go_rules::pack()], 1 << 20);
    assert_eq!(checker.packs().len(), 1);
    assert!(checker.catalog().rules().any(|r| r.id == "tx0/go:self-assignment"));
    let first = checker.check(&request(dir.path(), &index, &config)).unwrap();
    let second = checker.check(&request(dir.path(), &index, &config)).unwrap();
    assert_eq!((first.checked, first.cached), (1, 0));
    assert_eq!((second.checked, second.cached), (1, 1));
    assert_eq!(first.findings, second.findings);
    // A one-shot checker keeps nothing.
    let once = self::checker();
    once.check(&request(dir.path(), &index, &config)).unwrap();
    assert_eq!(once.check(&request(dir.path(), &index, &config)).unwrap().cached, 0);
}

#[test]
fn unreadable_broken_removed_and_unchecked_files_are_reported_apart() {
    let dir = TempDir::new();
    write(dir.path(), "main.go", MAIN);
    write(dir.path(), "broken.go", "package main\n\nfunc main( {\n");
    fs::write(dir.path().join("latin1.go"), b"package main // \xe9\n").unwrap();
    write(dir.path(), "gone.go", MAIN);
    let index = refreshed(dir.path());
    fs::remove_file(dir.path().join("gone.go")).unwrap();
    let config = Config::default();
    let report = checker().check(&request(dir.path(), &index, &config)).unwrap();
    assert_eq!(report.unreadable, ["latin1.go"]);
    assert_eq!(report.with_syntax_errors, ["broken.go"]);
    assert_eq!(report.checked, 2, "main.go and broken.go; gone.go was removed after the refresh");

    let off = Config::parse("[rules]\n\"tx0/go:*\" = \"off\"\n").unwrap();
    let report = checker().check(&request(dir.path(), &index, &off)).unwrap();
    assert_eq!(report, Report::default(), "no rule runs, so no file is read");
}

/// A file that cannot be read is reported with the reason and not checked; the check goes
/// on with the other files.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_reported_and_the_rest_checked() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new();
    write(dir.path(), "main.go", MAIN);
    write(dir.path(), "other.go", MAIN);
    let index = refreshed(dir.path());
    let path = dir.path().join("main.go");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&path).is_ok() {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        eprintln!("note: running with permission to read anything; skipping");
        return;
    }
    let config = Config::default();
    let report = checker().check(&request(dir.path(), &index, &config));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    let report = report.unwrap();
    assert_eq!(report.skipped.len(), 1, "{:?}", report.skipped);
    assert_eq!(report.skipped[0].path, "main.go");
    assert!(report.skipped[0].note().contains("denied"), "{}", report.skipped[0].note());
    assert_eq!(report.checked, 1, "other.go is checked");
    assert!(report.findings.iter().all(|f| f.path == "other.go"));
    assert!(report.unreadable.is_empty(), "not the list of files that are not UTF-8");
}

/// A file larger than the limit is skipped with a note before it is read, keeps no
/// findings, and the check goes on with the other files; once it is small again it is
/// checked.
#[test]
fn a_file_larger_than_the_limit_is_skipped_with_a_note() {
    let dir = TempDir::new();
    write(dir.path(), "other.go", MAIN);
    let mut large = String::from(MAIN);
    let size = usize::try_from(tx0_check::MAX_FILE_BYTES).unwrap() + 1;
    large.push_str(&"/".repeat(size - large.len()));
    write(dir.path(), "main.go", &large);
    let config = Config::default();
    let report = run(dir.path(), &config, None, TODAY);
    assert_eq!(report.skipped.len(), 1, "{:?}", report.skipped);
    assert_eq!(report.skipped[0].path, "main.go");
    assert_eq!(report.skipped[0].reason, tx0_check::Skip::TooLarge(size as u64));
    assert!(report.skipped[0].note().contains("is larger than 32 MiB"), "{}", report.skipped[0].note());
    assert_eq!(report.checked, 1, "other.go is checked");
    assert!(report.findings.iter().all(|f| f.path == "other.go"));
    write(dir.path(), "main.go", MAIN);
    let report = run(dir.path(), &config, None, TODAY);
    assert!(report.skipped.is_empty());
    assert_eq!(report.checked, 2);
}

#[test]
fn many_files_finish_alike_on_one_thread_and_on_many() {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    for i in 0..700 {
        let text = if i % 3 == 0 {
            "package lib\n\nfunc F(a bool) bool {\n\t// tx0: ignore[tx0/go:identical-operands] reason=\"demo\"\n\treturn a && a\n}\n"
        } else if i % 3 == 1 {
            MAIN
        } else {
            "package lib\n\n// tx0: ignore[tx0/go:self-assignment]\nfunc G() {}\n"
        };
        write(&root, &format!("d{}/f{i}.go", i % 7), text);
    }
    let mut index = Index::default();
    index
        .refresh_with(
            &root,
            &root.join(".git-probe"),
            Options { ignore_files: true, threads: 2, relevant: None, hash_later: false },
        )
        .unwrap();
    let config = Config::default();
    let report = |threads| {
        let request = Request {
            root: &root,
            files: index.entries(),
            config: &config,
            cache: None,
            today: TODAY,
            threads,
            build: "test",
            measures: false,
            partial: false,
        };
        checker().check(&request).unwrap()
    };
    let alone = report(1);
    assert_eq!(alone.checked, 700);
    assert!(alone.suppressed > 0 && !alone.problems.is_empty());
    assert_eq!(report(5), alone);
}
