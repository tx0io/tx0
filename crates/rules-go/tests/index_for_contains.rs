mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn index_for_contains() {
    example(
        "index-for-contains",
        r#"package p

import "strings"

func f(s, sub string) bool {
	if strings.Index(s, sub) != -1 { // want "this can be written as `strings.Contains(s, sub)`"
		return true
	}
	if strings.IndexRune(s, 'x') < 0 { // want "this can be written as `!strings.ContainsRune(s, 'x')`"
		return false
	}
	return strings.Index(s, sub) > 2
}
"#,
    );
}

#[test]
fn fixes_call_contains() {
    let wrap =
        |e: &str| format!("package p\n\nimport \"strings\"\n\nfunc f(s string) bool {{ return {e} }}\n");
    assert_eq!(
        fixed("index-for-contains", &wrap("strings.Index(s, \"a\") == -1")),
        (wrap("!strings.Contains(s, \"a\")"), vec![Applicability::Unsafe])
    );
}

#[test]
fn index_byte_for_contains_rune() {
    example(
        "index-for-contains",
        r#"package p

import (
	"bytes"
	"strings"
)

func f(s string, b []byte, c byte) bool {
	if strings.IndexByte(s, 0x5f) >= 0 { // want "this can be written as `strings.ContainsRune(s, 0x5f)`"
		return true
	}
	if bytes.IndexByte(b, '/') == -1 { // want "this can be written as `!bytes.ContainsRune(b, '/')`"
		return false
	}
	if strings.IndexByte(s, 0xff) >= 0 {
		return true
	}
	return strings.IndexByte(s, c) >= 0
}
"#,
    );
    let wrap =
        |e: &str| format!("package p\n\nimport \"strings\"\n\nfunc f(s string) bool {{ return {e} }}\n");
    assert_eq!(
        fixed("index-for-contains", &wrap("strings.IndexByte(s, '_') != -1")),
        (wrap("strings.ContainsRune(s, '_')"), vec![Applicability::Unsafe])
    );
}
