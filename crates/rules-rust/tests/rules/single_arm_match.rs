use crate::common::example_where_comments_matter;

#[test]
fn single_arm_match() {
    example_where_comments_matter(
        "single-arm-match",
        r#"
fn f(o: Option<u8>, x: u8) {
    match o { // want "is an `if let`"
        Some(v) => g(v),
        _ => {}
    }
    match x { // want "is an `if let`"
        0 => g(0),
        _ => (),
    }
    match o {
        Some(v) => g(v),
        None => {}
    }
    match o {
        Some(v) => g(v),
        _ => h(),
    }
}
"#,
    );
}
