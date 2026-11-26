mod common;

use common::example;

#[test]
fn strings_index_gt_zero() {
    example(
        "strings-index-gt-zero",
        r#"package p

import (
	"bytes"
	"strings"
	str "strings"
)

func contains(s, sub string, b []byte) bool {
	if strings.Index(s, sub) > 0 { // want "this is false when `strings.Index` finds a match at index 0"
		return true
	}
	if 0 < str.IndexByte(s, ':') { // want "this is false when `str.IndexByte` finds a match at index 0"
		return true
	}
	if (bytes.IndexRune(b, 'x')) > 0 { // want "`bytes.IndexRune`"
		return true
	}
	if strings.Index(s, sub) >= 0 || strings.Index(s, sub) > 1 || strings.LastIndex(s, sub) > 0 {
		return true
	}
	if i := strings.Index(s, sub); i > 0 {
		return true
	}
	return strings.Count(s, sub) > 0
}
"#,
    );
}
