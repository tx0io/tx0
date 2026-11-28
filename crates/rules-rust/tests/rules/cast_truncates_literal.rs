use crate::common::example;

#[test]
fn literal_cast_out_of_range() {
    example(
        "literal-cast-out-of-range",
        r#"
fn f() -> u64 {
    let a = 300 as u8; // want "`300` does not fit in `u8`"
    let b = -1 as u32; // want "`-1` does not fit in `u32`"
    let c = 255 as u8;
    let d = 0xFFFF_FFFF as i32;
    let e = -128 as i8;
    u64::from(a) + u64::from(b) + c as u64 + d as u64 + e as u64
}
"#,
    );
}
