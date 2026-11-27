mod common;

use common::example;

#[test]
fn append_nothing() {
    example(
        "append-nothing",
        r#"package p

func f(s []int, t []int) []int {
	s = append(s) // want "`append` with nothing to append returns the slice unchanged"
	s = append(s, 1)
	s = append(s, t...)
	return append([]int(nil), s...)
}
"#,
    );
}
