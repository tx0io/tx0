use crate::common::example_exact;

#[test]
fn long_file() {
    let rest = "const X: u8 = 1;\n".repeat(1000);
    let text = format!("const FIRST: u8 = 0; // want \"this file has 1001 lines, more than 1000\"\n{rest}");
    example_exact("long-file", &text);
}
