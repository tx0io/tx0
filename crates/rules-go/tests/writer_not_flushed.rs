mod common;

use common::example;

#[test]
fn writer_not_flushed() {
    example(
        "writer-not-flushed",
        r#"package p

import (
	"bufio"
	"compress/gzip"
	"io"
)

func f(out io.Writer, lines []string) {
	w := bufio.NewWriter(out) // want "`w` is never given `Flush`, so what it still holds is lost"
	for _, l := range lines {
		w.WriteString(l)
	}
}

func g(out io.Writer, data []byte) error {
	zw := gzip.NewWriter(out) // want "`zw` is never given `Close`, so what it still holds is lost"
	_, err := zw.Write(data)
	return err
}

func h(out io.Writer, data []byte) error {
	w := bufio.NewWriter(out)
	if _, err := w.Write(data); err != nil {
		return err
	}
	return w.Flush()
}

func wrap(out io.Writer) *bufio.Writer {
	w := bufio.NewWriter(out)
	return w
}
"#,
    );
}
