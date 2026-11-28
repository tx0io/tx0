mod common;

use common::example;

#[test]
fn string_concat_in_loop() {
    example(
        "string-concat-in-loop",
        r#"
class Join
{
    string All(string[] parts)
    {
        string text = "";
        int count = 0;
        foreach (var part in parts)
        {
            text += part; // want "`text` is copied in every round of the loop"
            count += 1;
        }
        return text + count;
    }
}
"#,
    );
}
