mod common;

use common::example;

#[test]
fn swapped_augmented_operator() {
    example(
        "swapped-augmented-operator",
        r#"
def tally(prices, offset):
    total = 0
    for price in prices:
        total =+ price  # want "`=+` assigns `+value`; `+=` was likely meant"
    total =- offset  # want "`=-` assigns `-value`; `-=` was likely meant"
    total = -offset
    total -= offset
    flag =-1
    return total, flag
"#,
    );
}
