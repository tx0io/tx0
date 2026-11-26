use tx0_go_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists")
}

fn example(name: &str, text: &str) {
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, VARIANTS);
}

/// Changes that keep the meaning of Go code and must keep every finding and its identity.
const VARIANTS: &[Variant] = &[
    ("declarations before", |t| t.replacen("\nfunc ", "\nvar unrelated = 1\n\nfunc ", 1)),
    ("spaces around operators", |t| {
        t.replace(" = ", "  =  ").replace(" && ", "  &&  ").replace(" - ", "  -  ")
    }),
    ("comment lines", |t| t.replace("\n\t", "\n\t// note\n\t")),
    ("blank lines", |t| t.replace("\n\t", "\n\n\t")),
];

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

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"package p

import "math/rand"

func g(a, b bool, x, y float64, n int) {
	if a && a { // want "both operands of `&&` are `a`"
	}
	if a || (a) { // want "both operands of `||` are `a`"
	}
	if x != x {
	}
	if x == x {
	}
	_ = x - x // want "both operands of `-` are `x`"
	_ = n % n // want "both operands of `%` are `n`"
	_ = rand.Int() - rand.Int()
	_ = x - y
	_ = n + n
	_ = n | n
	if x < x { // want "both operands of `<` are `x`"
	}
	_ = b
}
"#,
    );
}

#[test]
fn unreachable_code() {
    example(
        "unreachable-code",
        r#"package p

func h(n int) int {
	if n > 0 {
		return 1
		n++ // want "never reached"
	}
	for {
		break
		n-- // want "never reached"
		n--
	}
	switch n {
	case 1:
		panic("one")
		n = 2 // want "never reached"
	case 2:
		fallthrough
	default:
		n = 3
	}
	goto end
	n = 4 // want "never reached"
end:
	return n
}
"#,
    );
}

#[test]
fn every_rule_has_an_id_in_the_go_package_and_a_summary() {
    for rule in rules() {
        let info = rule.info();
        assert!(info.id.starts_with("tx0/go:"), "{}", info.id);
        assert!(!info.summary.is_empty(), "{}", info.id);
        assert!(info.version > 0, "{}", info.id);
    }
}
