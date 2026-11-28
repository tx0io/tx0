use crate::common::example;

#[test]
fn large_array_on_stack() {
    example(
        "large-array-on-stack",
        r#"
static TABLE: [u8; 1 << 20] = [0; 1 << 20];

fn f() -> u8 {
    let buf = [0u8; 4 * 1024 * 1024]; // want "this array takes 4096 KiB of stack"
    let small = [0u8; 4096];
    buf[0] + small[0]
}
"#,
    );
}
