mod common;

use common::example;

#[test]
fn too_many_returns() {
    example(
        "too-many-returns",
        r"package p

func f(x int) int {
	if x > 0 {
		return 1
	}
	return 0
}
",
    );
}

#[test]
fn reports_functions_over_the_maximum() {
    let body =
        (0..9).map(|i| format!("\tif x == {i} {{\n\t\treturn {i}\n\t}}\n")).collect::<Vec<_>>().concat();
    let text = format!(
        "package p\n\nfunc exits(x int) int {{ // want \"`exits` has 10 `return` statements, more than 8\"\n{body}\treturn x\n}}\n"
    );
    example("too-many-returns", &text);
}
