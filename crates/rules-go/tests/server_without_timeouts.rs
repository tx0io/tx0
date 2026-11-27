mod common;

use common::example;

#[test]
fn server_without_timeouts() {
    example(
        "server-without-timeouts",
        r#"package p

import (
	"net/http"
	"time"
)

func f(h http.Handler) error {
	if err := http.ListenAndServe(":8080", h); err != nil { // want "`http.ListenAndServe` serves without a timeout for reading requests"
		return err
	}
	srv := &http.Server{Addr: ":8080", Handler: h} // want "this `http.Server` has no timeout for reading requests"
	ok := &http.Server{Addr: ":8081", Handler: h, ReadHeaderTimeout: 5 * time.Second}
	go ok.ListenAndServe()
	return srv.ListenAndServe()
}
"#,
    );
}
