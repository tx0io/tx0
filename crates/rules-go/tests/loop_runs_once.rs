mod common;

use common::example;

#[test]
fn loop_runs_once() {
    example(
        "loop-runs-once",
        r#"package p

func first(xs []int, n int) int {
	for i := 0; i < n; i++ {
		if xs[i] > 0 {
			xs[i]--
		}
		return xs[i] // want "the loop always leaves here, so it runs at most once"
	}
	for i := 0; i < n; i++ {
		if xs[i] < 0 {
			continue
		}
		return i
	}
	for k := range xs {
		return k
	}
	for {
		return 0
	}
}
"#,
    );
}
