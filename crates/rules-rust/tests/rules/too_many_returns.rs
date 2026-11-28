use std::fmt::Write as _;

use crate::common::example;

#[test]
fn too_many_returns() {
    let mut ifs = String::new();
    for i in 0..9 {
        let _ = writeln!(ifs, "    if x == {i} {{\n        return {i};\n    }}");
    }
    let text = format!(
        "fn pick(x: u8) -> u8 {{ // want \"`pick` has 9 `return` expressions, more than 8\"\n{ifs}    0\n}}\n"
    );
    example("too-many-returns", &text);
}
