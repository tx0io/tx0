mod common;

use common::example;

#[test]
fn single_case_select() {
    example(
        "single-case-select",
        r#"package p

func f(ch chan int, done chan struct{}) int {
	select { case v := <-ch: return v } // want "this `select` has one case, so it is a plain send or receive"
	select {
	case v := <-ch:
		return v
	case <-done:
		return 0
	}
}
"#,
    );
}
