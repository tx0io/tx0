use crate::common::example;

#[test]
fn search_then_is_some() {
    example(
        "search-then-is-some",
        r#"
fn f(v: &[u32], s: &str) -> bool {
    let a = v.iter().find(|x| **x > 3).is_some(); // want "`any(..)` says whether an element matches"
    let b = v.iter().position(|x| *x == 0).is_none(); // want "`!any(..)` says"
    let c = s.find("x").is_some();
    a || b || c
}
"#,
    );
}
