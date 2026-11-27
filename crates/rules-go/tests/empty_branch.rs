mod common;

use common::example;

#[test]
fn empty_branch() {
    example(
        "empty-branch",
        r#"package p

func f(ok bool, err error) int {
	if ok {} else { // want "the branch of this `if` is empty"
		return 1
	}
	if ok {
		return 2
	} else {} // want "this `else` is empty"
	if err != nil {}
	if ok {
		// Nothing to do: already done by the caller.
	}
	return 0
}
"#,
    );
}
