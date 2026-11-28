//! The second phase in a check: findings across files, the cache, and what an edit costs.

use std::fs;
use std::path::Path;

use tx0_check::{Checker, Report, Request};
use tx0_config::Config;
use tx0_diagnostics::suppress::Date;
use tx0_index::{Index, Options};
use tx0_store::{Cache, Config as StoreConfig, SegmentStore};
use tx0_testkit::TempDir;

const TODAY: Date = Date { year: 2026, month: 6, day: 1 };

fn run(checker: &Checker, root: &Path, cache: Option<&Cache>) -> Report {
    let mut index = Index::default();
    index.refresh_with(root, &root.join(".git-probe"), Options { ignore_files: true, threads: 2 }).unwrap();
    let config = Config::default();
    let request = Request {
        root,
        files: index.entries(),
        config: &config,
        cache,
        today: TODAY,
        threads: 3,
        tool_version: "test",
    };
    checker.check(&request).unwrap()
}

fn write(root: &Path, path: &str, text: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    // A new file each time, so that a check never sees a half-written one.
    let tmp = full.with_extension("tmp");
    fs::write(&tmp, text).unwrap();
    fs::rename(tmp, full).unwrap();
}

const SHAPE: &str = "package a;\n\npublic interface Shape {\n  double area();\n}\n";
const SQUARE: &str = "package b;\n\nimport a.Shape;\n\nclass Square implements Shape {\n  public double area() {\n    return 1;\n  }\n}\n";

fn rules(report: &Report) -> Vec<(&str, &str)> {
    let mut out: Vec<(&str, &str)> = report
        .findings
        .iter()
        .filter(|f| f.rule.ends_with(":unimplemented-abstract-method"))
        .map(|f| (f.path.as_str(), f.message.as_str()))
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn an_edit_in_a_body_checks_no_other_file_and_a_signature_checks_its_readers() {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    write(&root, "src/a/Shape.java", SHAPE);
    write(&root, "src/b/Square.java", SQUARE);
    write(&root, "src/c/Unrelated.java", "package c;\n\nclass Unrelated {\n  void run() {}\n}\n");
    let store = Cache::Write(SegmentStore::open(&dir.path().join("cache"), StoreConfig::default()).unwrap());
    let checker = Checker::new(vec![tx0_java_rules::pack()]);

    let first = run(&checker, &root, Some(&store));
    assert!(rules(&first).is_empty());
    assert_eq!(first.second_phase.files, 3);
    assert_eq!(first.second_phase.extracted, 3);
    assert_eq!((first.second_phase.rechecked, first.second_phase.reused), (3, 0));

    // Nothing changed: every outcome is reused.
    let warm = run(&checker, &root, Some(&store));
    assert_eq!(warm.findings, first.findings);
    assert_eq!((warm.second_phase.rechecked, warm.second_phase.reused), (0, 3));

    // A body: one summary is extracted again and equals the old one.
    write(&root, "src/b/Square.java", &SQUARE.replace("return 1;", "return 2.0 * 0.5;"));
    let body = run(&checker, &root, Some(&store));
    assert_eq!(body.second_phase.extracted, 1);
    assert_eq!((body.second_phase.rechecked, body.second_phase.reused), (0, 3));

    // A signature: the file that reads the interface is checked again and gets a finding.
    write(
        &root,
        "src/a/Shape.java",
        &SHAPE.replace("double area();", "double area();\n\n  double perimeter();"),
    );
    let signature = run(&checker, &root, Some(&store));
    assert_eq!(
        rules(&signature),
        [("src/b/Square.java", "`Square` does not implement `perimeter()` of `Shape`")]
    );
    assert!(signature.second_phase.rechecked >= 1 && signature.second_phase.rechecked < 3);

    // A fresh process takes the result of the unchanged project from the store, reading
    // only the summary of the file with a finding, to place it.
    let fresh = Checker::new(vec![tx0_java_rules::pack()]);
    let again = run(&fresh, &root, Some(&store));
    assert_eq!(again.findings, signature.findings);
    assert_eq!(again.second_phase.cached, 1);
    assert_eq!((again.second_phase.rechecked, again.second_phase.reused), (0, 3));
    assert_eq!(again.second_phase.files, 0, "no view is built");
}

#[test]
fn positions_of_findings_follow_the_code_when_the_outcome_is_reused() {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    write(&root, "src/a/Shape.java", SHAPE);
    let text = "package b;\n\nimport a.Shape;\n\nclass Square implements Shape {}\n";
    write(&root, "src/b/Square.java", text);
    let checker = Checker::new(vec![tx0_java_rules::pack()]);
    let first = run(&checker, &root, None);
    let finding = first.findings.iter().find(|f| f.rule.ends_with(":unimplemented-abstract-method")).unwrap();
    assert_eq!(finding.span.start as usize, text.find("Square").unwrap());

    let moved_text = text.replace("class", "// moved\nclass");
    write(&root, "src/b/Square.java", &moved_text);
    let moved = run(&checker, &root, None);
    let after = moved.findings.iter().find(|f| f.rule.ends_with(":unimplemented-abstract-method")).unwrap();
    assert_eq!(moved.second_phase.rechecked, 0);
    assert_eq!(after.span.start as usize, moved_text.find("Square").unwrap());
    assert_eq!(after.identity, finding.identity);
}
