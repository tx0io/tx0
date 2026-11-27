mod common;

use common::example;

#[test]
fn world_writable_file() {
    example(
        "world-writable-file",
        r#"package p

import "os"

func f(path string, data []byte) error {
	if err := os.Chmod(path, 0777); err != nil { // want "`os.Chmod` with mode 0o777 lets every user write"
		return err
	}
	if err := os.MkdirAll(path, 0o777); err != nil {
		return err
	}
	if err := os.Chmod(path, 0o644); err != nil {
		return err
	}
	return os.WriteFile(path, data, 0o600)
}
"#,
    );
}
