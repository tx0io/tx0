use crate::common::example;

#[test]
fn long_literal_without_separators() {
    example(
        "long-literal-without-separators",
        r#"
const A: u64 = 10000000; // want "`10000000` is easier to read with `_` separators"
const B: u64 = 10_000_000;
const C: u64 = 123456;
"#,
    );
}
