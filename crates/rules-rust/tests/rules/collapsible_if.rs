use crate::common::example_where_comments_matter;

#[test]
fn collapsible_if() {
    example_where_comments_matter(
        "collapsible-if",
        r#"
fn f(a: bool, b: bool, o: Option<u8>) {
    if a {
        if b { // want "merged into the one around it"
            g();
        }
    }
    if a {
        g();
    } else {
        if b { // want "`else if`"
            h();
        }
    }
    if a {
        if b {
            g();
        }
        h();
    }
    if let Some(x) = o {
        if b {
            g();
        }
    }
    if a {
        if b {
            g();
        } else {
            h();
        }
    }
}
"#,
    );
}
