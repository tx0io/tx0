mod common;

use common::example;

#[test]
fn ignored_error() {
    example(
        "ignored-error",
        r#"package p

import (
	"encoding/json"
	"io"
	"os"
)

func f(dir string, data []byte, r io.Reader, w io.Writer) {
	var v map[string]int
	os.MkdirAll(dir, 0o755) // want "the error of `os.MkdirAll` is dropped"
	json.Unmarshal(data, &v) // want "the error of `json.Unmarshal` is dropped"
	json.NewDecoder(r).Decode(&v) // want "the error of `json.NewDecoder(...).Decode` is dropped"
	json.NewEncoder(w).Encode(v) // want "the error of `json.NewEncoder(...).Encode` is dropped"
	_ = os.Remove(dir)
	defer os.RemoveAll(dir)
	if err := os.Mkdir(dir, 0o755); err != nil {
		return
	}
	os.Getenv("HOME")
}
"#,
    );
}
