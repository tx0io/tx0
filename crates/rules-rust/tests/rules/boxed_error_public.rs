use crate::common::example;

#[test]
fn boxed_error_in_public_api() {
    example(
        "boxed-error-in-public-api",
        r#"
use std::error::Error;

pub fn load() -> Result<u8, Box<dyn Error>> { // want "`load` returns `Box<dyn Error>`"
    Ok(1)
}

fn private() -> Result<u8, Box<dyn Error>> {
    Ok(1)
}
"#,
    );
}
