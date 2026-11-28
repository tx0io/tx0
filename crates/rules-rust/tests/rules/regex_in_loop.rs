use crate::common::example;

#[test]
fn regex_in_loop() {
    example(
        "regex-in-loop",
        r#"
use regex::Regex;

fn count(lines: &[&str]) -> usize {
    let mut n = 0;
    for line in lines {
        let re = Regex::new(r"^\d+$").unwrap(); // want "compiled again on every iteration"
        if re.is_match(line) {
            n += 1;
        }
    }
    let once = Regex::new(r"x").unwrap();
    n
}
"#,
    );
}
