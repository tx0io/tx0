mod common;

use common::example;

#[test]
fn identical_functions() {
    example(
        "identical-functions",
        r#"package p

func sumA(xs []int) int {
	total := 0
	for _, x := range xs {
		total += x
	}
	return total
}

func sumB(xs []int) int { // want "`sumB` has the same parameters and body as `sumA`"
	total := 0
	for _, x := range xs {
		total += x
	}
	return total
}

func get() int { return 1 }

func other() int { return 1 }
"#,
    );
}
