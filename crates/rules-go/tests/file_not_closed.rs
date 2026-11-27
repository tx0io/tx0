mod common;

use common::example;

#[test]
fn file_not_closed() {
    example(
        "file-not-closed",
        r#"package p

import (
	"io"
	"os"
)

func f(path string) ([]byte, error) {
	file, err := os.Open(path) // want "the file `file` from `os.Open` is never closed"
	if err != nil {
		return nil, err
	}
	return io.ReadAll(file)
}

func g(path string) error {
	out, err := os.Create(path)
	if err != nil {
		return err
	}
	defer out.Close()
	_, err = out.WriteString("x")
	return err
}

func h(path string) (*os.File, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	return f, nil
}
"#,
    );
}
