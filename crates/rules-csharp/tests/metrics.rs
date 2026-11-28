//! The size and complexity rules, on inputs generated to cross their default limits.

mod common;

use std::fmt::Write as _;

use common::example;

#[test]
fn long_method() {
    let mut text = String::from(
        "class Big\n{\n    void Long() // want \"`Long` has 83 lines of code, more than 80\"\n    {\n",
    );
    for i in 0..80 {
        let _ = writeln!(text, "        Step({i});");
    }
    text.push_str(
        "    }\n\n    void Short()\n    {\n        Step(1);\n    }\n\n    void Step(int n) { }\n}\n",
    );
    example("long-method", &text);
}

#[test]
fn high_complexity() {
    let mut text = String::from(
        "class Branchy\n{\n    int Many(int a) // want \"`Many` has a cyclomatic complexity of 17, more than 15\"\n    {\n",
    );
    for i in 0..16 {
        let _ = writeln!(text, "        if (a == {i}) return {i};");
    }
    text.push_str("        return 0;\n    }\n\n    int Few(int a) => a > 0 ? 1 : 0;\n}\n");
    example("high-complexity", &text);
}

#[test]
fn long_file() {
    let mut text =
        String::from("class Huge // want \"this file has 1003 lines of code, more than 1000\"\n{\n");
    for i in 0..1000 {
        let _ = writeln!(text, "    int f{i};");
    }
    text.push_str("}\n");
    // Each variant changes the length, so only the example itself is checked.
    let pack = tx0_csharp_rules::pack_with(Vec::new());
    tx0_rule::testing::check_example(&pack, common::rule("long-file").as_ref(), &text);
}
