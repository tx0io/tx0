use crate::common::example;

#[test]
fn assignment_looks_like_compound() {
    example(
        "assignment-looks-like-compound",
        r#"
fn f(mut x: i32, y: i32) -> i32 {
    x =- y; // want "`=-` assigns a negated value; `-=` may have been meant"
    x = -y;
    x -= y;
    x
}
"#,
    );
}
