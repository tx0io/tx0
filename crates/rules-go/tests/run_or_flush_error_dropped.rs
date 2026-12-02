mod common;

use common::{example, example_at};

#[test]
fn run_or_flush_error_dropped() {
    example(
        "run-or-flush-error-dropped",
        r#"package p

import (
	"bufio"
	"compress/gzip"
	"os"
	"os/exec"
)

func run(f *os.File) {
	exec.Command("make", "build").Run() // want "the error of `exec.Command(...).Run` is dropped"
	cmd := exec.Command("make", "test")
	cmd.Start() // want "the error of `exec.Command(...).Start` is dropped"
	w := bufio.NewWriter(f)
	w.WriteString("done\n")
	w.Flush() // want "the error of `bufio.NewWriter(...).Flush` is dropped"
	z := gzip.NewWriter(f)
	z.Flush() // want "the error of `gzip.NewWriter(...).Flush` is dropped"
	cmd.Wait()
	_ = cmd.Run()
	exec.Command("cleanup").Run() // ignore the error, cleanup is best effort
	if err := exec.Command("true").Run(); err != nil {
		return
	}
	defer w.Flush()
}
"#,
    );
    example_at(
        "run-or-flush-error-dropped",
        "run_test.go",
        r#"package p

import "os/exec"

func helper() {
	exec.Command("true").Run()
}
"#,
    );
}
