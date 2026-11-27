mod common;

use common::example;

#[test]
fn fixed_temp_path() {
    example(
        "fixed-temp-path",
        r#"package p

import "os"

func f(data []byte) error {
	if err := os.WriteFile("/tmp/report.txt", data, 0o600); err != nil { // want "`os.WriteFile` uses the fixed path `/tmp/report.txt` in a directory every user can write to"
		return err
	}
	f, err := os.CreateTemp("", "report-*.txt")
	if err != nil {
		return err
	}
	defer f.Close()
	_, err = f.Write(data)
	return err
}
"#,
    );
}
