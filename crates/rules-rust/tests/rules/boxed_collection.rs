use crate::common::example;

#[test]
fn boxed_collection() {
    example(
        "boxed-collection",
        r#"
struct Data {
    items: Box<Vec<u8>>, // want "`Box<Vec>` boxes a collection"
    name: Box<String>, // want "`Box<String>`"
    slice: Box<[u8]>,
    text: Box<str>,
}
"#,
    );
}
