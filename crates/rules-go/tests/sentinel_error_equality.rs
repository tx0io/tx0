mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn sentinel_error_equality() {
    example(
        "sentinel-error-equality",
        r#"package p

import (
	"context"
	"database/sql"
	"errors"
	"io"
	"os"
)

func f(ctx context.Context, err error) int {
	if err == os.ErrNotExist { // want "`==` misses a wrapped `os.ErrNotExist`"
		return 1
	}
	if sql.ErrNoRows != err { // want "`!=` misses a wrapped `sql.ErrNoRows`"
		return 2
	}
	if err == context.Canceled || errors.Is(err, context.DeadlineExceeded) { // want "`==` misses a wrapped `context.Canceled`"
		return 3
	}
	if ctx.Err() == context.Canceled || err == io.EOF {
		return 4
	}
	return 0
}
"#,
    );
}

#[test]
fn fixes_call_errors_is() {
    let wrap = |cond: &str| {
        format!(
            "package p\n\nimport (\n\t\"errors\"\n\t\"os\"\n)\n\nfunc f(err error) bool {{ return {cond} }}\n"
        )
    };
    assert_eq!(
        fixed("sentinel-error-equality", &wrap("err != os.ErrExist")),
        (wrap("!errors.Is(err, os.ErrExist)"), vec![Applicability::Unsafe])
    );
}
