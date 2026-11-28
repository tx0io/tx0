use crate::common::example;

#[test]
fn owned_type_reference_param() {
    example(
        "owned-type-reference-param",
        r#"
fn f(
    v: &Vec<u8>, // want "`&Vec` accepts less than `&[T]`"
    s: &String, // want "`&String` accepts less than `&str`"
    p: &std::path::PathBuf, // want "`&Path`"
    m: &mut Vec<u8>,
    ok: &[u8],
) {
}
"#,
    );
}
