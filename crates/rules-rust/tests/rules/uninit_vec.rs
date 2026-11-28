use crate::common::example;

#[test]
fn set_len_on_uninitialized() {
    example(
        "set-len-on-uninitialized",
        r#"
fn f(n: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity(n);
    unsafe { v.set_len(n) }; // want "`v` is given a length before any element is written"
    let mut w: Vec<u8> = Vec::with_capacity(n);
    unsafe {
        std::ptr::write_bytes(w.as_mut_ptr(), 0, n);
        w.set_len(n);
    }
    v
}
"#,
    );
}
