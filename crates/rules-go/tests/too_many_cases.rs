mod common;

use common::example;

#[test]
fn too_many_cases() {
    example(
        "too-many-cases",
        r"package p

func f(x int) int {
	switch x {
	case 1:
		return 1
	default:
		return 0
	}
}
",
    );
}

#[test]
fn reports_switches_over_the_maximum() {
    let cases = (0..31).map(|i| format!("\tcase {i}:\n\t\treturn {i}\n")).collect::<Vec<_>>().concat();
    let text = format!(
        "package p\n\nfunc f(x int) int {{\n\tswitch x {{ // want \"this switch has 31 cases, more than 30\"\n{cases}\t}}\n\treturn 0\n}}\n"
    );
    example("too-many-cases", &text);
}
