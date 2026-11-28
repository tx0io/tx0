use crate::common::example;

#[test]
fn many_bool_fields() {
    example(
        "many-bool-fields",
        r#"
struct Options { // want "`Options` has 4 `bool` fields, more than 3"
    verbose: bool,
    quiet: bool,
    color: bool,
    dry_run: bool,
}

struct Small {
    a: bool,
    b: bool,
}
"#,
    );
}
