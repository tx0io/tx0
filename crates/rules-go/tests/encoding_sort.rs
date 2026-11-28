//! Rules about struct tags, sort functions and regular expressions.

mod common;

use common::example;

#[test]
fn tag_on_unexported_field() {
    example(
        "tag-on-unexported-field",
        r#"package p

type User struct {
	Name  string `json:"name"`
	email string `json:"email"` // want "`email` is unexported, so its `json` tag is never read"
	cache string `json:"-"`
	note  string `custom:"x"`
}
"#,
    );
}

#[test]
fn less_with_or_equal() {
    example(
        "less-with-or-equal",
        r#"package p

import "sort"

func order(s []int) {
	sort.Slice(s, func(i, j int) bool { return s[i] <= s[j] }) // want "`<=` and `>=` make equal elements sort before each other"
	sort.SliceStable(s, func(i, j int) bool { return s[i] < s[j] })
}
"#,
    );
}

#[test]
fn regexp_compiled_per_call() {
    example(
        "regexp-compiled-per-call",
        r#"package p

import "regexp"

var word = regexp.MustCompile(`^[a-z]+$`)

func valid(s string) bool {
	return regexp.MustCompile(`^[0-9]+$`).MatchString(s) || word.MatchString(s) // want "the pattern is compiled again on every call"
}

func dynamic(pattern, s string) bool {
	re, err := regexp.Compile(pattern)
	return err == nil && re.MatchString(s)
}
"#,
    );
}

#[test]
fn verb_in_errors_new() {
    example(
        "verb-in-errors-new",
        r#"package p

import "errors"

var errMissing = errors.New("user %s not found") // want "`%s` is printed as it is; `errors.New` does not format"

var errFull = errors.New("disk 100% full")

var errRate = errors.New("rate above 50%%")
"#,
    );
}

#[test]
fn swapped_prefix_arguments() {
    example(
        "swapped-prefix-arguments",
        r#"package p

import "strings"

func secure(url string) bool {
	if strings.HasPrefix("https://", url) { // want "the constant is passed as the string and the variable as the affix"
		return true
	}
	return strings.HasPrefix(url, "https://")
}
"#,
    );
}
