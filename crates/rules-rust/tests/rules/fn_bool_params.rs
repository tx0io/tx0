use crate::common::example;

#[test]
fn many_bool_parameters() {
    example(
        "many-bool-parameters",
        r#"
fn connect(secure: bool, retry: bool, verbose: bool) {} // want "`connect` takes 3 `bool` parameters"
fn other(secure: bool, port: u16) {}
"#,
    );
}
