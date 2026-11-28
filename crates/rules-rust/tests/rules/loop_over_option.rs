use crate::common::example;

#[test]
fn loop_over_option() {
    example(
        "loop-over-option",
        r#"
fn f(lines: &mut std::str::Lines<'_>, r: Result<u8, ()>) {
    for line in lines.next() { // want "`lines.next()` is an `Option`, so this loop runs at most once"
        g(line);
    }
    for x in r.ok() { // want "runs at most once"
        g(x);
    }
    for line in lines {
        g(line);
    }
}
"#,
    );
}
