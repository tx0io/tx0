mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn error_not_wrapped() {
    example(
        "error-not-wrapped",
        r#"package p

import "fmt"

func f(name string, err error, parseErr error) error {
	if name == "" {
		return fmt.Errorf("open %s: %v", name, err) // want "`err` is printed with `%v`, so it cannot be unwrapped"
	}
	if name == "x" {
		return fmt.Errorf("parse: %s", parseErr) // want "`parseErr` is printed with `%s`, so it cannot be unwrapped"
	}
	if name == "y" {
		return fmt.Errorf("open %s: %w", name, err)
	}
	if name == "z" {
		return fmt.Errorf("%v and %w", parseErr, err)
	}
	return fmt.Errorf("open %q: %d", name, len(name))
}
"#,
    );
}

#[test]
fn fixes_wrap_with_w() {
    let wrap = |verb: &str| {
        format!(
            "package p\n\nimport \"fmt\"\n\nfunc f(err error) error {{ return fmt.Errorf(\"read: {verb}\", err) }}\n"
        )
    };
    assert_eq!(fixed("error-not-wrapped", &wrap("%v")), (wrap("%w"), vec![Applicability::Unsafe]));
}
