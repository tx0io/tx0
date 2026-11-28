use crate::common::example;

#[test]
fn chars_nth_in_loop() {
    example(
        "chars-nth-in-loop",
        r#"
fn f(s: &str) -> usize {
    let mut n = 0;
    for i in 0..s.len() {
        if s.chars().nth(i) == Some('a') { // want "`chars().nth(..)` walks from the start on every pass"
            n += 1;
        }
    }
    n + usize::from(s.chars().nth(2) == Some('b'))
}
"#,
    );
}
