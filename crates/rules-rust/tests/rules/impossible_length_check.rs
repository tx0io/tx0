use crate::common::example;

#[test]
fn impossible_length_check() {
    example(
        "impossible-length-check",
        r#"
fn check(v: &[u8], s: &str) -> bool {
    let a = v.len() < 0; // want "`v.len() < 0` is always false"
    let b = 0 <= s.chars().count(); // want "always true"
    let c = v.len() >= 0; // want "always true"
    let d = v.len() > 0;
    let e = v.len() == 0;
    let f = v.len(1) < 0;
    a && b && c && d && e && f
}
"#,
    );
}
