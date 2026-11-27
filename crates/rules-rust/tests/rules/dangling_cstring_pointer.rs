use crate::common::example;

#[test]
fn dangling_cstring_pointer() {
    example(
        "dangling-cstring-pointer",
        r#"
use std::ffi::CString;

fn f(name: &str) {
    let p = CString::new(name).unwrap().as_ptr(); // want "this pointer dangles"
    let owned = CString::new(name).unwrap();
    let q = owned.as_ptr();
    unsafe { use_it(p, q) };
}
"#,
    );
}
