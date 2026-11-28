use crate::common::example;

#[test]
fn unit_error_type() {
    example(
        "unit-error-type",
        r#"
pub fn parse(s: &str) -> Result<u32, ()> { // want "`parse` returns `()` as its error"
    s.parse().map_err(|_| ())
}

fn private(s: &str) -> Result<u32, ()> {
    s.parse().map_err(|_| ())
}

pub fn good(s: &str) -> Result<u32, std::num::ParseIntError> {
    s.parse()
}
"#,
    );
}
