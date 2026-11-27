use crate::common::example_where_lines_matter;

#[test]
fn reversed_assign_operator() {
    example_where_lines_matter(
        "reversed-assign-operator",
        r#"
fn f(mut x: i32, mut b: bool, r: &i32) {
    x =- 1; // want "`=-` assigns a negated value to `x`"
    b =! b; // want "`=!` assigns a inverted value"
    x = -1;
    x -= 1;
    b = !b;
    x = *r;
    x=-1;
}
"#,
    );
}
