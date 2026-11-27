mod common;

use common::example;

#[test]
fn identical_arguments() {
    example(
        "identical-arguments",
        r#"package p

import (
	"bytes"
	"reflect"
	"strings"
)

func f(a, b []byte, s, old string, x, y any) bool {
	copy(a, a) // want "`copy` is given `a` twice"
	s = strings.ReplaceAll(s, old, old) // want "`strings.ReplaceAll` is given `old` twice"
	if bytes.Equal(a, a) { // want "`bytes.Equal` is given `a` twice"
		return true
	}
	copy(a, b)
	s = strings.ReplaceAll(s, old, "new")
	return reflect.DeepEqual(x, y) || bytes.Equal(next(), next())
}

func next() []byte { return nil }
"#,
    );
}
