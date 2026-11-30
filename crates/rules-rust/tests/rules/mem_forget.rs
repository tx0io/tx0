use crate::common::example;

#[test]
fn mem_forget() {
    example(
        "mem-forget",
        r#"
fn f(file: std::fs::File) {
    std::mem::forget(file); // want "`forget` skips the destructor and leaks the value"
    std::mem::forget::<std::fs::File>(file); // want "`forget` skips the destructor"
}
"#,
    );
    // A function of the file that is called `forget` is not the one of `std::mem`.
    example(
        "mem-forget",
        r"
fn forget<T: Default>(items: &mut Vec<T>) {
    items.clear();
}

fn g(items: &mut Vec<u8>) {
    forget::<u8>(items);
}
",
    );
}
