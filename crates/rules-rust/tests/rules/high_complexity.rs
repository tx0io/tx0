use std::fmt::Write as _;

use crate::common::example;

#[test]
fn high_complexity() {
    let mut arms = String::new();
    for i in 0..25 {
        let _ = writeln!(arms, "        {i} => {i},");
    }
    let text = format!(
        "fn classify(x: u8) -> u8 {{ // want \"`classify` has a complexity of 26, more than 20\"\n    match x {{\n{arms}        _ => 0,\n    }}\n}}\n\nfn simple(x: u8) -> u8 {{\n    if x > 1 && x < 5 {{ 1 }} else {{ 0 }}\n}}\n"
    );
    example("high-complexity", &text);
}
