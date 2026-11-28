use crate::common::example;

#[test]
fn xor_as_power() {
    example(
        "xor-as-power",
        r#"
const KIB: u32 = 2 ^ 10; // want "`2 ^ 10` is exclusive or, which gives 8"
const MILLION: u64 = 10 ^ 6; // want "gives 12"
const MASK: u8 = 0x2 ^ 8;
const FLIP: u32 = 3 ^ 5;

fn f(a: u32) -> u32 {
    2 ^ a
}
"#,
    );
}
