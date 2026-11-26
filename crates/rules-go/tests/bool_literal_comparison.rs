mod common;

use common::example;
use tx0_diagnostics::Applicability;
use tx0_go_rules::{pack_with, rules};
use tx0_rule::testing::run;

#[test]
fn bool_literal_comparison() {
    example(
        "bool-literal-comparison",
        r#"package p

func f(ok bool, n int, v any) bool {
	if ok == true { // want "the comparison with `true` can be left out"
	}
	if false != ok { // want "the comparison with `false` can be left out"
	}
	if ok == false { // want "the comparison with `false` can be written as a negation"
	}
	if (n > 0) != true { // want "the comparison with `true` can be written as a negation"
	}
	if true == false {
	}
	if v == true { // want "the comparison with `true` can be left out"
	}
	return ok
}
"#,
    );
}

/// The text after applying the fix of each finding, and the applicabilities of the fixes.
fn fixed(text: &str) -> (String, Vec<Applicability>) {
    let rule =
        rules().into_iter().find(|r| r.info().id == "tx0/go:bool-literal-comparison").expect("rule exists");
    let report = run(&pack_with(Vec::new()), rule.as_ref(), text);
    let mut out = text.to_owned();
    let mut applicabilities = Vec::new();
    for finding in report.findings.iter().rev() {
        let fix = finding.fix.as_ref().expect("every finding has a fix");
        applicabilities.push(fix.applicability);
        for edit in fix.edits.iter().rev() {
            out.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.replacement);
        }
    }
    applicabilities.reverse();
    (out, applicabilities)
}

#[test]
fn fixes_keep_the_meaning() {
    let cases = [
        ("_ = ok == true", "_ = ok", Applicability::Unsafe),
        ("_ = ok != true", "_ = !ok", Applicability::Unsafe),
        ("_ = !ok == false", "_ = ok", Applicability::Safe),
        ("_ = a < b == false", "_ = !(a < b)", Applicability::Safe),
        ("_ = (a || ok) == false", "_ = !(a || ok)", Applicability::Safe),
        ("_ = c && ok != false", "_ = c && ok", Applicability::Unsafe),
        ("_ = s.ok == false", "_ = !s.ok", Applicability::Unsafe),
    ];
    for (before, after, applicability) in cases {
        let wrap = |body: &str| format!("package p\n\nfunc f() {{\n\t{body}\n}}\n");
        assert_eq!(fixed(&wrap(before)), (wrap(after), vec![applicability]), "{before}");
    }
}
