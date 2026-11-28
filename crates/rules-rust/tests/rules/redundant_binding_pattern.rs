use crate::common::example;

#[test]
fn binding_to_wildcard() {
    example(
        "binding-to-wildcard",
        r#"
fn f(x: Option<u8>) -> Option<u8> {
    match x {
        Some(v @ 1..=9) => Some(v),
        other @ _ => other, // want "`@ _` adds nothing to the binding"
    }
}
"#,
    );
}
