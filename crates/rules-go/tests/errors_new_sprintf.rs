mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn errors_new_sprintf() {
    example(
        "errors-new-sprintf",
        r#"package p

import (
	"errors"
	"fmt"
	f "fmt"
)

func check(name string, n int, format string) error {
	if n == 0 {
		return errors.New(fmt.Sprintf("%s: empty", name)) // want "this can be written as `fmt.Errorf(...)`"
	}
	if n == 1 {
		return errors.New(f.Sprintf("%s: %d", name, n)) // want "this can be written as `f.Errorf(...)`"
	}
	if n == 2 {
		return errors.New(fmt.Sprint(name))
	}
	if n == 3 {
		return errors.New(name + fmt.Sprintf("%d", n))
	}
	{
		fmt := fake{}
		return errors.New(fmt.Sprintf("%d", n))
	}
}

type fake struct{}

func (fake) Sprintf(string, ...any) string { return "" }
"#,
    );
}

#[test]
fn fixes_call_errorf() {
    let cases = [
        (
            r#"errors.New(fmt.Sprintf("%s: %d", s, n))"#,
            r#"fmt.Errorf("%s: %d", s, n)"#,
            Applicability::Unsafe,
        ),
        (
            r#"errors.New(fmt.Sprintf("a" + "%v", args...))"#,
            r#"fmt.Errorf("a" + "%v", args...)"#,
            Applicability::Unsafe,
        ),
        (r#"errors.New(fmt.Sprintf("%w", err))"#, r#"fmt.Errorf("%w", err)"#, Applicability::Unsafe),
        ("errors.New(fmt.Sprintf(format, n))", "fmt.Errorf(format, n)", Applicability::Unsafe),
    ];
    for (before, after, applicability) in cases {
        let wrap =
            |body: &str| format!("package p\n\nimport (\n\t\"errors\"\n\t\"fmt\"\n)\n\nvar e = {body}\n");
        assert_eq!(
            fixed("errors-new-sprintf", &wrap(before)),
            (wrap(after), vec![applicability]),
            "{before}"
        );
    }
}
