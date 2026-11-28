mod common;

use common::example;

#[test]
fn goto_statement() {
    example(
        "goto-statement",
        r#"
class Jumps
{
    void Run(int x)
    {
        if (x > 0)
        {
            goto done; // want "`goto` jumps to a label"
        }
        switch (x)
        {
            case 1:
                goto case 2;
            case 2:
                break;
        }
    done:
        return;
    }
}
"#,
    );
}
