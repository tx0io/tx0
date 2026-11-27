mod common;

use common::example;

#[test]
fn trim_cutset_repeats() {
    example(
        "trim-cutset-repeats",
        r#"package p

import "strings"

const scheme = "https://"

func f(s string) []string {
	return []string{
		strings.TrimLeft(s, "http://"), // want "the set of characters for `strings.TrimLeft` names `t` twice"
		strings.TrimRight(s, ".pb.go"), // want "the set of characters for `strings.TrimRight` names `.` twice"
		strings.Trim(s, scheme), // want "the set of characters for `strings.Trim` names `t` twice"
		strings.TrimLeft(s, " \t"),
		strings.TrimRight(s, "\r\n"),
		strings.TrimPrefix(s, "http://"),
		strings.Trim(s, s+s),
	}
}
"#,
    );
}
