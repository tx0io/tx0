mod common;

use common::example;

#[test]
fn empty_error_check() {
    example(
        "empty-error-check",
        r#"package p

import "os"

func f(name string) error {
	file, err := os.Open(name)
	if err != nil { // want "`err` is checked, but nothing handles it"
	}
	if closeErr := file.Close(); nil != closeErr { // want "`closeErr` is checked"
	}
	if err != nil {
		return err
	}
	if err != nil {
	} else {
		return nil
	}
	if err == nil {
	}
	if file != nil {
	}
	_ = os.Remove(name)
	return nil
}
"#,
    );
}
