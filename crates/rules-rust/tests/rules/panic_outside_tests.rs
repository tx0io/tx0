use crate::common::example;

#[test]
fn panic_outside_tests() {
    example(
        "panic-outside-tests",
        r#"
fn check(x: u32) {
    if x == 0 {
        panic!("zero"); // want "`panic!` ends the thread"
    }
    if x == 1 {
        unimplemented!(); // want "`unimplemented!` ends the thread"
    }
}

#[cfg(test)]
mod tests {
    fn helper() {
        panic!("only in tests");
    }
}
"#,
    );
}
