mod common;
mod fixes;

use tx0_diagnostics::Applicability;

#[test]
fn legacy_octal_literal() {
    common::example_on(
        "legacy-octal-literal",
        "1.13",
        r#"package p

import "os"

func f(path string) error {
	if err := os.Mkdir(path, 0755); err != nil { // want "this octal number reads better as `0o755`"
		return err
	}
	return os.Chmod(path, 0o700|0)
}
"#,
    );
}

#[test]
fn fixes_write_the_prefix() {
    let text = "package p\n\nconst mode = 0644\n";
    let after = "package p\n\nconst mode = 0o644\n";
    assert_eq!(
        fixes::fixed_on("legacy-octal-literal", "1.21", text),
        (after.to_owned(), vec![Applicability::Unsafe])
    );
    assert_eq!(common::count_on("legacy-octal-literal", Some("1.12"), text), 0);
    assert_eq!(common::count_on("legacy-octal-literal", None, text), 0);
}
