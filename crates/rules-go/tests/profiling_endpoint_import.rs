mod common;

use common::example;

#[test]
fn profiling_endpoint_import() {
    example(
        "profiling-endpoint-import",
        r#"package p

import (
	"net/http"
	_ "net/http/pprof" // want "this import adds profiling endpoints to the default HTTP server"
)

var _ = http.DefaultServeMux
"#,
    );
}
