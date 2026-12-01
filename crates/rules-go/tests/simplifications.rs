//! Rules about code that says in many words what a shorter form says, or does more work
//! than needed.

mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn lowercase_comparison() {
    example(
        "lowercase-comparison",
        r#"package p

import "strings"

func same(a, b string) bool {
	if strings.ToLower(a) == strings.ToLower(b) { // want "both strings are copied in one case only to be compared"
		return true
	}
	return strings.EqualFold(a, b) || strings.ToLower(a) == b
}
"#,
    );
}

#[test]
fn range_over_rune_conversion() {
    example(
        "range-over-rune-conversion",
        r#"package p

func count(s string) (n int) {
	for _, r := range []rune(s) { // want "ranging over the string gives the same runes without the slice"
		if r == 'a' {
			n++
		}
	}
	for i, r := range []rune(s) {
		n += i + int(r)
	}
	return n
}
"#,
    );
}

#[test]
fn bytes_compare_for_equality() {
    example(
        "bytes-compare-for-equality",
        r#"package p

import "bytes"

func same(a, b []byte) bool {
	if bytes.Compare(a, b) != 0 { // want "only equality is tested; `bytes.Equal` says that"
		return false
	}
	return bytes.Compare(a, b) < 0
}
"#,
    );
    let text =
        "package p\n\nimport \"bytes\"\n\nfunc f(a, b []byte) bool { return bytes.Compare(a, b) == 0 }\n";
    let after = "package p\n\nimport \"bytes\"\n\nfunc f(a, b []byte) bool { return bytes.Equal(a, b) }\n";
    assert_eq!(fixed("bytes-compare-for-equality", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn replace_all_spelled_out() {
    example(
        "replace-all-spelled-out",
        r#"package p

import "strings"

func clean(s string) string {
	s = strings.Replace(s, "\t", " ", -1) // want "a count of -1 replaces every occurrence, as `ReplaceAll` does"
	return strings.Replace(s, "  ", " ", 1)
}
"#,
    );
    let text = "package p\n\nimport \"strings\"\n\nvar s = strings.Replace(\"a\", \"a\", \"b\", -1)\n";
    let after = "package p\n\nimport \"strings\"\n\nvar s = strings.ReplaceAll(\"a\", \"a\", \"b\")\n";
    assert_eq!(fixed("replace-all-spelled-out", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn address_dereferenced() {
    example(
        "address-dereferenced",
        r#"package p

func same(x int, p *int) (int, *int) {
	y := *&x // want "`*&x` cancels out"
	return y, &*p // want "`&*p` cancels out"
}
"#,
    );
}

#[test]
fn builtin_print() {
    example(
        "builtin-print",
        r#"package p

import "fmt"

func debug(n int) {
	println("got here", n) // want "`println` writes to standard error for debugging"
	fmt.Println("done")
}
"#,
    );
}

#[test]
fn sort_via_wrapper_type() {
    example(
        "sort-via-wrapper-type",
        r#"package p

import "sort"

func order(names []string, ids []int) {
	sort.Sort(sort.StringSlice(names)) // want "`sort.Strings` sorts the slice without the wrapper"
	sort.Sort(sort.Reverse(sort.IntSlice(ids)))
}
"#,
    );
}

#[test]
fn guarded_delete() {
    example(
        "guarded-delete",
        r#"package p

func drop(m map[string]int, k string) {
	if _, ok := m[k]; ok { // want "`delete` does nothing for a missing key; the lookup is not needed"
		delete(m, k)
	}
	if v, ok := m[k]; ok && v > 0 {
		delete(m, k)
	}
}
"#,
    );
}

#[test]
fn nil_check_before_len() {
    example(
        "nil-check-before-len",
        r#"package p

func any(s []int) bool {
	return s != nil && len(s) > 0 // want "`len(s)` is 0 for nil, so this check adds nothing"
}
"#,
    );
}

#[test]
fn manual_copy_loop() {
    example(
        "manual-copy-loop",
        r#"package p

func clone(src []int, dst []int, out []int) []int {
	for i := range src { // want "the loop copies element by element; `copy` does it in one call"
		dst[i] = src[i]
	}
	for _, x := range src { // want "the loop appends element by element; `append(dst, src...)` does it in one call"
		out = append(out, x)
	}
	for _, x := range src {
		out = append(out, x*2)
	}
	return out
}
"#,
    );
}

#[test]
fn manual_map_clear() {
    common::example_on(
        "manual-map-clear",
        "1.21",
        r#"package p

func reset(m map[string]int, other map[string]int) {
	for k := range m { // want "`clear(m)` empties the map in one call"
		delete(m, k)
	}
	for k := range m {
		delete(other, k)
	}
}
"#,
    );
    let text =
        "package p\n\nfunc reset(m map[string]int) {\n\tfor k := range m {\n\t\tdelete(m, k)\n\t}\n}\n";
    assert_eq!(common::count_on("manual-map-clear", Some("1.20"), text), 0);
    assert_eq!(common::count_on("manual-map-clear", None, text), 0);
}

#[test]
fn sprintf_without_arguments() {
    example(
        "sprintf-without-arguments",
        r#"package p

import "fmt"

var ready = fmt.Sprintf("ready") // want "the call returns the literal unchanged"

var percent = fmt.Sprintf("100%%")
"#,
    );
}

#[test]
fn string_concat_in_loop() {
    example(
        "string-concat-in-loop",
        r#"package p

func join(lines []string) string {
	out := ""
	for _, line := range lines {
		out += line + "\n" // want "`out` is copied on every iteration"
	}
	for range lines {
		part := ""
		part += "x"
		_ = part
	}
	return out
}
"#,
    );
}

#[test]
fn escaped_regexp_literal() {
    example(
        "escaped-regexp-literal",
        r#"package p

import "regexp"

var version = regexp.MustCompile("\\d+\\.\\d+") // want "the pattern doubles its backslashes; a raw string holds it as it is"

var raw = regexp.MustCompile(`\d+`)
"#,
    );
}

#[test]
fn bool_return_if() {
    example(
        "bool-return-if",
        r#"package p

func positive(n int) bool {
	if n > 0 { // want "this returns the condition, which can be returned directly"
		return true
	}
	return false
}

func odd(n int) bool {
	if n%2 == 0 { // want "this returns the negated condition, which can be returned directly"
		return false
	}
	return true
}
"#,
    );
}
