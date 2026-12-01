mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn long_case_clause() {
    let body = "\t\tx++\n".repeat(31);
    let text = format!(
        "package p\n\nfunc f(k, x int) int {{\n\tswitch k {{\n\tcase 1: // want \"this case has 31 lines of code, more than 30\"\n{body}\tcase 2:\n\t\tx--\n\t}}\n\treturn x\n}}\n"
    );
    example("long-case-clause", &text);
}

#[test]
fn semicolon_joined_statements() {
    example(
        "semicolon-joined-statements",
        r#"package p

func f() int {
	x := 1; y := 2 // want "this statement shares its line with the one before"
	for i := 0; i < 3; i++ {
		x += i
	}
	return x + y
}
"#,
    );
}

#[test]
fn else_if_without_else() {
    example(
        "else-if-without-else",
        r#"package p

func f(n int) string {
	if n < 0 {
		return "negative"
	} else if n == 0 { // want "this if-else-if chain has no final `else`"
		return "zero"
	}
	if n > 10 {
		return "big"
	} else if n > 5 {
		return "medium"
	} else {
		return "small"
	}
}
"#,
    );
}

#[test]
fn switch_without_default() {
    example(
        "switch-without-default",
        r#"package p

func f(n int, v any) int {
	switch n { // want "this switch has no `default` case"
	case 1:
		return 1
	}
	switch v.(type) { // want "this switch has no `default` case"
	case int:
		return 2
	}
	switch {
	case n > 3:
		return 3
	default:
		return 4
	}
}
"#,
    );
}

#[test]
fn empty_comment() {
    example(
        "empty-comment",
        r#"package p

/* */ // want "this comment is empty"
func f() {}

/* used */
func g() {}

//
func h() {}
"#,
    );
}

#[test]
fn scattered_imports() {
    example(
        "scattered-imports",
        r#"package p

import "fmt"

import "os" // want "the imports are split over several declarations"

func f() { fmt.Fprintln(os.Stdout) }
"#,
    );
}

#[test]
fn undocumented_blank_import() {
    // A `// want` comment would document the import, so the findings are compared directly.
    let text = r#"package db

import (
	"database/sql"

	_ "github.com/lib/pq"

	// Registers the SQLite driver.
	_ "modernc.org/sqlite"
	_ "github.com/mattn/go-sqlite3" // registers the cgo driver
	_ "embed"
)

var _ = sql.Open
"#;
    let pack = tx0_go_rules::pack_with(Vec::new());
    let rule = tx0_go_rules::rules()
        .into_iter()
        .find(|r| r.info().id == "tx0/go:undocumented-blank-import")
        .expect("rule exists");
    let messages: Vec<String> =
        tx0_rule::testing::run(&pack, rule.as_ref(), text).findings.into_iter().map(|f| f.message).collect();
    assert_eq!(
        messages,
        ["\"github.com/lib/pq\" is imported for its side effects without a comment that says why"]
    );
    let main = text.replace("package db", "package main");
    assert!(tx0_rule::testing::run(&pack, rule.as_ref(), &main).findings.is_empty());
}

#[test]
fn if_init_only_in_condition() {
    example(
        "if-init-only-in-condition",
        r#"package p

func f(items []int, m map[string]int) int {
	if n := len(items); n > 10 { // want "`n` is used only in the condition"
		return 1
	}
	if v, ok := m["a"]; ok {
		return v
	}
	if n := len(items); n > 3 {
		return n
	}
	if err := check(); err != nil {
		return 0
	}
	return 2
}

func check() error { return nil }
"#,
    );
}

#[test]
fn single_method_interface_name() {
    example(
        "single-method-interface-name",
        r#"package p

type Validation interface { // want "`Validation` has the single method `Validate`"
	Validate() error
}

type Validator interface {
	Validate() error
}

type Closer interface {
	Close() error
}

type Store interface {
	Get(string) string
	Put(string, string)
}

type small interface {
	run()
}
"#,
    );
}

#[test]
fn nested_anonymous_struct() {
    example(
        "nested-anonymous-struct",
        r#"package p

type Config struct {
	Spec struct {
		Limits struct { // want "this anonymous struct is nested inside two others"
			CPU string
		}
		Name string
	}
}

var table = []struct {
	name string
	want struct{ ok bool }
}{}
"#,
    );
}

#[test]
fn missing_license_header() {
    example(
        "missing-license-header",
        "// Package p does things.\npackage p // want \"this file has no copyright or license notice\"\n\nfunc f() {}\n",
    );
    example("missing-license-header", "// Copyright 2026 The Authors.\n\npackage p\n\nfunc f() {}\n");
    example("missing-license-header", "// SPDX-License-Identifier: MIT\n\npackage p\n\nfunc f() {}\n");
}

#[test]
fn nesting_weighted_complexity() {
    example(
        "nesting-weighted-complexity",
        r#"package p

func tangled(xs [][]int, ok bool) int { // want "`tangled` has a nesting-weighted complexity of 16, more than 15"
	total := 0
	for _, row := range xs {
		for _, x := range row {
			if x > 0 && ok || x < -5 {
				if x%2 == 0 || x > 10 && ok {
					total += x
				} else if x < 0 {
					total -= x
				} else {
					total++
				}
			}
		}
	}
	return total
}

func flat(n int) int {
	switch n {
	case 1:
		return 1
	case 2:
		return 2
	}
	if n > 3 {
		return 3
	}
	return 0
}
"#,
    );
}

#[test]
fn print_of_sprintf() {
    example(
        "print-of-sprintf",
        r#"package p

import (
	"fmt"
	"os"
)

func f(n int) {
	fmt.Print(fmt.Sprintf("%d items", n)) // want "`fmt.Print` prints a string that `fmt.Sprintf` just formatted"
	fmt.Println(fmt.Sprintf("%d items", n)) // want "`fmt.Println` prints a string"
	fmt.Fprint(os.Stderr, fmt.Sprintf("%d", n)) // want "`fmt.Fprint` prints a string"
	fmt.Printf("%d items\n", n)
}
"#,
    );
    let text = "package p\n\nimport \"fmt\"\n\nfunc f(n int) { fmt.Print(fmt.Sprintf(\"%d\", n)) }\n";
    let after = "package p\n\nimport \"fmt\"\n\nfunc f(n int) { fmt.Printf(\"%d\", n) }\n";
    assert_eq!(fixed("print-of-sprintf", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn buffer_conversion() {
    example(
        "buffer-conversion",
        r#"package p

import (
	"bytes"
	"math/big"
)

func f(n *big.Int) (string, []byte, string) {
	var buf bytes.Buffer
	buf.WriteString("x")
	s := string(buf.Bytes()) // want "`string(buf.Bytes())` copies the content again; `buf.String()` returns it directly"
	b := []byte(buf.String()) // want "`[]byte(buf.String())` copies the content again; `buf.Bytes()` returns it directly"
	return s, b, string(n.Bytes())
}
"#,
    );
    let text =
        "package p\n\nimport \"bytes\"\n\nfunc f(buf *bytes.Buffer) string { return string(buf.Bytes()) }\n";
    let after = "package p\n\nimport \"bytes\"\n\nfunc f(buf *bytes.Buffer) string { return buf.String() }\n";
    assert_eq!(fixed("buffer-conversion", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn redundant_make_capacity() {
    example(
        "redundant-make-capacity",
        r#"package p

func f(n int) ([]int, chan int, []int) {
	a := make([]int, n, n) // want "the capacity is the length by default"
	c := make(chan int, 0) // want "a channel is unbuffered without a size of 0"
	b := make([]int, 0, n)
	return a, c, b
}
"#,
    );
    let text = "package p\n\nvar s = make([]int, 4, 4)\n";
    let after = "package p\n\nvar s = make([]int, 4)\n";
    assert_eq!(fixed("redundant-make-capacity", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn slice_to_length() {
    example(
        "slice-to-length",
        r#"package p

func f(s []int, i int) ([]int, []int) {
	return s[i:len(s)], s[:len(s)-1] // want "the upper bound is the length, which is the default"
}

func g(s, t []int) []int {
	return s[:len(t)]
}
"#,
    );
    let text = "package p\n\nfunc f(s []int) []int { return s[1:len(s)] }\n";
    let after = "package p\n\nfunc f(s []int) []int { return s[1:] }\n";
    assert_eq!(fixed("slice-to-length", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn for_true() {
    example(
        "for-true",
        r#"package p

func f(c chan int) {
	for true { // want "`for true` loops just like `for` without a condition"
		<-c
	}
}
"#,
    );
    let text = "package p\n\nfunc f() {\n\tfor true {\n\t}\n}\n";
    let after = "package p\n\nfunc f() {\n\tfor {\n\t}\n}\n";
    assert_eq!(fixed("for-true", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn yoda_condition() {
    example(
        "yoda-condition",
        r#"package p

func f(err error, role string) bool {
	if nil != err { // want "the constant `nil` comes before the value it is compared with"
		return false
	}
	return "admin" == role || role == "root" // want "comes before the value it is compared with"
}
"#,
    );
    let text = "package p\n\nfunc f(n int) bool { return 3 == n }\n";
    let after = "package p\n\nfunc f(n int) bool { return n == 3 }\n";
    assert_eq!(fixed("yoda-condition", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn http_status_literal() {
    example(
        "http-status-literal",
        r#"package p

import "net/http"

func handle(w http.ResponseWriter, r *http.Request) {
	w.WriteHeader(404) // want "the status 404 has the name `http.StatusNotFound`"
	http.Error(w, "bad", 400) // want "the status 400 has the name `http.StatusBadRequest`"
	w.WriteHeader(http.StatusOK)
	w.WriteHeader(299)
}
"#,
    );
    let text = "package p\n\nimport \"net/http\"\n\nfunc f(w http.ResponseWriter) { w.WriteHeader(500) }\n";
    let after = "package p\n\nimport \"net/http\"\n\nfunc f(w http.ResponseWriter) { w.WriteHeader(http.StatusInternalServerError) }\n";
    assert_eq!(fixed("http-status-literal", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn request_chosen_member() {
    example(
        "request-chosen-member",
        r#"package p

import (
	"net/http"
	"reflect"
)

type api struct{}

func handle(w http.ResponseWriter, r *http.Request) {
	action := r.FormValue("action")
	reflect.ValueOf(api{}).MethodByName(action).Call(nil) // want "`MethodByName` is given a name taken from the request"
	reflect.ValueOf(api{}).MethodByName("List").Call(nil)
}
"#,
    );
}
