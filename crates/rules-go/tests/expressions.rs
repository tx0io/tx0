mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn nan_comparison() {
    example(
        "nan-comparison",
        r#"package p

import "math"

func f(x float64) bool {
	if x == math.NaN() { // want "a comparison with NaN is always false"
		return true
	}
	if math.NaN() != x { // want "a comparison with NaN is always true"
		return false
	}
	return math.IsNaN(x) || x == math.Inf(1)
}
"#,
    );
}

#[test]
fn double_negation() {
    example(
        "double-negation",
        r#"package p

func f(ok bool) bool {
	a := !!ok // want "`!!` negates the value twice"
	b := !ok
	return !!!a || b // want "`!!` negates the value twice"
}
"#,
    );
    let text = "package p\n\nfunc f(ok bool) bool { return !!ok }\n";
    let after = "package p\n\nfunc f(ok bool) bool { return ok }\n";
    assert_eq!(fixed("double-negation", text), (after.to_owned(), vec![Applicability::Safe]));
}

#[test]
fn address_compared_with_nil() {
    example(
        "address-compared-with-nil",
        r#"package p

type config struct{ name string }

func f(c config, p *config) bool {
	if &c != nil { // want "`&c` is never nil, so this comparison is always true"
		return true
	}
	if nil == (&config{}) { // want "`&config{}` is never nil, so this comparison is always false"
		return false
	}
	return p != nil
}
"#,
    );
}

#[test]
fn negative_zero_literal() {
    example(
        "negative-zero-literal",
        r#"package p

func f() (float64, float64, float64) {
	a := -0.0 // want "a constant zero has no sign"
	b := -0.5
	c := -0e3 // want "a constant zero has no sign"
	return a, b, c - 0
}
"#,
    );
}

#[test]
fn modulo_one() {
    example(
        "modulo-one",
        r#"package p

func f(i int) bool {
	j := i % 2
	j %= 1 // want "the remainder of a division by 1 is always 0"
	return i%1 == 0 || j == 0 // want "the remainder of a division by 1 is always 0"
}
"#,
    );
}

#[test]
fn index_at_length() {
    example(
        "index-at-length",
        r#"package p

func f(s []int, m map[int]string, t string) (int, string, byte) {
	a := s[len(s)] // want "`s[len(s)]` is always out of range and panics"
	b := m[len(m)]
	c := t[len(t)] // want "`t[len(t)]` is always out of range and panics"
	u := make([]int, 3)
	u[len(u)] = 1 // want "`u[len(u)]` is always out of range and panics"
	return a + s[len(s)-1], b, c
}
"#,
    );
}

#[test]
fn always_true_inequality() {
    example(
        "always-true-inequality",
        r#"package p

func f(s string, n int) bool {
	if s != "a" || s != "b" { // want "`s` always differs from one of the two constants"
		return true
	}
	if n != 1 || s == "c" || n != 2 { // want "`n` always differs from one of the two constants"
		return true
	}
	return s != "a" && s != "b" || n != 1 || n != 1
}
"#,
    );
}

#[test]
fn impossible_conjunction() {
    example(
        "impossible-conjunction",
        r#"package p

func f(n int, x float64, s string) bool {
	if n > 10 && n < 5 { // want "no value of `n` meets both comparisons"
		return true
	}
	if s == "a" && s == "b" { // want "no value of `s` meets both comparisons"
		return true
	}
	if n >= 3 && 3 >= n {
		return true
	}
	if 7 < n && n <= 7 { // want "no value of `n` meets both comparisons"
		return true
	}
	return x > 1 && x < 2 || n > 0 && n < 10
}
"#,
    );
}

#[test]
fn string_of_int() {
    example(
        "string-of-int",
        r#"package p

func f(n int, b byte, r rune, u uint64) []string {
	var m int16 = 3
	return []string{
		string(n), // want "`string(n)` makes the character with code point `n`"
		string(b),
		string(r),
		string(u), // want "`string(u)` makes the character with code point `u`"
		string(m), // want "`string(m)` makes the character with code point `m`"
		string(rune(n)),
	}
}
"#,
    );
}

#[test]
fn loop_condition_unchanged() {
    example(
        "loop-condition-unchanged",
        r#"package p

func f(items []int) int {
	sum := 0
	for i := 0; i < len(items); { // want "nothing in the loop changes `i < len(items)`"
		sum += items[i]
	}
	for j := 0; j < len(items); {
		sum += items[j]
		j++
	}
	k := 0
	for k < 10 {
		k += 2
	}
	for n := 0; n < 3; {
		if sum > 3 {
			break
		}
	}
	for m := 0; m < 4; { // want "nothing in the loop changes `m < 4`"
		print(m)
	}
	return sum
}

func g(done *bool) {
	for i := 0; i < 1; {
		if *done {
			return
		}
	}
}
"#,
    );
}

#[test]
fn shadowed_assertion_else() {
    example(
        "shadowed-assertion-else",
        r#"package p

import "fmt"

func f(v any) string {
	if v, ok := v.(fmt.Stringer); ok {
		return v.String()
	} else {
		return fmt.Sprint(v) // want "`v` here is the zero value of the failed assertion"
	}
}

func g(v any) string {
	if s, ok := v.(fmt.Stringer); ok {
		return s.String()
	} else {
		return fmt.Sprint(v)
	}
}
"#,
    );
}
