mod common;

use common::example;

#[test]
fn nested_conditional() {
    example(
        "nested-conditional",
        r#"
class Grades
{
    string Grade(int score) =>
        score > 90 ? "A" : score > 80 ? "B" : "C"; // want "a conditional expression is nested in another"

    string Pass(int score) => score > 50 ? "pass" : "fail";
}
"#,
    );
}
