use crate::common::example;

#[test]
fn mixed_case_hex_literal() {
    example(
        "mixed-case-hex-literal",
        r#"
const A: u32 = 0xDeadBeef; // want "`0xDeadBeef` mixes upper- and lowercase digits"
const B: u32 = 0xDEADBEEF;
"#,
    );
}
