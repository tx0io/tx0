mod common;

use common::example;

#[test]
fn http_error_without_return() {
    example(
        "http-error-without-return",
        r#"package p

import (
	"encoding/json"
	"net/http"
	"strconv"
)

func handle(w http.ResponseWriter, r *http.Request) {
	n, err := strconv.Atoi(r.URL.Query().Get("n"))
	if err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest) // want "the handler goes on after `http.Error`"
	}
	_ = json.NewEncoder(w).Encode(n)
}

func fine(w http.ResponseWriter, r *http.Request) {
	n, err := strconv.Atoi(r.URL.Query().Get("n"))
	if err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	_ = json.NewEncoder(w).Encode(n)
}

func last(w http.ResponseWriter, err error) {
	if err != nil {
		http.Error(w, err.Error(), http.StatusInternalServerError)
	}
}
"#,
    );
}
