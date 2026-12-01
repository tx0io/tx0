mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn compare_for_equality() {
    example(
        "compare-for-equality",
        r#"package p

import (
	"bytes"
	"strings"
)

func f(a, b string, x, y []byte) bool {
	if strings.Compare(a, b) == 0 { // want "this can be written as `a == b`"
		return true
	}
	return bytes.Compare(x, y) != 0 || strings.Compare(a, b) < 0 // want "this can be written as `!bytes.Equal(x, y)`"
}
"#,
    );
}

#[test]
fn fixes_test_equality_directly() {
    let wrap =
        |e: &str| format!("package p\n\nimport \"bytes\"\n\nfunc f(x, y []byte) bool {{ return {e} }}\n");
    assert_eq!(
        fixed("compare-for-equality", &wrap("bytes.Compare(x, y) == 0")),
        (wrap("bytes.Equal(x, y)"), vec![Applicability::Unsafe])
    );
}
