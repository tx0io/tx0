use crate::common::example;

#[test]
fn transmute_call() {
    example(
        "transmute-call",
        r#"
fn bits(x: f32) -> u32 {
    let a: u32 = unsafe { std::mem::transmute(x) }; // want "`transmute` reinterprets bits"
    let b = x.to_bits();
    a ^ b
}

fn turbofish(x: f32) -> u32 {
    unsafe { std::mem::transmute::<f32, u32>(x) } // want "`transmute` reinterprets bits"
}
"#,
    );
}
