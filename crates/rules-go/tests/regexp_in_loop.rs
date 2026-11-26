mod common;

use common::example;

#[test]
fn regexp_in_loop() {
    example(
        "regexp-in-loop",
        r#"package p

import (
	"regexp"
	re "regexp"
)

const word = `\w+`

var once = regexp.MustCompile(word)

func match(lines, patterns []string) int {
	n := 0
	for _, line := range lines {
		if regexp.MustCompile(`^\d+$`).MatchString(line) { // want "`regexp.MustCompile` compiles the same pattern on every iteration"
			n++
		}
		r, err := re.Compile("^" + word + "$") // want "`re.Compile` compiles the same pattern on every iteration"
		if err == nil && r.MatchString(line) {
			n++
		}
		for i := 0; i < 2; i++ {
			_ = regexp.MustCompilePOSIX("a|b") // want "`regexp.MustCompilePOSIX` compiles the same pattern"
		}
		check := func() bool { return regexp.MustCompile("x").MatchString(line) }
		_ = check
	}
	for _, p := range patterns {
		_ = regexp.MustCompile(p)
	}
	for _, m := range regexp.MustCompile("y").FindAllString(lines[0], -1) {
		_ = m
	}
	return n + len(once.String())
}
"#,
    );
}
