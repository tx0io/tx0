mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn split_count_zero() {
    example(
        "split-count-zero",
        r#"package p

import (
	"bytes"
	"strings"
)

func f(s string, b []byte, n int) ([]string, [][]byte) {
	parts := strings.SplitN(s, ",", 0) // want "`strings.SplitN` with a count of 0 returns nil"
	chunks := bytes.SplitAfterN(b, []byte(","), 0) // want "`bytes.SplitAfterN` with a count of 0 returns nil"
	parts = strings.SplitN(s, ",", 2)
	parts = strings.SplitN(s, ",", n)
	parts = strings.SplitN(s, ",", -1)
	return parts, chunks
}
"#,
    );
}

#[test]
fn fixes_return_every_part() {
    let text = "package p\n\nimport \"strings\"\n\nvar s = strings.SplitN(\"a,b\", \",\", 0)\n";
    let after = "package p\n\nimport \"strings\"\n\nvar s = strings.SplitN(\"a,b\", \",\", -1)\n";
    assert_eq!(fixed("split-count-zero", text), (after.to_owned(), vec![Applicability::Unsafe]));
}
