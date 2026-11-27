mod common;

use common::example;

#[test]
fn long_function() {
    example(
        "long-function",
        r"package p

func short() int {
	return 1
}
",
    );
}

#[test]
fn reports_functions_over_the_maximum() {
    let body = (0..100).map(|i| format!("\tx += {i}\n")).collect::<Vec<_>>().concat();
    let text = format!(
        "package p\n\nfunc long(x int) int {{ // want \"`long` has 103 lines of code, more than 100\"\n{body}\treturn x\n}}\n"
    );
    example("long-function", &text);
}
