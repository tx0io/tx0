mod common;

use common::example;

#[test]
fn bool_literal_comparison() {
    example(
        "bool-literal-comparison",
        r#"
class Flags
{
    bool Run(bool done, bool? maybe)
    {
        if (done == true) // want "`done == true` compares a boolean with a literal"
        {
            return maybe == true;
        }
        return false != done; // want "`false != done` compares a boolean with a literal"
    }
}
"#,
    );
}
