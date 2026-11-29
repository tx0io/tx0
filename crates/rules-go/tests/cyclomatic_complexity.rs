mod common;

use common::example;

#[test]
fn cyclomatic_complexity() {
    example(
        "cyclomatic-complexity",
        r"package p

func simple(x int) int {
	if x > 0 && x < 10 {
		return 1
	}
	return 0
}
",
    );
}

#[test]
fn reports_functions_over_the_maximum() {
    let body = (0..20).map(|i| format!("\tif x == {i} {{\n\t\tx++\n\t}}\n")).collect::<Vec<_>>().concat();
    let text = format!(
        "package p\n\nfunc branchy(x int) int {{ // want \"`branchy` has a complexity of 21, more than 20\"\n{body}\treturn x\n}}\n"
    );
    example("cyclomatic-complexity", &text);
}
