mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn blank_range_variable() {
    example(
        "blank-range-variable",
        r#"package p

func f(xs []int) int {
	n := 0
	for i, _ := range xs { // want "the blank variable of this `range` can be left out"
		n += i
	}
	for _ = range xs { // want "the blank variable of this `range` can be left out"
		n++
	}
	for _, x := range xs {
		n += x
	}
	return n
}
"#,
    );
}

#[test]
fn fixes_leave_out_the_blank() {
    let wrap = |clause: &str| format!("package p\n\nfunc f(xs []int) {{\n\tfor {clause} {{\n\t}}\n}}\n");
    assert_eq!(
        fixed("blank-range-variable", &wrap("i, _ := range xs")),
        (wrap("i := range xs"), vec![Applicability::Unsafe])
    );
    assert_eq!(
        fixed("blank-range-variable", &wrap("_ = range xs")),
        (wrap("range xs"), vec![Applicability::Unsafe])
    );
}
