use crate::common::example;

#[test]
fn deny_warnings_in_source() {
    example(
        "deny-warnings-in-source",
        r#"
#![deny(warnings)] // want "`deny(warnings)` breaks the build"
#![deny(missing_docs)]

fn f() {}
"#,
    );
}
