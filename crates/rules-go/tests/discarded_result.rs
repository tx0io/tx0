mod common;

use common::example;

#[test]
fn discarded_result() {
    example(
        "discarded-result",
        r#"package p

import (
	"fmt"
	"path/filepath"
	"strings"
)

func f(s string, n int) string {
	strings.TrimSpace(s) // want "the result of `strings.TrimSpace` is not used"
	fmt.Sprintf("%d", n) // want "the result of `fmt.Sprintf` is not used"
	filepath.Join(s, "x") // want "the result of `filepath.Join` is not used"
	filepath.Walk(s, nil)
	fmt.Println(s)
	s = strings.TrimSpace(s)
	_ = strings.ToUpper(s)
	defer strings.ToLower(s)
	return s
}

func g(s string) {
	strings := local{}
	strings.TrimSpace(s)
}

type local struct{}

func (local) TrimSpace(string) string { return "" }
"#,
    );
}
