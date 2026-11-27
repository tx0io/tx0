mod common;

use common::example;

#[test]
fn unbounded_decompression() {
    example(
        "unbounded-decompression",
        r#"package p

import (
	"compress/gzip"
	"io"
)

func f(dst io.Writer, r io.Reader) error {
	zr, err := gzip.NewReader(r)
	if err != nil {
		return err
	}
	if _, err := io.Copy(dst, zr); err != nil { // want "all that `zr` decompresses is read without a limit"
		return err
	}
	_, err = io.CopyN(dst, zr, 1<<20)
	return err
}
"#,
    );
}
