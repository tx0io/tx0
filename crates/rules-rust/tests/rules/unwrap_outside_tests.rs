use crate::common::example;

#[test]
fn unwrap_outside_tests() {
    example(
        "unwrap-outside-tests",
        r#"
fn parse(s: &str) -> u32 {
    let n: u32 = s.parse().unwrap(); // want "`unwrap()` panics without saying why"
    let m = s.parse::<u32>().expect("validated by the caller");
    let k = s.parse::<u32>().unwrap_or(0);
    n + m + k
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses() {
        assert_eq!(super::parse("1"), "1".parse().unwrap());
    }
}
"#,
    );
}
