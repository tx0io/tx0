mod common;

use common::example;

#[test]
fn nil_check_after_use() {
    example(
        "nil-check-after-use",
        r#"package p

import "errors"

type config struct{ Name string }

func load(cfg *config) (string, error) {
	name := cfg.Name // want "`cfg` is used here before it is checked for nil"
	if cfg == nil {
		return "", errors.New("no config")
	}
	return name, nil
}

func fine(cfg *config) string {
	if cfg == nil {
		return ""
	}
	return cfg.Name
}

func reassigned(cfg *config) string {
	n := cfg.Name
	cfg = nil
	if cfg == nil {
		return n
	}
	return ""
}
"#,
    );
}
