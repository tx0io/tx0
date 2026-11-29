use crate::common::example;

#[test]
fn pattern_match_only_checks() {
    example(
        "pattern-match-only-checks",
        r#"
fn f(o: Option<u32>) {
    if let Some(_) = o { // want "`is_some()` tests this without a pattern"
        g();
    }
    if let Some(x) = o {
        g();
    }
}
"#,
    );
}
