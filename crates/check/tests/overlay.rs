//! Overlays: rules that run on files whatever their language, besides the language packs.

#![allow(clippy::cast_possible_truncation, clippy::case_sensitive_file_extension_comparisons)]

use std::fs;
use std::path::Path;

use tx0_check::{Checker, Report, Request};
use tx0_config::{Config, Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_diagnostics::suppress::Date;
use tx0_index::{Index, Options};
use tx0_rule::{Context, Overlay, Rule};
use tx0_store::{Cache, Config as StoreConfig, SegmentStore};
use tx0_testkit::TempDir;

const TODAY: Date = Date { year: 2026, month: 6, day: 1 };

/// Reports every `MARKER` in a file.
struct Marker(RuleInfo);

impl Rule for Marker {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        for (at, _) in text.match_indices("MARKER") {
            let span = Span::new(at as u32, at as u32 + 6);
            cx.report_span(span, String::new(), "a marker").emit();
        }
    }
}

fn overlay() -> Overlay {
    let info = RuleInfo {
        id: "tx0/marker:marker".into(),
        tier: Tier::Default,
        level: Level::Warning,
        tags: Vec::new(),
        params: Vec::new(),
        summary: "A marker".into(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    };
    Overlay {
        name: "marker",
        version: 1,
        handles: |path| !path.ends_with(".png"),
        largest: 1 << 20,
        plain: tx0_secrets_rules::pack_with(Vec::new()),
        rules: vec![Box::new(Marker(info)) as Box<dyn Rule>].into(),
    }
}

fn plain() -> Checker {
    Checker::new(vec![tx0_go_rules::pack()])
}

fn with_overlay() -> Checker {
    plain().with_overlay(overlay())
}

fn run(checker: &Checker, root: &Path, config: &Config, cache: Option<&Cache>) -> Report {
    let mut index = Index::default();
    index
        .refresh_with(
            root,
            &root.parent().unwrap().join(".git-probe"),
            Options { threads: 2, ..Options::default() },
        )
        .unwrap();
    let request = Request {
        root,
        files: index.entries(),
        config,
        cache,
        today: TODAY,
        threads: 3,
        build: "test",
        measures: false,
        partial: false,
    };
    checker.check(&request).unwrap()
}

fn write(root: &Path, path: &str, text: &[u8]) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

const MAIN: &str = "package main\n\nfunc main() {\n\tx := 1 // MARKER\n\tx = x\n\tprintln(x)\n}\n";

fn tree(root: &Path) {
    write(root, "main.go", MAIN.as_bytes());
    write(
        root,
        "lib.go",
        b"package main\n\n// tx0: ignore[tx0/marker:marker] reason=\"an example\"\nconst m = \"MARKER\"\n",
    );
    write(root, ".env", b"# tx0: ignore[tx0/marker:marker] reason=\"an example\"\nA=MARKER\nB=MARKER\n");
    write(root, "logo.png", b"MARKER");
    write(root, "data.bin", &[0xff, 0xfe, b'M']);
}

#[test]
fn overlays_check_every_file_they_handle_and_leave_language_findings_alone() {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    tree(&root);
    let config = Config::default();
    let without = run(&plain(), &root, &config, None);
    let with = run(&with_overlay(), &root, &config, None);

    let found: Vec<(&str, &str)> = with.findings.iter().map(|f| (f.path.as_str(), f.rule.as_str())).collect();
    assert_eq!(
        found,
        [
            (".env", "tx0/marker:marker"),
            ("main.go", "tx0/marker:marker"),
            ("main.go", "tx0/go:self-assignment"),
        ]
    );
    // The suppressions in Go comments and in `#` lines of a file no pack reads.
    assert_eq!(with.suppressed, 2);
    let go: Vec<_> = with.findings.iter().filter(|f| f.rule.starts_with("tx0/go:")).collect();
    assert_eq!(go, without.findings.iter().collect::<Vec<_>>());
    // A file only an overlay reads and that is not text is skipped, not reported.
    assert!(with.unreadable.is_empty(), "{:?}", with.unreadable);
    assert_eq!(with.contents.keys().map(String::as_str).collect::<Vec<_>>(), [".env", "lib.go", "main.go"]);
    assert!(with.with_syntax_errors.is_empty());
}

#[test]
fn files_without_overlay_rules_keep_their_cache_keys() {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    tree(&root);
    let store = Cache::Write(SegmentStore::open(&dir.path().join("cache"), StoreConfig::default()).unwrap());
    let off = Config::parse("[rules]\n\"tx0/marker:marker\" = \"off\"\n").unwrap();

    let first = run(&with_overlay(), &root, &off, Some(&store));
    assert_eq!((first.checked, first.cached), (2, 0));
    // The analyses of the Go files are the ones a checker without overlays makes.
    let plain = run(&plain(), &root, &off, Some(&store));
    assert_eq!((plain.checked, plain.cached), (2, 2));
    assert_eq!(plain.findings, first.findings);

    // With the overlay on, its rules are part of the key; then everything is cached.
    let on = Config::default();
    let fresh = run(&with_overlay(), &root, &on, Some(&store));
    assert_eq!((fresh.checked, fresh.cached), (3, 0));
    let again = run(&with_overlay(), &root, &on, Some(&store));
    assert_eq!((again.checked, again.cached), (3, 3));
    assert_eq!(again.findings, fresh.findings);
}

#[test]
fn texts_are_checked_like_files() {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    tree(&root);
    let config = Config::default();
    let checker = with_overlay();
    let report = run(&checker, &root, &config, None);
    let request = Request {
        root: &root,
        files: &[],
        config: &config,
        cache: None,
        today: TODAY,
        threads: 1,
        build: "test",
        measures: false,
        partial: false,
    };
    for path in ["main.go", ".env", "lib.go"] {
        let text = fs::read_to_string(root.join(path)).unwrap();
        let file = checker.check_text(&request, path, &text).unwrap();
        let expected: Vec<_> = report.findings.iter().filter(|f| f.path == path).cloned().collect();
        assert_eq!(file.findings, expected, "{path}");
    }
    assert!(checker.check_text(&request, "logo.png", "MARKER").is_none());
    assert!(checker.handles(".env") && checker.handles("main.go") && !checker.handles("logo.png"));
    assert!(checker.may_run("tx0/marker:marker", "notes.txt"));
    assert!(!checker.may_run("tx0/go:self-assignment", "notes.txt"));
    assert_eq!(checker.reader("notes.txt").map(|p| p.language.name), Some("text"));
}
