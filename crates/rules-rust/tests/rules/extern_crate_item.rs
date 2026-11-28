use crate::common::example;

#[test]
fn extern_crate_item() {
    example(
        "extern-crate-item",
        r#"
extern crate serde; // want "`extern crate serde` is not needed"
extern crate alloc;

fn f() {}
"#,
    );
}
