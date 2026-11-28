mod common;

use common::example;

#[test]
fn case_conversion_comparison() {
    example(
        "case-conversion-comparison",
        r#"
class Names
{
    bool Same(string a, string b) => a.ToLower() == b.ToLower(); // want "both strings are converted to compare them without case"
    bool Exact(string a, string b) => a == b;
}
"#,
    );
}
