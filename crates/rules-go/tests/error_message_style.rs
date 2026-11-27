mod common;

use common::example;

#[test]
fn error_message_style() {
    example(
        "error-message-style",
        r#"package p

import (
	"errors"
	"fmt"
)

var (
	errA = errors.New("Something went wrong") // want "the error message starts with a capital letter"
	errB = errors.New("something went wrong.") // want "the error message ends with punctuation"
	errC = fmt.Errorf("read %s failed\n", "x") // want "the error message ends with a newline"
	errD = errors.New("HTTP request failed")
	errE = errors.New("ReadFile: no such file")
	errF = errors.New("waiting...")
	errG = errors.New("something went wrong")
	errH = errors.New("I")
)
"#,
    );
}
