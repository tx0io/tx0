mod common;

use common::example;

#[test]
fn result_used_with_error_dropped() {
    example(
        "result-used-with-error-dropped",
        r#"package p

import (
	"io"
	"net/http"
)

func fetch(url string) ([]byte, error) {
	resp, _ := http.Get(url) // want "the error of `http.Get` is dropped, and `resp` is nil when it fails"
	defer resp.Body.Close()
	req, _ := http.NewRequest("GET", url, nil) // want "the error of `http.NewRequest` is dropped"
	req.Header.Set("Accept", "application/json")
	other, _ := http.DefaultClient.Do(req) // want "the error of `http.DefaultClient.Do` is dropped"
	_ = other.StatusCode
	checked, err := http.Get(url)
	if err != nil {
		return nil, err
	}
	defer checked.Body.Close()
	fixed, _ := http.NewRequest("GET", "https://example.org/", nil)
	fixed.Header.Set("Accept", "text/html")
	unused, _ := http.Head(url)
	_ = unused
	return io.ReadAll(resp.Body)
}
"#,
    );
}
