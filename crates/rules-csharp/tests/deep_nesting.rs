mod common;

use common::example;

#[test]
fn deep_nesting() {
    example(
        "deep-nesting",
        r#"
class Deep
{
    void Run(int a)
    {
        if (a > 0)
        {
            for (int i = 0; i < a; i++)
            {
                while (a > i)
                {
                    if (i == 2)
                    {
                        if (a == 3) // want "this `if` is nested 5 levels deep, more than 4"
                        {
                            a--;
                        }
                    }
                    else if (i == 3)
                    {
                        a++;
                    }
                }
            }
        }
    }
}
"#,
    );
}
