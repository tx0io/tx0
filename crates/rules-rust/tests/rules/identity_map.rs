use crate::common::example;

#[test]
fn identity_map() {
    example(
        "identity-map",
        r#"
fn f(v: Vec<u8>) -> Vec<u8> {
    let a: Vec<u8> = v.iter().copied().map(|x| x).collect(); // want "returns every item unchanged"
    let b: Vec<u8> = v.iter().map(|x| x + 1).collect();
    let c: Vec<u8> = v.into_iter().map(|x: u8| x).collect();
    a
}
"#,
    );
}
