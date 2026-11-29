mod common;

use common::{example, example_as};
use tx0_config::ParamValue;
use tx0_rule::testing::Setup;

#[test]
fn long_file() {
    example(
        "long-file",
        r"
x = 1
",
    );
    // A variant that puts a declaration before adds a line of code.
    let params = [("max", ParamValue::Integer(2))];
    example_as(
        "long-file",
        &Setup { path: "a.py", params: &params, ..Setup::default() },
        &["declarations before"],
        r#"x = 1  # want "this module has 3 lines of code, more than the limit of 2"
y = 2

# comments and blank lines are not counted
z = 3
"#,
    );
}
