mod common;

use common::example;

#[test]
fn duplicate_import() {
    example(
        "duplicate-import",
        r#"package p

import (
	"net/http"
	web "net/http" // want "is already imported"
	_ "embed"
)

var _ = http.StatusOK + web.StatusOK
"#,
    );
}
