mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn replace_count_zero() {
    example(
        "replace-count-zero",
        r#"package p

import (
	"bytes"
	"strings"
)

func f(s string, b []byte, n int) (string, []byte) {
	s = strings.Replace(s, "a", "b", 0) // want "`strings.Replace` with a count of 0 replaces nothing"
	b = bytes.Replace(b, []byte("a"), nil, 0) // want "`bytes.Replace` with a count of 0 replaces nothing"
	s = strings.Replace(s, "a", "b", -1)
	s = strings.Replace(s, "a", "b", 1)
	s = strings.Replace(s, "a", "b", n)
	s = strings.ReplaceAll(s, "a", "b")
	return s, b
}

func g(s string) string {
	strings := replacer{}
	return strings.Replace(s, "a", "b", 0)
}

type replacer struct{}

func (replacer) Replace(s, a, b string, n int) string { return s }
"#,
    );
}

#[test]
fn fixes_replace_every_match() {
    let text = "package p\n\nimport \"strings\"\n\nvar s = strings.Replace(\"aa\", \"a\", \"b\", 0)\n";
    let after = "package p\n\nimport \"strings\"\n\nvar s = strings.Replace(\"aa\", \"a\", \"b\", -1)\n";
    assert_eq!(fixed("replace-count-zero", text), (after.to_owned(), vec![Applicability::Unsafe]));
}
