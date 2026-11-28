use crate::common::example;

#[test]
fn const_to_mut_cast() {
    example(
        "const-to-mut-cast",
        r#"
fn f(x: &u32, y: &mut u32) {
    let p = x as *const u32 as *mut u32;
    let q = &*x as *const u32 as *mut u32; // want "must not be written through `*mut`"
    let r = y as *mut u32;
    let s = &mut *y as *mut u32 as *mut u8;
}
"#,
    );
}
