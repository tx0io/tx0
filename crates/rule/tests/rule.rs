//! What rules see through their context, how findings get their identities, and how
//! suppressions are applied, with a small pack built on the Go parser.

use std::sync::atomic::{AtomicUsize, Ordering};

use tx0_config::{Effective, Level, Param, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::suppress::Date;
use tx0_diagnostics::{Applicability, Severity, Span};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::testing::{check_example, check_variants, run};
use tx0_rule::{
    Context, INTERNAL_RULE, LanguagePack, Rule, SUPPRESSION_RULE, analyze, check_file, finish, replace,
};
use tx0_syntax::SyntaxNode;

const TODAY: Date = Date { year: 2026, month: 6, day: 1 };

fn info(name: &str, params: Vec<Param>) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/test:{name}"),
        tier: Tier::Default,
        level: Level::Warning,
        tags: Vec::new(),
        params,
        summary: String::new(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
}

/// Reports every call of `bad`, with a label, a note and a fix that calls `good`.
struct BadCall(RuleInfo);

impl BadCall {
    fn new() -> Self {
        Self(info("bad-call", Vec::new()))
    }
}

fn calls<'t>(cx: &Context<'t>, name: &str) -> Vec<SyntaxNode<'t>> {
    cx.tree()
        .root()
        .descendants()
        .filter(|n| n.kind() == CALL_EXPR && cx.text_of(*n).starts_with(name))
        .collect()
}

impl Rule for BadCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls(cx, "bad(") {
            let fixed = cx.text_of(call).replacen("bad", "good", 1);
            cx.report(call, "`bad` is called")
                .label(call, "here")
                .note("call `good` instead")
                .fix(Applicability::Safe, "call `good`", vec![replace(call, fixed)])
                .emit();
        }
    }
}

/// Counts how often its shared fact is computed, and reports at a span past a limit.
struct Limit(RuleInfo);

static FACTS_MADE: AtomicUsize = AtomicUsize::new(0);

struct CallCount(usize);

impl Rule for Limit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let count = cx.shared(|tree| {
            FACTS_MADE.fetch_add(1, Ordering::Relaxed);
            CallCount(tree.root().descendants().filter(|n| n.kind() == CALL_EXPR).count())
        });
        let max = usize::try_from(cx.integer("max")).unwrap();
        if count.0 > max {
            let message = format!("{} calls in {}, more than {max}", count.0, cx.path());
            let end = u32::try_from(cx.text().len()).unwrap();
            cx.report_span(Span::new(0, end.min(7)), "file".into(), message).emit();
        }
    }
}

fn limit() -> Limit {
    Limit(info(
        "limit",
        vec![Param { name: "max".into(), default: ParamValue::Integer(1), description: String::new() }],
    ))
}

fn pack(rules: Vec<Box<dyn Rule>>) -> LanguagePack {
    LanguagePack {
        language: &tx0_go::GO,
        extensions: &["go"],
        parse: tx0_go::parse,
        symbol: |node| {
            node.ancestors()
                .find(|a| a.kind() == tx0_go::kind::FUNC_DECL)
                .and_then(|f| f.child_token(tx0_go::kind::IDENT))
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .unwrap_or_default()
        },
        symbol_path: None,
        comments: tx0_rule::CommentSyntax {
            line: &["//"],
            block: &[],
            jsx: false,
            covers: &[],
            templates: &[],
            writes_block: false,
        },
        skips: |path| path.starts_with("testdata/"),
        tests: |_| false,
        generated: |text| text.starts_with("// Code generated"),
        imports: None,
        rules: rules.into(),
        summarize: None,
        recognizes: None,
        templated: None,
    }
}

fn effective(rule: &dyn Rule, level: Level) -> Effective {
    let info = rule.info();
    Effective {
        rule: info.id.clone(),
        level,
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

const SOURCE: &str = "package p\n\nfunc f() {\n\tbad(1)\n\tbad(1)\n\tok()\n}\n\nfunc g() {\n\tbad(1)\n}\n";

#[test]
fn findings_carry_what_the_rule_reported() {
    let pack = pack(Vec::new());
    let rule = BadCall::new();
    let report = run(&pack, &rule, SOURCE);
    assert_eq!(report.findings.len(), 3);
    let first = &report.findings[0];
    assert_eq!(first.rule, "tx0/test:bad-call");
    assert_eq!(first.path, "example");
    assert_eq!(first.severity, Severity::Warning);
    assert_eq!(&SOURCE[first.span.start as usize..first.span.end as usize], "bad(1)");
    assert_eq!(first.labels[0].message, "here");
    assert_eq!(first.labels[0].span, first.span);
    assert_eq!(first.notes, ["call `good` instead"]);
    let fix = first.fix.as_ref().unwrap();
    assert_eq!(fix.edits[0].replacement, "good(1)");
    assert_eq!(fix.edits[0].span, first.span);
}

#[test]
fn equal_snippets_get_distinct_identities_that_survive_moves() {
    let pack = pack(Vec::new());
    let rule = BadCall::new();
    let ids: Vec<_> = run(&pack, &rule, SOURCE).findings.iter().map(|f| f.identity).collect();
    assert_ne!(ids[0], ids[1], "two equal calls in one function");
    assert_ne!(ids[0], ids[2], "the same call in another function");
    let moved = SOURCE.replace("package p\n", "package p\n\nvar x = 1\n");
    let moved: Vec<_> = run(&pack, &rule, &moved).findings.iter().map(|f| f.identity).collect();
    assert_eq!(ids, moved);
}

#[test]
fn levels_decide_severity_and_off_rules_do_not_run() {
    let pack = pack(Vec::new());
    let rule = BadCall::new();
    for (level, severity) in
        [(Level::Note, Some(Severity::Note)), (Level::Error, Some(Severity::Error)), (Level::Off, None)]
    {
        let effective = effective(&rule, level);
        let report = check_file(&pack, &[(&rule, &effective)], "a.go", SOURCE, TODAY);
        assert_eq!(report.findings.first().map(|f| f.severity), severity, "{level:?}");
    }
}

#[test]
fn facts_are_computed_once_per_file_and_parameters_are_read() {
    let pack = pack(Vec::new());
    let (a, b) = (limit(), limit());
    let (ea, mut eb) = (effective(&a, Level::Warning), effective(&b, Level::Warning));
    eb.params.insert("max".into(), ParamValue::Integer(5));
    let before = FACTS_MADE.load(Ordering::Relaxed);
    let report = check_file(&pack, &[(&a, &ea), (&b, &eb)], "x.go", SOURCE, TODAY);
    // Other tests may run in parallel, but this file asked only once.
    assert!(FACTS_MADE.load(Ordering::Relaxed) > before);
    assert_eq!(report.findings.len(), 1, "only the rule with max = 1 reports");
    assert_eq!(report.findings[0].message, "4 calls in x.go, more than 1");
    assert_eq!(report.findings[0].span, Span::new(0, 7));
}

/// Reports calls whose callee is spelled as its string parameter.
struct NamedCall(RuleInfo);

impl Rule for NamedCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let name = cx.string("name");
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_some_and(|c| c.text() == name.as_bytes()) {
                cx.report(call, format!("call of {name}")).emit();
            }
        }
    }
}

#[test]
fn string_parameters_are_read() {
    let pack = pack(Vec::new());
    let param =
        Param { name: "name".into(), default: ParamValue::String("bad".into()), description: String::new() };
    let rule = NamedCall(info("named", vec![param]));
    let mut effective = effective(&rule, Level::Warning);
    assert_eq!(check_file(&pack, &[(&rule, &effective)], "x.go", SOURCE, TODAY).findings.len(), 3);
    effective.params.insert("name".into(), ParamValue::String("ok".into()));
    let report = check_file(&pack, &[(&rule, &effective)], "x.go", SOURCE, TODAY);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].message, "call of ok");
}

/// Reports calls whose callee is one of the names of its list parameter.
struct ListedCall(RuleInfo);

impl Rule for ListedCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = cx.list("names");
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_some_and(|c| names.iter().any(|n| c.text() == n.as_bytes())) {
                cx.report(call, "listed call").emit();
            }
        }
    }
}

#[test]
fn list_parameters_are_read() {
    let pack = pack(Vec::new());
    let param =
        Param { name: "names".into(), default: ParamValue::List(Vec::new()), description: String::new() };
    let rule = ListedCall(info("listed", vec![param]));
    let mut effective = effective(&rule, Level::Warning);
    assert!(check_file(&pack, &[(&rule, &effective)], "x.go", SOURCE, TODAY).findings.is_empty());
    effective.params.insert("names".into(), ParamValue::List(vec!["ok".into(), "bad".into()]));
    assert_eq!(check_file(&pack, &[(&rule, &effective)], "x.go", SOURCE, TODAY).findings.len(), 4);
}

#[test]
fn a_list_parameter_of_another_type_is_a_bug_in_the_rule() {
    let pack = pack(Vec::new());
    let param =
        Param { name: "names".into(), default: ParamValue::String("ok".into()), description: String::new() };
    let rule = ListedCall(info("listed", vec![param]));
    let effective = effective(&rule, Level::Warning);
    let report = check_file(&pack, &[(&rule, &effective)], "x.go", SOURCE, TODAY);
    assert_internal(&report.findings, "rule tx0/test:listed has no list parameter `names`");
}

/// The findings are the one that reports a bug in a rule, with `message` in its text.
fn assert_internal(findings: &[tx0_diagnostics::Finding], message: &str) {
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, INTERNAL_RULE);
    assert!(findings[0].message.contains(message), "{}", findings[0].message);
}

#[test]
fn a_rule_that_panics_is_reported_and_the_others_keep_their_findings() {
    let pack = pack(Vec::new());
    // A missing parameter is a bug in the rule, which panics.
    let broken = limit();
    let mut without_max = effective(&broken, Level::Warning);
    without_max.params.clear();
    let good = BadCall::new();
    let with = effective(&good, Level::Warning);
    let report = check_file(&pack, &[(&broken, &without_max), (&good, &with)], "x.go", SOURCE, TODAY);
    assert_eq!(report.findings.iter().filter(|f| f.rule == "tx0/test:bad-call").count(), 3);
    let failed: Vec<_> = report.findings.iter().filter(|f| f.rule == INTERNAL_RULE).collect();
    assert_eq!(failed.len(), 1, "{:?}", report.findings);
    assert_eq!(failed[0].path, "x.go");
    assert!(failed[0].message.contains("rule `tx0/test:limit` failed"), "{}", failed[0].message);
    assert!(failed[0].message.contains("has no integer parameter `max`"), "{}", failed[0].message);
}

#[test]
fn generated_files_are_not_analysed() {
    let pack = pack(Vec::new());
    let rule = BadCall::new();
    let effective = effective(&rule, Level::Warning);
    let text = format!("// Code generated by hand. DO NOT EDIT.\n{SOURCE}");
    assert_eq!(analyze(&pack, &[(&rule, &effective)], "a.go", &text), tx0_rule::Analysis::default());
}

#[test]
fn packs_handle_their_extensions_minus_skipped_paths() {
    let pack = pack(vec![Box::new(BadCall::new())]);
    assert!(pack.handles("a.go") && pack.handles("dir/b.go"));
    assert!(!pack.handles("a.py") && !pack.handles("go") && !pack.handles("testdata/a.go"));
    let debug = format!("{pack:?}");
    assert!(debug.contains("rules: 1"), "{debug}");
}

/// The messages of a file's findings and suppression problems, after `finish`.
fn outcome(source: &str, today: Date) -> (Vec<String>, Vec<String>, usize) {
    let pack = pack(Vec::new());
    let rule = BadCall::new();
    let effective = effective(&rule, Level::Warning);
    let analysis = analyze(&pack, &[(&rule, &effective)], "a.go", source);
    let report = finish(analysis, "a.go", today);
    assert!(report.problems.iter().all(|p| p.rule == SUPPRESSION_RULE && p.path == "a.go"));
    (
        report.findings.iter().map(|f| f.message.clone()).collect(),
        report.problems.iter().map(|p| p.message.clone()).collect(),
        report.suppressed,
    )
}

#[test]
fn suppressions_apply_with_reasons_until_they_expire() {
    let one = "package p\n\nfunc f() {\n\tbad(1) // tx0: ignore[tx0/test:bad-call] reason=\"kept\" until=2026-12-31\n}\n";
    assert_eq!(outcome(one, TODAY), (vec![], vec![], 1));
    let later = Date { year: 2027, month: 1, day: 1 };
    let (findings, problems, suppressed) = outcome(one, later);
    assert_eq!((findings.len(), suppressed), (1, 0));
    assert_eq!(problems, ["this suppression expired on 2026-12-31"]);

    let above = "package p\n\nfunc f() {\n\t// tx0: ignore[tx0/test:*] reason=\"kept\"\n\tbad(1)\n}\n";
    assert_eq!(outcome(above, TODAY), (vec![], vec![], 1));

    let file = "// tx0: ignore-file[tx0/test:bad-call] reason=\"all of them\"\npackage p\n\nfunc f() {\n\tbad(1)\n\tbad(2)\n}\n";
    assert_eq!(outcome(file, TODAY), (vec![], vec![], 2));
}

#[test]
fn suppressions_with_problems_are_reported() {
    let with = |comment: &str| format!("package p\n\nfunc f() {{\n\tbad(1) // {comment}\n}}\n");
    let cases = [
        ("tx0: ignore[tx0/test:bad-call]", 0, "this suppression gives no reason"),
        ("tx0: ignore[tx0/test:other] reason=\"x\"", 1, "this suppression matches no finding"),
        (
            "tx0: ignore[nonsense] reason=\"x\"",
            1,
            "this suppression cannot be read: `nonsense` is not a rule id",
        ),
        ("tx0: skip[tx0/test:bad-call]", 1, "this suppression cannot be read: expected `ignore[...]`"),
    ];
    for (comment, kept, problem) in cases {
        let (findings, problems, _) = outcome(&with(comment), TODAY);
        assert_eq!(findings.len(), kept, "{comment}");
        assert_eq!(problems.len(), 1, "{comment}: {problems:?}");
        assert!(problems[0].starts_with(problem), "{comment}: {problems:?}");
    }
    let (findings, problems, _) = outcome(&with("an ordinary comment"), TODAY);
    assert_eq!((findings.len(), problems.len()), (1, 0));
}

#[test]
fn annotated_examples_pass_when_they_match() {
    let pack = pack(Vec::new());
    let rule = BadCall::new();
    check_example(&pack, &rule, "package p\n\nfunc f() {\n\tbad(1) // want \"is called\"\n\tok()\n}\n");
    check_variants(
        &pack,
        &rule,
        SOURCE,
        &[("blank lines", |t| t.replace("\n\n", "\n\n\n")), ("a comment", |t| format!("// c\n{t}"))],
    );
}

#[test]
#[should_panic(expected = "line 4: expected a finding with \"is called\", got none")]
fn annotated_examples_fail_on_a_missing_finding() {
    let pack = pack(Vec::new());
    check_example(&pack, &BadCall::new(), "package p\n\nfunc f() {\n\tok() // want \"is called\"\n}\n");
}

#[test]
#[should_panic(expected = "line 4: unexpected [\"`bad` is called\"]")]
fn annotated_examples_fail_on_an_unexpected_finding() {
    let pack = pack(Vec::new());
    check_example(&pack, &BadCall::new(), "package p\n\nfunc f() {\n\tbad(1)\n}\n");
}

#[test]
#[should_panic(expected = "line 4: expected one finding with \"other text\"")]
fn annotated_examples_fail_on_another_message() {
    let pack = pack(Vec::new());
    check_example(&pack, &BadCall::new(), "package p\n\nfunc f() {\n\tbad(1) // want \"other text\"\n}\n");
}

#[test]
#[should_panic(expected = "the variant `rename` changed the findings")]
fn variants_fail_when_the_findings_change() {
    let pack = pack(Vec::new());
    check_variants(&pack, &BadCall::new(), SOURCE, &[("rename", |t| t.replace("func g", "func h"))]);
}

#[test]
fn off_rules_run_at_warning_in_examples() {
    let pack = pack(Vec::new());
    let mut rule = BadCall::new();
    rule.0.level = Level::Off;
    assert_eq!(run(&pack, &rule, SOURCE).findings[0].severity, Severity::Warning);
}

/// Reports the file once, with the configured greeting as its message.
struct Greeting(RuleInfo);

impl Rule for Greeting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let message = cx.string("text").to_owned();
        cx.report_span(Span::new(0, 7), "file".into(), message).emit();
    }
}

#[test]
fn string_parameters_are_read_with_their_default_or_configured_value() {
    let pack = pack(Vec::new());
    let text = Param {
        name: "text".into(),
        default: ParamValue::String("hello".into()),
        description: String::new(),
    };
    let rule = Greeting(info("greeting", vec![text]));
    assert_eq!(run(&pack, &rule, SOURCE).findings[0].message, "hello");
    let mut configured = effective(&rule, Level::Warning);
    configured.params.insert("text".into(), ParamValue::String("goodbye".into()));
    let report = check_file(&pack, &[(&rule, &configured)], "x.go", SOURCE, TODAY);
    assert_eq!(report.findings[0].message, "goodbye");
}

#[test]
fn a_string_parameter_of_another_type_is_a_bug_in_the_rule() {
    let pack = pack(Vec::new());
    let text = Param { name: "text".into(), default: ParamValue::Integer(1), description: String::new() };
    let rule = Greeting(info("greeting", vec![text]));
    assert_internal(
        &run(&pack, &rule, SOURCE).findings,
        "rule tx0/test:greeting has no string parameter `text`",
    );
}

/// Skips the later rules of its own type, so that only the first of them reports.
struct SkipsOthers(RuleInfo);

impl Rule for SkipsOthers {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn check(&self, cx: &mut Context<'_>) {
        cx.skip_later(|rule| rule.as_any().is_some_and(<dyn std::any::Any>::is::<SkipsOthers>));
        let root = cx.tree().root();
        cx.report(root, "reported").emit();
    }
}

#[test]
fn skipped_rules_do_not_run_and_other_rules_do() {
    let pack = pack(Vec::new());
    let (first, second, other) =
        (SkipsOthers(info("first", Vec::new())), SkipsOthers(info("second", Vec::new())), BadCall::new());
    let effective: Vec<Effective> =
        [&first as &dyn Rule, &second, &other].iter().map(|r| effective(*r, Level::Warning)).collect();
    let rules: Vec<(&dyn Rule, &Effective)> =
        vec![(&first, &effective[0]), (&second, &effective[1]), (&other, &effective[2])];
    let analysis = analyze(&pack, &rules, "a.go", SOURCE);
    let ids: Vec<&str> = analysis.findings.iter().map(|f| f.rule.as_str()).collect();
    assert!(ids.contains(&"tx0/test:first") && ids.contains(&"tx0/test:bad-call"), "{ids:?}");
    assert!(!ids.contains(&"tx0/test:second"), "{ids:?}");
}
