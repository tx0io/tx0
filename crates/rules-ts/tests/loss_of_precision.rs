mod common;

use common::example;

#[test]
fn loss_of_precision() {
    example(
        "loss-of-precision",
        r#"
const id = 9007199254740993; // want "`9007199254740993` cannot be represented exactly"
const big = 12345678901234567890; // want "cannot be represented exactly"
const hex = 0x20000000000001; // want "cannot be represented exactly"
const huge = 1e400; // want "cannot be represented exactly"
const fine = [0.1, 1.5e10, 9007199254740992, 0x1fffffffffffff, 1_000_000, 5e-324, 1e21];
const constant = 0.0640568928626056260850430826247450385909;
const bigint = 9007199254740993n;
"#,
    );
}
