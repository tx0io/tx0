mod common;

use common::example;

#[test]
fn underscore_name() {
    example(
        "underscore-name",
        r#"package p

var package_level = 1

func parse_header(raw string) string { // want "the function name `parse_header` uses underscores instead of mixed caps"
	max_size := 10 // want "the variable name `max_size` uses underscores instead of mixed caps"
	_ = max_size
	return raw
}
"#,
    );
}
