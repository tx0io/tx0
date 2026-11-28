mod common;

use common::example;

#[test]
fn wrong_loop_direction() {
    example(
        "wrong-loop-direction",
        r#"
class Loops
{
    void Run(int[] items, int n)
    {
        for (int i = 0; i < n; i--) // want "`i--` moves the counter away from the bound in the condition"
        {
        }
        for (int j = n; j >= 0; j += 1) // want "`j += 1` moves the counter away from the bound in the condition"
        {
        }
        for (int k = n - 1; k >= 0; k--)
        {
        }
    }
}
"#,
    );
}
