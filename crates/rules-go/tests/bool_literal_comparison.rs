mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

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
	if v == true {
	}
	opts := map[string]interface{}{}
	if x, found := opts["x"]; found == true { // want "the comparison with `true` can be left out"
		if x == true {
		}
	}
	done := n > 3
	if done == false { // want "the comparison with `false` can be written as a negation"
	}
	y := opts["y"]
	if y == true {
	}
	return ok
}

type tree struct{ tsr bool }

func (t *tree) find(p string) bool { return p == "" }

// the tester's cases: a call result, a field and a dereference are bools in real code
func g[T comparable](t *tree, flag *bool, w T, any2 interface{ M() }) {
	if t.find("/pages*") != false { // want "the comparison with `false` can be left out"
	}
	if t.tsr != true { // want "the comparison with `true` can be written as a negation"
	}
	if *flag != true { // want "the comparison with `true` can be written as a negation"
	}
	if any2 == true {
	}
	if w == true {
	}
}
"#,
    );
}

#[test]
fn fixes_keep_the_meaning() {
    let cases = [
        ("_ = ok == true", "_ = ok", Applicability::Unsafe),
        ("_ = ok != true", "_ = !ok", Applicability::Unsafe),
        ("_ = !ok == false", "_ = ok", Applicability::Unsafe),
        ("_ = a < b == false", "_ = !(a < b)", Applicability::Unsafe),
        ("_ = (c || ok) == false", "_ = !(c || ok)", Applicability::Unsafe),
        ("_ = c && ok != false", "_ = c && ok", Applicability::Unsafe),
    ];
    for (before, after, applicability) in cases {
        let wrap = |body: &str| format!("package p\n\nfunc f(ok, c bool, a, b int) {{\n\t{body}\n}}\n");
        assert_eq!(
            fixed("bool-literal-comparison", &wrap(before)),
            (wrap(after), vec![applicability]),
            "{before}"
        );
    }
}

#[test]
fn fixes_of_values_of_unknown_type_are_unsafe() {
    let wrap = |body: &str| format!("package p\n\nfunc f(t *T) {{\n\t{body}\n}}\n");
    assert_eq!(
        fixed("bool-literal-comparison", &wrap("_ = t.ok == true")),
        (wrap("_ = t.ok"), vec![Applicability::Unsafe])
    );
}
