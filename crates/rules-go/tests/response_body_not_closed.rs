mod common;

use common::example;

#[test]
fn response_body_not_closed() {
    example(
        "response-body-not-closed",
        r#"package p

import (
	"io"
	"net/http"
	"time"
)

func f(url string) ([]byte, error) {
	resp, err := http.Get(url) // want "the body of `resp` is never closed"
	if err != nil {
		return nil, err
	}
	return io.ReadAll(resp.Body)
}

func g(url string) (int, error) {
	client := &http.Client{Timeout: time.Second}
	resp, err := client.Get(url) // want "the body of `resp` is never closed"
	if err != nil {
		return 0, err
	}
	return resp.StatusCode, nil
}

func h(url string) ([]byte, error) {
	resp, err := http.DefaultClient.Get(url)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	return io.ReadAll(resp.Body)
}

func returned(url string) (*http.Response, error) {
	resp, err := http.Get(url)
	return resp, err
}

func drained(url string) error {
	resp, err := http.Get(url)
	if err != nil {
		return err
	}
	drain(resp.Body)
	return nil
}

func drain(r io.ReadCloser) { r.Close() }

func body(url string) (io.ReadCloser, error) {
	resp, err := http.Get(url)
	if err != nil {
		return nil, err
	}
	return resp.Body, nil
}
"#,
    );
}
