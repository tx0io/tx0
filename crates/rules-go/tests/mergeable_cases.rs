mod common;

use common::example;
use tx0_go_rules::{pack_with, rules};
use tx0_rule::testing::run;

#[test]
fn mergeable_cases() {
    example(
        "mergeable-cases",
        r#"package p

func f(n int, v any) int {
	switch n {
	case 1:
		return g(n)
	case 2, 3: // want "this case has the same body as the one before it"
		return g(n)
	case 4: // want "same body"
		return g(n)
	case 5:
		return 0
	default:
		return 0
	}
	switch {
	case n < 0:
		n = 0
	case n > 9:
		n = 1
	case n > 99:
	case n > 999:
	}
	switch n {
	case 1:
		n++
		fallthrough
	case 2:
		n++
		fallthrough
	case 3:
	}
	switch v.(type) {
	case int:
		return 1
	case string:
		return 1
	}
	return n
}

func g(n int) int { return n }
"#,
    );
}

#[test]
fn the_fix_merges_the_cases_unless_it_would_remove_comments() {
    let before = "package p

func f(n int) {
	switch n {
	case 1:
		n++
	case 2:
		n++
	case 3:
		n-- // three
	case 4:
		n--
	}
}
";
    let after = "package p

func f(n int) {
	switch n {
	case 1, 2:
		n++
	case 3:
		n-- // three
	case 4:
		n--
	}
}
";
    let rule = rules().into_iter().find(|r| r.info().id == "tx0/go:mergeable-cases").expect("rule exists");
    let report = run(&pack_with(Vec::new()), rule.as_ref(), before);
    let mut text = before.to_owned();
    for finding in report.findings.iter().rev() {
        let Some(fix) = &finding.fix else { continue };
        for edit in fix.edits.iter().rev() {
            text.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.replacement);
        }
    }
    assert_eq!(report.findings.len(), 2);
    assert_eq!(text, after);
}
