use crate::common::example;

#[test]
fn mem_forget() {
    example(
        "mem-forget",
        r#"
fn f(file: std::fs::File) {
    std::mem::forget(file); // want "`forget` skips the destructor and leaks the value"
}
"#,
    );
}
