mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn ungrouped_parameters() {
    example(
        "ungrouped-parameters",
        r#"package p

func move(x int, y int) {} // want "this parameter can share the type `int` with the next one"

func scale(x, y int, f float64) {}

func pair() (a string, b string) { return } // want "this parameter can share the type `string` with the next one"

// a variadic parameter cannot share its type: `job, files ...string` does not parse
func run(job string, files ...string) int { return len(job) + len(files) }
"#,
    );
}

#[test]
fn fixes_share_the_type() {
    let text = "package p\n\nfunc move(x int, y int) {}\n";
    let after = "package p\n\nfunc move(x, y int) {}\n";
    assert_eq!(fixed("ungrouped-parameters", text), (after.to_owned(), vec![Applicability::Unsafe]));
}
