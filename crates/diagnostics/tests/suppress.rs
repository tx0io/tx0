#![allow(clippy::cast_possible_truncation)]

use tx0_diagnostics::suppress::{
    Baseline, Comment, Date, Problem, Reach, added, apply, apply_at, directives,
};
use tx0_diagnostics::{Finding, LineIndex, Severity, Span, identity};
use tx0_testkit::{Rng, for_each_seed};

const TEXT: &str = "\
f()
// tx0: ignore[tx0/go:unchecked-error] reason=\"read-only file\"
conn.Close()
x := y // tx0: ignore[tx0/go:*] reason=\"legacy\" until=2026-12-31
// tx0: ignore[tx0/go:unused] reason=\"nothing here\"
z()
";

fn comments(text: &str) -> Vec<Comment<'_>> {
    let mut out = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if let Some(at) = line.find("//") {
            let start = offset + at;
            let body = line[at + 2..].trim_end_matches('\n');
            out.push(Comment {
                span: Span::new(start as u32, (start + line.trim_end().len() - at) as u32),
                text: body,
            });
        }
        offset += line.len();
    }
    out
}

fn finding_at(rule: &str, needle: &str) -> Finding {
    let start = TEXT.find(needle).unwrap() as u32;
    Finding {
        rule: rule.into(),
        severity: Severity::Warning,
        path: "main.go".into(),
        span: Span::new(start, start + needle.len() as u32),
        message: String::new(),
        labels: Vec::new(),
        notes: Vec::new(),
        fix: None,
        identity: identity(rule, "main", needle, 0),
    }
}

fn date(text: &str) -> Date {
    Date::parse(text).unwrap()
}

#[test]
fn directives_reach_their_line() {
    let lines = LineIndex::new(TEXT);
    let (found, problems) = directives(&comments(TEXT), TEXT, &lines);
    assert!(problems.is_empty(), "{problems:?}");
    let reaches: Vec<Reach> = found.iter().map(|d| d.reach).collect();
    assert_eq!(reaches, [Reach::Line(2), Reach::Line(3), Reach::Line(5)]);
}

#[test]
fn suppressions_apply_expire_and_go_stale() {
    let lines = LineIndex::new(TEXT);
    let (found, _) = directives(&comments(TEXT), TEXT, &lines);
    let findings = || {
        vec![
            finding_at("tx0/go:unchecked-error", "conn.Close()"),
            finding_at("tx0/go:shadow", "x := y"),
            finding_at("tx0/go:other", "f()"),
        ]
    };
    let now = apply(findings(), &found, &lines, date("2026-11-27"));
    assert_eq!(now.kept.len(), 1);
    assert_eq!(now.suppressed.len(), 2);
    assert!(matches!(now.problems.as_slice(), [Problem::Unused { .. }]), "{:?}", now.problems);

    let later = apply(findings(), &found, &lines, date("2027-01-01"));
    assert_eq!(later.kept.len(), 2, "the expired suppression no longer applies");
    assert!(later.problems.iter().any(|p| matches!(p, Problem::Expired { .. })));
}

#[test]
fn malformed_and_unexplained_suppressions_are_problems() {
    for (body, expect_malformed) in [
        (" tx0: ignore[]", true),
        (" tx0: ignore[go:x] reason=\"r\"", true),
        (" tx0: ignore[tx0/go:x reason=\"r\"", true),
        (" tx0: ignore[tx0/go:x] until=2027-02-30 reason=\"r\"", true),
        (" tx0: ignore[tx0/go:x] reason=\"r\" reason=\"s\"", true),
        (" tx0: skip[tx0/go:x]", true),
        (" tx0: ignore[tx0/go:x]", false),
        (" tx0: ignore[tx0/go:x] reason=\"  \"", false),
    ] {
        let text = format!("//{body}\n");
        let lines = LineIndex::new(&text);
        let comment = Comment { span: Span::new(0, text.len() as u32 - 1), text: &text[2..text.len() - 1] };
        let (_, problems) = directives(&[comment], &text, &lines);
        let malformed = matches!(problems.as_slice(), [Problem::Malformed { .. }]);
        let missing = matches!(problems.as_slice(), [Problem::MissingReason { .. }]);
        assert!(if expect_malformed { malformed } else { missing }, "{body}: {problems:?}");
    }
}

#[test]
fn notes_and_block_markers_are_not_suppressions() {
    for body in ["tx0:begin", " tx0:end ", " tx0: run this before a commit", "tx0:"] {
        let text = format!("<!--{body}-->\n");
        let lines = LineIndex::new(&text);
        let comment = Comment { span: Span::new(0, text.len() as u32 - 1), text: &text[4..text.len() - 4] };
        let (found, problems) = directives(&[comment], &text, &lines);
        assert!(found.is_empty() && problems.is_empty(), "{body}: {found:?} {problems:?}");
    }
}

/// The comments of `text` written as `/* ... */`, `<!-- ... -->` or `// ...`, in order.
fn any_comments(text: &str) -> Vec<Comment<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let found = [("/*", "*/"), ("<!--", "-->"), ("//", "\n")]
            .iter()
            .filter_map(|(open, close)| rest.find(open).map(|i| (i, *open, *close)))
            .min_by_key(|(i, _, _)| *i);
        let Some((i, open, close)) = found else { break };
        let start = at + i;
        let body_start = start + open.len();
        let end = text[body_start..].find(close).map_or(text.len(), |j| body_start + j);
        let span_end = if close == "\n" { end } else { end + close.len() };
        out.push(Comment { span: Span::new(start as u32, span_end as u32), text: &text[body_start..end] });
        at = span_end;
    }
    out
}

fn reaches(text: &str) -> Vec<Reach> {
    let lines = LineIndex::new(text);
    let (found, problems) = directives(&any_comments(text), text, &lines);
    assert!(problems.is_empty(), "{problems:?}");
    found.iter().map(|d| d.reach).collect()
}

#[test]
fn comments_in_braces_and_beside_other_comments_reach_the_next_line() {
    let r = " tx0: ignore[tx0/ts:a] reason=\"r\" ";
    // A JSX child: the comment in braces is about the element below.
    assert_eq!(reaches(&format!("<div>\n  {{/*{r}*/}}\n  <b/>\n</div>\n")), [Reach::Line(2)]);
    // Two suppressions on one line, as tx0 writes them for two reasons.
    assert_eq!(reaches(&format!("/*{r}*/ /*{r}*/\na\n")), [Reach::Line(1), Reach::Line(1)]);
    assert_eq!(reaches(&format!("{{/*{r}*/}}{{/*{r}*/}}\na\n")), [Reach::Line(1), Reach::Line(1)]);
    assert_eq!(reaches(&format!("<!-- note --> <!--{r}-->\na\n")), [Reach::Line(1)]);
    // A comment before code on its line keeps reaching the next line, as before.
    assert_eq!(reaches(&format!("/*{r}*/ a\nb\n")), [Reach::Line(1)]);
    // Code before the comment, and a brace that opens a block, keep it on its own line.
    assert_eq!(reaches(&format!("a /*{r}*/\nb\n")), [Reach::Line(0)]);
    assert_eq!(reaches(&format!("f() {{ //{r}\nb\n}}\n")), [Reach::Line(0)]);
    assert_eq!(reaches(&format!("{{ //{r}\nb\n}}\n")), [Reach::Line(0)]);
    assert_eq!(reaches(&format!("x = {{/*{r}*/}}\nb\n")), [Reach::Line(0)]);
}

#[test]
fn one_suppression_names_several_rules() {
    let text = "// tx0: ignore[tx0/css:a, tx0/css:b] reason=\"one line\"\nx\n";
    let lines = LineIndex::new(text);
    let (found, problems) = directives(&comments(text), text, &lines);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(found[0].rules, ["tx0/css:a", "tx0/css:b"]);
}

#[test]
fn a_star_alone_points_to_packages_and_ignore_file() {
    for (body, file_wide) in
        [(" tx0: ignore[*] reason=\"r\"", false), (" tx0: ignore-file[*] reason=\"r\"", true)]
    {
        let text = format!("//{body}\n");
        let lines = LineIndex::new(&text);
        let comment = Comment { span: Span::new(0, text.len() as u32 - 1), text: &text[2..text.len() - 1] };
        let (_, problems) = directives(&[comment], &text, &lines);
        let [Problem::Malformed { message, .. }] = problems.as_slice() else { panic!("{problems:?}") };
        assert!(message.contains("`namespace/package:*`"), "{message}");
        assert_eq!(message.contains("ignore-file[...]"), !file_wide, "{message}");
    }
}

#[test]
fn moved_suppressions_are_not_new() {
    let lines = LineIndex::new(TEXT);
    let (before, _) = directives(&comments(TEXT), TEXT, &lines);
    let moved = format!("\n\n{TEXT}// tx0: ignore[tx0/go:x] reason=\"new\"\n");
    let moved_lines = LineIndex::new(&moved);
    let (after, _) = directives(&comments(&moved), &moved, &moved_lines);
    let new = added(&before, &after);
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].rules, ["tx0/go:x"]);
}

#[test]
fn dates_are_validated() {
    assert!(Date::parse("2028-02-29").is_some());
    for bad in ["2027-02-29", "2026-13-01", "2026-00-10", "2026-1-01", "2026-01-32", "２０２６-01-01"] {
        assert!(Date::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn baselines_round_trip_and_split() {
    for_each_seed(500, |seed| {
        let mut rng = Rng::new(seed);
        let rules = ["tx0/go:a", "tx0/go:b", "acme/java:c"];
        let findings: Vec<Finding> = (0..rng.below(8))
            .map(|i| {
                let mut f = finding_at(rng.pick(&rules), "f()");
                f.identity = identity(&f.rule, "s", "x", i as u32 % 3);
                f
            })
            .collect();
        let baseline = Baseline::of(&findings);
        assert_eq!(Baseline::decode(&baseline.encode()).unwrap(), baseline);
        let (new, known, stale) = baseline.split(findings.clone());
        assert!(new.is_empty());
        assert_eq!(known.len(), findings.len());
        assert_eq!(stale, 0);
        let (new, _, stale) = baseline.split(Vec::new());
        assert!(new.is_empty());
        assert_eq!(stale, baseline.len());
    });
    assert_eq!(Baseline::decode("tx0/go:a nothex\n"), Err(1));
    assert_eq!(Baseline::decode("\nnot a line\n"), Err(2));
}

#[test]
fn a_suppression_of_the_first_line_of_a_token_covers_findings_inside_it() {
    // Line 0 is the comment, line 1 opens a raw string, line 2 holds the finding inside it.
    let text = "// tx0: ignore[tx0/rust:a] reason=\"fixture\"\nconst S: &str = r#\"\nsecret\n\"#;\n";
    let lines = LineIndex::new(text);
    let (found, problems) = directives(&comments(text), text, &lines);
    assert!(problems.is_empty(), "{problems:?}");
    let start = text.find("secret").unwrap() as u32;
    let finding = Finding {
        rule: "tx0/rust:a".into(),
        severity: Severity::Warning,
        path: "a.rs".into(),
        span: Span::new(start, start + 6),
        message: String::new(),
        labels: Vec::new(),
        notes: Vec::new(),
        fix: None,
        identity: identity("tx0/rust:a", "", "secret", 0),
    };
    let today = date("2026-11-30");
    let without = apply_at(vec![finding.clone()], &[2], &[], &found, today);
    assert_eq!(without.kept.len(), 1, "the suppression is for line 1 only");
    let with = apply_at(vec![finding], &[2], &[(0, 1)], &found, today);
    assert_eq!(with.suppressed.len(), 1);
    assert!(with.problems.is_empty(), "{:?}", with.problems);
}
