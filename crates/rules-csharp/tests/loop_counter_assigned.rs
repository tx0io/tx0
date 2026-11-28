mod common;

use common::example;

#[test]
fn loop_counter_assigned() {
    example(
        "loop-counter-assigned",
        r#"
class Scan
{
    int Count(string text)
    {
        var count = 0;
        for (int i = 0; i < text.Length; i++)
        {
            if (text[i] == '\\')
            {
                i++; // want "the loop counter `i` is also changed in the body"
            }
            count++;
        }
        return count;
    }
}
"#,
    );
}
