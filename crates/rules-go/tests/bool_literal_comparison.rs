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

// A call result, a field and a dereference may be an interface: no finding without the
// type, since `if v {` does not compile for an `any` (gitea routers/web/web.go).
type keyAllowBasic struct{}

func g[T comparable](t *tree, flag *bool, w T, any2 interface{ M() }, ctx *Context) {
	if t.find("/pages*") != false {
	}
	if t.tsr != true {
	}
	if *flag != true {
	}
	if any2 == true {
	}
	if w == true {
	}
	allowBasic := ctx.GetContextValue(keyAllowBasic{}) == true
	_ = allowBasic
}
"#,
    );
}

#[test]
fn fixes_keep_the_meaning() {
    let cases = [
        ("_ = ok == true", "_ = ok", Applicability::Safe),
        ("_ = ok != true", "_ = !ok", Applicability::Safe),
        ("_ = !ok == false", "_ = ok", Applicability::Safe),
        ("_ = a < b == false", "_ = !(a < b)", Applicability::Safe),
        ("_ = (c || ok) == false", "_ = !(c || ok)", Applicability::Safe),
        ("_ = c && ok != false", "_ = c && ok", Applicability::Safe),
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
fn values_of_unknown_type_get_no_finding() {
    example("bool-literal-comparison", "package p\n\nfunc f(t *T) {\n\t_ = t.ok == true\n}\n");
}
