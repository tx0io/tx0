use crate::common::example_where_lines_matter;

#[test]
fn missing_else() {
    example_where_lines_matter(
        "missing-else",
        r#"
fn f(a: bool, b: bool) {
    if a {
        g();
    } if b { // want "without `else`"
        h();
    }
    if a {
        g();
    } else if b {
        h();
    }
    if a {
        g();
    }
    if b {
        h();
    }
}
"#,
    );
}
