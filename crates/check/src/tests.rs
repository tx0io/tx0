//! The cache encoding and the cache key, which are private to this crate.

use std::collections::BTreeMap;
use std::path::Path;

use tx0_config::{Config, Effective, Level, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::suppress::{Date, Directive, Problem, Reach};
use tx0_diagnostics::{Applicability, Edit, Finding, Fix, Label, Severity, Span};
use tx0_fingerprint::Fingerprint;
use tx0_index::{Entry, Stat};
use tx0_rule::{Analysis, Context, LanguagePack, Rule};
use tx0_testkit::{Gen, check};

use super::{Request, RulesKey, cache_key, encode, rules_key};

fn span(g: &mut Gen) -> Span {
    let start = g.int::<u32>();
    let end = start.saturating_add(g.int_in(0..=u32::MAX));
    Span::new(start, end)
}

/// A day that exists: the cache only ever holds dates that `Date::parse` accepted.
fn date(g: &mut Gen) -> Date {
    let (year, month, day): (u16, u8, u8) = (g.int_in(0..=9999), g.int_in(1..=12), g.int_in(1..=31));
    Date::parse(&format!("{year:04}-{month:02}-{day:02}")).unwrap_or(Date { year, month, day: 28 })
}

fn finding(g: &mut Gen) -> Finding {
    let mut identity = [0u8; 32];
    identity.copy_from_slice(&g.bytes(32..=32));
    Finding {
        rule: g.string(0..=12),
        severity: *g.pick(&[Severity::Error, Severity::Warning, Severity::Note]),
        path: g.string(0..=12),
        span: span(g),
        message: g.string(0..=20),
        labels: g.vec(0..=2, |g| Label { span: span(g), message: g.string(0..=8) }),
        notes: g.vec(0..=2, |g| g.string(0..=8)),
        fix: g.bool().then(|| Fix {
            description: g.string(0..=8),
            applicability: *g.pick(&[Applicability::Safe, Applicability::Unsafe, Applicability::Suggestion]),
            edits: g.vec(0..=3, |g| Edit { span: span(g), replacement: g.string(0..=8) }),
        }),
        identity: Fingerprint::from_bytes(identity),
    }
}

fn directive(g: &mut Gen) -> Directive {
    Directive {
        rules: g.vec(0..=3, |g| g.string(0..=10)),
        reason: g.bool().then(|| g.string(0..=10)),
        until: g.bool().then(|| date(g)),
        reach: if g.bool() { Reach::File } else { Reach::Line(g.int()) },
        span: span(g),
    }
}

fn problem(g: &mut Gen) -> Problem {
    let span = span(g);
    match g.below(4) {
        0 => Problem::Malformed { span, message: g.string(0..=10) },
        1 => Problem::MissingReason { span },
        2 => Problem::Expired { span, until: date(g) },
        _ => Problem::Unused { span },
    }
}

fn analysis(g: &mut Gen) -> Analysis {
    Analysis {
        findings: g.vec(0..=4, finding),
        lines: g.vec(0..=4, Gen::int),
        starts: g.vec(0..=2, |g| (g.int(), g.int())),
        directives: g.vec(0..=3, directive),
        problems: g.vec(0..=3, problem),
        syntax_errors: g.int_in(0..=usize::MAX),
        positions: g.vec(0..=4, |g| {
            let position =
                tx0_diagnostics::Position { line: g.int(), column_utf8: g.int(), column_utf16: g.int() };
            (g.int(), position)
        }),
        unparsable: g.ratio(1, 3).then(|| g.int_in(0..=100)),
        minified: g.ratio(1, 4),
        templated: g.ratio(1, 4),
    }
}

#[test]
fn analyses_survive_the_cache_encoding() {
    check("analyses_survive_the_cache_encoding", 200, |g| {
        let analysis = g.draw(analysis);
        let bytes = encode::analysis(&analysis);
        assert_eq!(encode::decode(&bytes), Some(analysis));
    });
}

#[test]
fn damaged_entries_are_analysed_again() {
    check("damaged_entries_are_analysed_again", 200, |g| {
        let analysis = g.draw(analysis);
        let bytes = encode::analysis(&analysis);
        let cut = g.draw(|g| g.int_in(0..=bytes.len() - 1));
        assert_eq!(encode::decode(&bytes[..cut]), None, "a prefix is never a whole entry");
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(encode::decode(&longer), None, "nothing may follow an entry");
        // A changed byte gives another valid entry or none, and never a panic.
        let mut changed = bytes;
        let at = g.draw(|g| g.int_in(0..=changed.len() - 1));
        changed[at] ^= g.draw(|g| g.int_in(1..=255u8));
        if let Some(other) = encode::decode(&changed) {
            assert_eq!(encode::decode(&encode::analysis(&other)), Some(other));
        }
    });
}

#[test]
fn entries_of_another_format_are_rejected() {
    let good = encode::analysis(&Analysis {
        findings: vec![Finding {
            rule: "r".into(),
            severity: Severity::Warning,
            path: "p".into(),
            span: Span::new(1, 2),
            message: "m".into(),
            labels: Vec::new(),
            notes: Vec::new(),
            fix: Some(Fix { description: "d".into(), applicability: Applicability::Safe, edits: Vec::new() }),
            identity: Fingerprint::from_bytes([7; 32]),
        }],
        lines: vec![0],
        starts: Vec::new(),
        directives: vec![Directive {
            rules: vec!["a/b:c".into()],
            reason: Some("why".into()),
            until: Some(Date { year: 2026, month: 1, day: 2 }),
            reach: Reach::Line(3),
            span: Span::new(0, 1),
        }],
        problems: vec![Problem::Expired {
            span: Span::new(0, 1),
            until: Date { year: 2026, month: 1, day: 2 },
        }],
        syntax_errors: 0,
        positions: Vec::new(),
        unparsable: None,
        minified: false,
        templated: false,
    });
    assert!(encode::decode(&good).is_some());
    let mut other_version = good.clone();
    other_version[4] += 1;
    assert_eq!(encode::decode(&other_version), None);
    let mut other_magic = good.clone();
    other_magic[0] = b'{';
    assert_eq!(encode::decode(&other_magic), None);
    assert_eq!(encode::decode(b""), None);
    assert_eq!(encode::decode(b"{\"findings\":[]}"), None);
    // The strings come first: "r", "p", "m", "d", "a/b:c", "why". The finding follows
    // them: rule 0, severity 1, path 1, span 1+1, message 2, no labels, no notes, a fix.
    let finding = good.iter().position(|&b| b == b'y').unwrap() + 1 + 1;
    assert_eq!(&good[finding..finding + 9], &[0, 1, 1, 1, 1, 2, 0, 0, 1]);
    for (offset, value) in [(1, 3), (5, 9), (8, 2)] {
        let mut changed = good.clone();
        changed[finding + offset] = value;
        assert_eq!(encode::decode(&changed), None, "byte {offset} = {value}");
    }
    // A number written with more bytes than it needs is not the same entry.
    let mut padded = good[..finding].to_vec();
    padded.extend([0x80, 0x00]);
    padded.extend(&good[finding + 1..]);
    assert_eq!(encode::decode(&padded), None);
}

/// A rule that finds nothing, with a version of its own.
struct Probe(RuleInfo);

impl Rule for Probe {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}
}

fn probe(id: &str, version: u32) -> Probe {
    Probe(RuleInfo {
        id: id.into(),
        tier: Tier::Default,
        level: Level::Warning,
        tags: Vec::new(),
        params: Vec::new(),
        summary: String::new(),
        version,
        depth: tx0_config::Depth::Fast,
    })
}

/// A rule's id, version, level and parameters.
type RuleInputs = (&'static str, u32, Level, BTreeMap<String, ParamValue>);

/// Everything a cache key is made of, so that each can be changed alone.
#[derive(Clone)]
struct Inputs {
    build: &'static str,
    language_version: u32,
    path: &'static str,
    content: u8,
    rules: Vec<RuleInputs>,
    /// The fact of the project file of each rule.
    facts: Vec<Option<&'static str>>,
}

fn key(inputs: &Inputs) -> Fingerprint {
    let go = tx0_go_rules::pack();
    let language = Box::leak(Box::new(tx0_syntax::Language {
        name: go.language.name,
        version: inputs.language_version,
        kind_names: go.language.kind_names,
        kind_descriptions: go.language.kind_descriptions,
        text_kinds: go.language.text_kinds,
        is_item: go.language.is_item,
    }));
    let pack = LanguagePack { language, rules: Vec::new().into(), ..go };
    let entry = Entry {
        path: inputs.path.into(),
        stat: Stat { size: 0, mtime_ns: 0, ctime_ns: 0, inode: 0 },
        content: Fingerprint::from_bytes([inputs.content; 32]),
    };
    let rules: Vec<(Probe, Effective)> = inputs
        .rules
        .iter()
        .map(|(id, version, level, params)| {
            let effective =
                Effective { rule: (*id).into(), level: *level, params: params.clone(), because: Vec::new() };
            (probe(id, *version), effective)
        })
        .collect();
    let rules: Vec<(&dyn Rule, &Effective)> = rules.iter().map(|(r, e)| (r as &dyn Rule, e)).collect();
    let config = Config::default();
    let request = Request {
        root: Path::new("/nowhere"),
        files: &[],
        config: &config,
        cache: None,
        today: Date { year: 2026, month: 1, day: 1 },
        threads: 1,
        build: inputs.build,
        measures: true,
        partial: false,
    };
    let facts: Vec<Option<String>> = inputs.facts.iter().map(|f| f.map(str::to_owned)).collect();
    cache_key(
        &request,
        &pack,
        &entry.path,
        entry.content,
        None,
        RulesKey { pack: rules_key(&rules), overlays: None },
        &facts,
    )
}

#[test]
fn every_input_of_an_analysis_changes_its_cache_key() {
    let params = |value: ParamValue| BTreeMap::from([("max".to_owned(), value)]);
    let base = Inputs {
        build: "1.0.0+a",
        language_version: 1,
        path: "a.go",
        content: 1,
        rules: vec![("tx0/go:a", 1, Level::Warning, params(ParamValue::Integer(3)))],
        facts: vec![None],
    };
    let with_rule = |change: &dyn Fn(&mut RuleInputs)| {
        let mut inputs = base.clone();
        change(&mut inputs.rules[0]);
        inputs
    };
    let variants = [
        ("tool version", Inputs { build: "1.0.1+a", ..base.clone() }),
        ("build of the same version", Inputs { build: "1.0.0+b", ..base.clone() }),
        ("language version", Inputs { language_version: 2, ..base.clone() }),
        ("path", Inputs { path: "b.go", ..base.clone() }),
        ("content", Inputs { content: 2, ..base.clone() }),
        ("no rules", Inputs { rules: Vec::new(), facts: Vec::new(), ..base.clone() }),
        ("project fact", Inputs { facts: vec![Some("1.21")], ..base.clone() }),
        ("other project fact", Inputs { facts: vec![Some("1.22")], ..base.clone() }),
        ("empty project fact", Inputs { facts: vec![Some("")], ..base.clone() }),
        ("rule id", with_rule(&|r| r.0 = "tx0/go:b")),
        ("rule version", with_rule(&|r| r.1 = 2)),
        ("level", with_rule(&|r| r.2 = Level::Error)),
        ("integer parameter", with_rule(&|r| r.3 = params(ParamValue::Integer(4)))),
        ("boolean parameter", with_rule(&|r| r.3 = params(ParamValue::Bool(true)))),
        ("string parameter", with_rule(&|r| r.3 = params(ParamValue::String("3".into())))),
        ("list parameter", with_rule(&|r| r.3 = params(ParamValue::List(vec!["3".into()])))),
        ("empty list parameter", with_rule(&|r| r.3 = params(ParamValue::List(Vec::new())))),
        (
            "parameter name",
            with_rule(&|r| r.3 = BTreeMap::from([("min".to_owned(), ParamValue::Integer(3))])),
        ),
        ("no parameters", with_rule(&|r| r.3 = BTreeMap::new())),
        ("another rule", {
            let mut inputs = base.clone();
            inputs.rules.push(("tx0/go:b", 1, Level::Warning, BTreeMap::new()));
            inputs
        }),
    ];
    assert_eq!(key(&base), key(&base.clone()), "the key depends only on the inputs");
    let mut seen = BTreeMap::from([(key(&base), "base")]);
    for (name, inputs) in &variants {
        if let Some(earlier) = seen.insert(key(inputs), name) {
            panic!("changing the {name} gives the same key as {earlier}");
        }
    }
}

#[test]
fn a_text_is_checked_as_the_file_would_be() {
    let dir = tx0_testkit::TempDir::new();
    let text = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
    std::fs::write(dir.path().join("main.go"), text).unwrap();
    let entry = Entry {
        path: "main.go".into(),
        stat: Stat { size: 0, mtime_ns: 0, ctime_ns: 0, inode: 0 },
        content: tx0_index::fingerprint_file(&dir.path().join("main.go")).unwrap(),
    };
    let config = Config::default();
    let files = [entry];
    let request = Request {
        root: dir.path(),
        files: &files,
        config: &config,
        cache: None,
        today: Date { year: 2026, month: 1, day: 1 },
        threads: 1,
        build: "test",
        measures: true,
        partial: false,
    };
    let checker = crate::Checker::with_memory(vec![tx0_go_rules::pack()], 1 << 20);
    let from_text = checker.check_text(&request, "main.go", text).unwrap();
    assert_eq!(from_text.findings.len(), 1);
    // A checker with memory remembers the analysis of the text under the key of a file with
    // that content.
    let from_file = checker.check(&request).unwrap();
    assert_eq!((from_file.checked, from_file.cached), (1, 1));
    assert_eq!(from_text.findings, from_file.findings);
    let fresh = crate::Checker::new(vec![tx0_go_rules::pack()]).check(&request).unwrap();
    assert_eq!(fresh.findings, from_file.findings);
    assert!(checker.check_text(&request, "README.md", "text").is_none(), "no pack handles it");
    assert!(checker.check_text(&request, "main.go", "package main\n").unwrap().findings.is_empty());
}

#[test]
fn an_analysis_is_cached_under_the_content_it_was_made_from() {
    let dir = tx0_testkit::TempDir::new();
    let file = dir.path().join("main.go");
    let clean = "package main\n\nfunc main() {}\n";
    let bad = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
    std::fs::write(&file, clean).unwrap();
    let indexed = Entry {
        path: "main.go".into(),
        stat: Stat { size: 0, mtime_ns: 0, ctime_ns: 0, inode: 0 },
        content: tx0_index::fingerprint_file(&file).unwrap(),
    };
    let config = Config::default();
    let files = [indexed];
    let request = Request {
        root: dir.path(),
        files: &files,
        config: &config,
        cache: None,
        today: Date { year: 2026, month: 1, day: 1 },
        threads: 1,
        build: "test",
        measures: true,
        partial: false,
    };
    let checker = crate::Checker::new(vec![tx0_go_rules::pack()]);
    // The file changes after the index was refreshed and before it is read.
    std::fs::write(&file, bad).unwrap();
    let during = checker.check(&request).unwrap();
    assert_eq!(during.findings.len(), 1, "the bytes read are analysed");
    assert_eq!(during.contents["main.go"], crate::content_fingerprint(bad.as_bytes()));
    // Back to the content the index has: the analysis of the other content must not be
    // taken for it.
    std::fs::write(&file, clean).unwrap();
    let after = checker.check(&request).unwrap();
    assert!(after.findings.is_empty(), "{:?}", after.findings);
    assert_eq!(after.contents["main.go"], crate::content_fingerprint(clean.as_bytes()));
}

#[test]
fn a_panic_while_analysing_a_file_is_reported_and_the_check_goes_on() {
    let dir = tx0_testkit::TempDir::new();
    std::fs::write(dir.path().join("a.go"), "package a\n").unwrap();
    std::fs::write(dir.path().join("b.go"), "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n")
        .unwrap();
    let entry = |path: &str| Entry {
        path: path.into(),
        stat: Stat { size: 0, mtime_ns: 0, ctime_ns: 0, inode: 0 },
        content: tx0_index::fingerprint_file(&dir.path().join(path)).unwrap(),
    };
    let go = tx0_go_rules::pack();
    // A parser with a bug that only `a.go` reaches.
    let pack = LanguagePack {
        parse: |text| {
            assert!(text != b"package a\n", "a parser bug");
            tx0_go::parse(text)
        },
        ..go
    };
    let config = Config::default();
    let files = [entry("a.go"), entry("b.go")];
    let request = Request {
        root: dir.path(),
        files: &files,
        config: &config,
        cache: None,
        today: Date { year: 2026, month: 1, day: 1 },
        threads: 2,
        build: "test",
        measures: true,
        partial: false,
    };
    let report = crate::Checker::new(vec![pack]).check(&request).unwrap();
    let rules: Vec<(&str, &str)> =
        report.findings.iter().map(|f| (f.path.as_str(), f.rule.as_str())).collect();
    assert_eq!(rules, [("a.go", tx0_rule::INTERNAL_RULE), ("b.go", "tx0/go:self-assignment")]);
    assert!(report.findings[0].message.contains("a parser bug"), "{}", report.findings[0].message);
}

/// A rule that reads the trimmed content of the nearest `version.txt`.
struct Versioned(RuleInfo);

impl Rule for Versioned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(tx0_rule::ProjectFile {
            names: &["version.txt"],
            fact: |content| content.trim().to_owned(),
            inherit: false,
        })
    }
}

#[test]
fn project_facts_come_from_the_nearest_file_up_to_the_root() {
    let dir = tx0_testkit::TempDir::new();
    std::fs::create_dir_all(dir.path().join("a/b/c")).unwrap();
    std::fs::write(dir.path().join("version.txt"), "1\n").unwrap();
    std::fs::write(dir.path().join("a/b/version.txt"), " 2 ").unwrap();
    let versioned = Versioned(probe("tx0/go:versioned", 1).0);
    let plain = probe("tx0/go:plain", 1);
    let effective =
        Effective { rule: "x".into(), level: Level::Warning, params: BTreeMap::new(), because: Vec::new() };
    let rules: Vec<(&dyn Rule, &Effective)> = vec![(&versioned, &effective), (&plain, &effective)];
    let facts = |path: &str| crate::project_facts(dir.path(), path, &rules);
    assert_eq!(facts("a/b/c/x.go"), [Some("2".to_owned()), None]);
    assert_eq!(facts("a/b/x.go"), [Some("2".to_owned()), None]);
    assert_eq!(facts("a/x.go"), [Some("1".to_owned()), None]);
    assert_eq!(facts("x.go"), [Some("1".to_owned()), None]);
    std::fs::remove_file(dir.path().join("version.txt")).unwrap();
    assert_eq!(facts("a/x.go"), [None, None], "nothing above the root is read");
}

/// A rule that reads the first line `v = ...` of `a.cfg`, `b.cfg`, the sources below `logic/`
/// and the files `*.proj`; a value ending in `?` is settled by a line `sure`.
struct Inheriting(RuleInfo);

impl Rule for Inheriting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(tx0_rule::ProjectFile {
            names: &["a.cfg", "b.cfg", "logic/", "*.proj"],
            fact: |content| {
                let value = content.lines().find_map(|l| l.strip_prefix("v = ")).unwrap_or_default();
                match value.strip_suffix('?') {
                    Some(v) if content.lines().any(|l| l == "sure") => format!("{v} sure"),
                    _ => value.to_owned(),
                }
            },
            inherit: true,
        })
    }
}

#[test]
fn inherited_facts_come_from_the_nearest_file_that_has_one() {
    let dir = tx0_testkit::TempDir::new();
    std::fs::create_dir_all(dir.path().join("m/n/o")).unwrap();
    std::fs::write(dir.path().join("a.cfg"), "v = 1\n").unwrap();
    std::fs::write(dir.path().join("m/a.cfg"), "w = 0\n").unwrap();
    std::fs::write(dir.path().join("m/b.cfg"), "v = 2\n").unwrap();
    std::fs::write(dir.path().join("m/n/a.cfg"), "nothing\n").unwrap();
    let inheriting = Inheriting(probe("tx0/go:inheriting", 1).0);
    let effective =
        Effective { rule: "x".into(), level: Level::Warning, params: BTreeMap::new(), because: Vec::new() };
    let rules: Vec<(&dyn Rule, &Effective)> = vec![(&inheriting, &effective)];
    let facts = |path: &str| crate::project_facts(dir.path(), path, &rules);
    assert_eq!(
        facts("m/n/o/x.go"),
        [Some("2".to_owned())],
        "past an empty file to b.cfg beside an empty a.cfg"
    );
    assert_eq!(facts("m/x.go"), [Some("2".to_owned())]);
    assert_eq!(facts("x.go"), [Some("1".to_owned())]);
    std::fs::write(dir.path().join("m/b.cfg"), "\n").unwrap();
    assert_eq!(facts("m/n/x.go"), [Some("1".to_owned())], "up to the root");
    std::fs::write(dir.path().join("a.cfg"), "\n").unwrap();
    assert_eq!(facts("m/n/x.go"), [Some(String::new())], "files without the fact");
    std::fs::create_dir_all(dir.path().join("logic/src/main")).unwrap();
    std::fs::write(dir.path().join("logic/build.gradle.kts"), "v = 9\n").unwrap();
    std::fs::write(dir.path().join("logic/src/main/x.kt"), "v = 3\n").unwrap();
    assert_eq!(
        facts("m/n/x.go"),
        [Some("3".to_owned())],
        "the sources of a directory, without build scripts"
    );
    std::fs::write(dir.path().join("m/n/Two.proj"), "v = 5\n").unwrap();
    std::fs::write(dir.path().join("m/n/One.proj"), "w = 4\n").unwrap();
    assert_eq!(facts("m/n/o/x.go"), [Some("5".to_owned())], "the files of a pattern, read together");
    std::fs::write(dir.path().join("m/n/Two.proj"), "v = 5?\n").unwrap();
    assert_eq!(facts("m/n/o/x.go"), [Some("5".to_owned())], "a tentative fact that nothing above settles");
    std::fs::write(dir.path().join("a.cfg"), "sure\n").unwrap();
    assert_eq!(facts("m/n/o/x.go"), [Some("5 sure".to_owned())], "a tentative fact settled above");
}

#[test]
fn memory_stays_within_its_budget_and_keeps_what_is_used() {
    let memory = crate::Memory {
        budget: 1000,
        generations: std::sync::Mutex::default(),
        texts: std::sync::Mutex::default(),
    };
    let key = |i: u8| Fingerprint::from_bytes([i; 32]);
    for i in 0..100 {
        memory.insert(key(i), Analysis::default(), 100);
        // The first one is used all the time, so it stays.
        assert!(memory.get(key(0)).is_some(), "after {i}");
        let g = memory.generations.lock().unwrap();
        let held: usize = g.current.values().chain(g.previous.values()).map(|(_, w)| w).sum();
        assert!(held <= 1000, "{held} bytes held");
    }
    assert!(memory.get(key(1)).is_none(), "an old entry was dropped");
    memory.insert(key(200), Analysis::default(), 600);
    assert!(memory.get(key(200)).is_none(), "an entry larger than half the budget is not kept");
}

#[test]
fn texts_of_editors_stay_within_half_the_budget_in_bytes() {
    let memory = crate::Memory {
        budget: 64 << 10,
        generations: std::sync::Mutex::default(),
        texts: std::sync::Mutex::default(),
    };
    let key = |i: u8| Fingerprint::from_bytes([i; 32]);
    let finding = Finding {
        rule: "tx0/x:y".into(),
        severity: Severity::Warning,
        path: "a.go".into(),
        span: Span::new(0, 1),
        message: "m".repeat(200),
        labels: Vec::new(),
        notes: Vec::new(),
        fix: None,
        identity: Fingerprint::from_bytes([0; 32]),
    };
    // About 4 KiB each: far fewer paths than the count allows fit in 32 KiB.
    let analysis = Analysis { findings: vec![finding; 12], ..Analysis::default() };
    let weight = crate::held(&analysis);
    assert!((3 << 10..8 << 10).contains(&weight), "{weight}");
    for i in 0..100 {
        memory.insert_text(&format!("{i}.go"), key(i), analysis.clone());
        let texts = memory.texts.lock().unwrap();
        assert!(texts.bytes <= 32 << 10, "{} bytes after {i}", texts.bytes);
        assert_eq!(texts.bytes, texts.by_path.values().map(|(.., w)| w).sum::<usize>());
    }
    assert!(memory.get_text("99.go", key(99)).is_some(), "the newest is kept");
    // A newer text of a path replaces the one before and its weight.
    memory.insert_text("99.go", key(1), Analysis::default());
    assert!(memory.get_text("99.go", key(99)).is_none());
    let huge = Analysis { findings: vec![analysis.findings[0].clone(); 200], ..Analysis::default() };
    memory.insert_text("huge.go", key(2), huge);
    assert!(memory.get_text("huge.go", key(2)).is_none(), "more than half the budget is not kept");
}

#[test]
fn a_shared_extension_goes_to_the_pack_with_more_files_of_its_own() {
    let go = tx0_go_rules::pack;
    let first = LanguagePack { extensions: &["a", "h"], rules: Vec::new().into(), ..go() };
    let second = LanguagePack { extensions: &["b", "h"], rules: Vec::new().into(), ..go() };
    let checker = crate::Checker::new(vec![first, second]);
    let entry = |path: &str| Entry {
        path: path.into(),
        stat: Stat { size: 0, mtime_ns: 0, ctime_ns: 0, inode: 0 },
        content: Fingerprint::from_bytes([0; 32]),
    };
    let chosen = |files: &[Entry]| {
        let shares = checker.shares(files);
        checker.pack_shared("x.h", &shares).unwrap().extensions[0]
    };
    assert_eq!(chosen(&[]), "a", "the first on a tie");
    assert_eq!(chosen(&[entry("1.b"), entry("2.b"), entry("3.a"), entry("x.h")]), "b");
    assert_eq!(chosen(&[entry("1.a"), entry("2.b"), entry("3.a")]), "a");
    assert!(checker.pack_shared("x.c", &[0, 0]).is_none());
}

#[test]
fn a_shared_extension_goes_to_the_pack_that_recognizes_the_text() {
    let go = tx0_go_rules::pack;
    let first = LanguagePack { extensions: &["a", "h"], rules: Vec::new().into(), ..go() };
    let second = LanguagePack {
        extensions: &["b", "h"],
        rules: Vec::new().into(),
        recognizes: Some(|text: &[u8]| text.starts_with(b"b:")),
        templated: None,
        ..go()
    };
    let checker = crate::Checker::new(vec![first, second]);
    let chosen =
        |text: Option<&[u8]>| checker.packs[checker.shared_pack("x.h", &[5, 0], text).unwrap()].extensions[0];
    assert_eq!(chosen(None), "a", "without the text, by shares");
    assert_eq!(chosen(Some(b"a: x")), "a", "a text no pack recognizes goes by shares");
    assert_eq!(chosen(Some(b"b: x")), "a", "a tree with no file of b's own keeps its headers");
    let with_b =
        |text: Option<&[u8]>| checker.packs[checker.shared_pack("x.h", &[5, 1], text).unwrap()].extensions[0];
    assert_eq!(with_b(Some(b"b: x")), "b");
    assert_eq!(checker.shared_pack("x.h", &[0, 0], Some(b"b: x")), Some(1), "no tree: by the text");
    assert!(checker.recognized_by_text("x.h"));
    assert!(!checker.recognized_by_text("x.b"), "a pack alone takes its own extension");
    assert_eq!(checker.shared_pack("x.b", &[5, 0], Some(b"a")), Some(1));
}

#[test]
fn a_file_without_an_extension_goes_to_the_pack_that_recognizes_its_first_line() {
    let go = tx0_go_rules::pack;
    let named = LanguagePack { extensions: &["a", "Run"], rules: Vec::new().into(), ..go() };
    let scripts = LanguagePack {
        extensions: &["b", tx0_rule::FIRST_LINE],
        rules: Vec::new().into(),
        recognizes: Some(|text: &[u8]| text.starts_with(b"#!b")),
        templated: None,
        ..go()
    };
    let checker = crate::Checker::new(vec![named, scripts]);
    let chosen = |path: &str, text: &[u8]| checker.shared_pack(path, &[], Some(text));
    assert_eq!(chosen("tools/build", b"#!b\nx"), Some(1));
    assert_eq!(chosen("tools/build", b"#!c\nx"), None, "a first line the pack does not run");
    assert_eq!(checker.shared_pack("tools/build", &[], None), None, "without the text");
    assert_eq!(chosen("tools/build.c", b"#!b"), None, "a file with an extension goes by it");
    assert_eq!(chosen("x.y/Run", b"#!b"), Some(0), "a file a pack handles by its name keeps it");
    assert_eq!(chosen("testdata/build", b"#!b"), None, "a path the pack leaves alone");
    assert!(!checker.handles("tools/build"), "a path alone does not say");
}

#[test]
fn a_configured_dialect_chooses_the_pack_of_its_family() {
    let named = |name: &'static str, extensions: &'static [&'static str]| {
        let go = tx0_go_rules::pack();
        let language = Box::leak(Box::new(tx0_syntax::Language { name, ..*go.language }));
        LanguagePack { language, extensions, rules: Vec::new().into(), ..go }
    };
    let checker = crate::Checker::new(vec![named("x", &["x"]), named("x-y", &["xy"]), named("z", &["z"])]);
    let mut config = Config::default();
    let chosen = |config: &Config, path: &str| checker.pack_for(path, config).map(|p| p.language.name);
    assert_eq!(chosen(&config, "a.x"), Some("x"));
    assert_eq!(chosen(&config, "a.xy"), Some("x-y"));
    config.dialects.insert("x".to_owned(), "y".to_owned());
    assert_eq!(chosen(&config, "a.x"), Some("x-y"));
    assert_eq!(chosen(&config, "a.z"), Some("z"));
    config.dialects.insert("x".to_owned(), "unknown".to_owned());
    assert_eq!(chosen(&config, "a.x"), Some("x"), "an unknown dialect leaves the pack as found");
    assert_eq!(chosen(&config, "a.md"), None);
}

#[test]
fn facts_written_at_once_hash_as_written_one_by_one() {
    let facts = [None, Some("1.21".to_owned()), None, Some(String::new()), Some("é".to_owned())];
    let mut one_by_one = tx0_fingerprint::StableHasher::new("test");
    for fact in &facts {
        match fact {
            Some(fact) => one_by_one.write(&(1u8, fact)),
            None => one_by_one.write(&0u8),
        }
    }
    let mut at_once = tx0_fingerprint::StableHasher::new("test");
    at_once.write_raw(&crate::facts_bytes(&facts));
    assert_eq!(at_once.finish(), one_by_one.finish());
}

#[test]
fn an_editor_changing_one_file_keeps_one_analysis_of_it_in_memory() {
    let dir = tx0_testkit::TempDir::new();
    let config = Config::default();
    let request = Request {
        root: dir.path(),
        files: &[],
        config: &config,
        cache: None,
        today: Date { year: 2026, month: 1, day: 1 },
        threads: 1,
        build: "test",
        measures: false,
        partial: false,
    };
    let checker = crate::Checker::with_memory(vec![tx0_go_rules::pack()], 64 << 20);
    let sizes = || {
        let memory = checker.memory.as_ref().unwrap();
        let g = memory.generations.lock().unwrap();
        (g.current.len() + g.previous.len(), memory.texts.lock().unwrap().by_path.len())
    };
    for i in 0..5000 {
        let text = format!("package main\n\nfunc main() {{\n\tx := {i}\n\tx = x\n\t_ = x\n}}\n");
        let report = checker.check_text(&request, "main.go", &text).unwrap();
        assert_eq!(report.findings.len(), 1);
        assert_eq!(sizes(), (0, 1), "after {i} changes");
    }
    // The newest text is answered from memory.
    let last = "package main\n\nfunc main() {\n\tx := 4999\n\tx = x\n\t_ = x\n}\n";
    assert_eq!(checker.check_text(&request, "main.go", last).unwrap().findings.len(), 1);
    assert_eq!(sizes(), (0, 1));
}
