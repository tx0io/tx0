mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn errorf_without_arguments() {
    example(
        "errorf-without-arguments",
        r#"package p

import (
	"errors"
	"fmt"
)

var (
	errClosed = fmt.Errorf("connection closed") // want "`fmt.Errorf` has nothing to format here"
	errLimit  = fmt.Errorf("limit of %d reached", 10)
	errPct    = fmt.Errorf("100%% done")
	errNew    = errors.New("timeout")
)
"#,
    );
}

#[test]
fn fixes_call_errors_new() {
    let wrap = |c: &str| {
        format!(
            "package p\n\nimport (\n\t\"errors\"\n\t\"fmt\"\n)\n\nvar e = {c}(\"closed\")\nvar _ = fmt.Sprint\nvar _ = errors.New\n"
        )
    };
    assert_eq!(
        fixed("errorf-without-arguments", &wrap("fmt.Errorf")),
        (wrap("errors.New"), vec![Applicability::Unsafe])
    );
}
