mod common;

use common::example;

#[test]
fn long_line() {
    example(
        "long-line",
        r"package p

func f(a, b int) int { return a + b }
",
    );
}

#[test]
fn reports_lines_over_the_maximum() {
    let sum = (0..40).map(|i| format!(" + {i}")).collect::<Vec<_>>().concat();
    let text = format!("package p\n\nfunc total() int {{ return 0{sum} }} // want \"more than 150\"\n");
    example("long-line", &text);
}
