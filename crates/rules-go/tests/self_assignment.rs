mod common;

use common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"package p

type S struct{ name string }

func (s *S) set(name string) {
	name = name // want "`name` is assigned to itself"
	s.name = s.name // want "`s.name` is assigned to itself"
	s.name = name
	a, b := 1, 2
	a, b = b, a
	a, b = a, 3 // want "`a` is assigned to itself"
	_ = _
	x := []int{}
	x[f()] = x[f()]
	x = append(x, 1)
	y := 0
	y += y
	_, _, _ = a, b, y
}

func f() int { return 0 }
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn self_assignment_fixes() {
    let text = "package p\n\nfunc total(xs []int) int {\n\ttotal := 0\n\tfor _, x := range xs {\n\t\ttotal += x\n\t}\n\ttotal = total // keep\n\treturn total\n}\n";
    let (out, applicabilities) = fixes::fixed("self-assignment", text);
    assert_eq!(applicabilities, [Applicability::Safe]);
    assert_eq!(
        out,
        "package p\n\nfunc total(xs []int) int {\n\ttotal := 0\n\tfor _, x := range xs {\n\t\ttotal += x\n\t}\n\t// keep\n\treturn total\n}\n"
    );

    // Without the assignment, `n` would be declared and not used.
    let text = "package p\n\nfunc f() {\n\tn := 1\n\tn = n\n}\n";
    let (out, applicabilities) = fixes::fixed("self-assignment", text);
    assert_eq!(applicabilities, [Applicability::Unsafe]);
    assert_eq!(out, "package p\n\nfunc f() {\n\tn := 1\n}\n");

    let text = "package p\n\nfunc g(a, b int) int {\n\ta, b = a, b\n\treturn a + b\n}\n";
    let (out, applicabilities) = fixes::fixed("self-assignment", text);
    assert_eq!(applicabilities, [Applicability::Safe]);
    assert_eq!(out, "package p\n\nfunc g(a, b int) int {\n\treturn a + b\n}\n");
}

#[test]
fn self_assignment_without_fix() {
    use tx0_go_rules::{pack_with, rules};
    let rule = rules().into_iter().find(|r| r.info().id == "tx0/go:self-assignment").expect("rule exists");
    let text = "package p\n\ntype S struct{ n int }\n\nfunc h(s *S, a, b int) int {\n\ts.n = s.n\n\ta, b = a, 3\n\tif a = a; a > 0 {\n\t}\n\tb = b; a++\n\treturn a + b\n}\n";
    let report = tx0_rule::testing::run(&pack_with(Vec::new()), rule.as_ref(), text);
    assert_eq!(report.findings.len(), 4, "{:?}", report.findings);
    assert!(report.findings.iter().all(|f| f.fix.is_none()), "{:?}", report.findings);
}
