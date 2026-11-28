use crate::common::example;

#[test]
fn drop_of_reference() {
    example(
        "drop-of-reference",
        r#"
fn f(guard: std::sync::MutexGuard<'_, u32>, file: std::fs::File) {
    drop(&guard); // want "`drop` gets a reference, so `guard` itself is not affected"
    std::mem::forget(&file); // want "`forget` gets a reference"
    drop(guard);
}
"#,
    );
}
