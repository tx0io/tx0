mod common;

use common::example;

#[test]
fn general_catch() {
    example(
        "general-catch",
        r#"
using System;

class Broad
{
    void Run()
    {
        try
        {
            Work();
        }
        catch (Exception e) // want "every exception is caught here and not thrown again"
        {
            Console.WriteLine(e);
        }
        try
        {
            Work();
        }
        catch (Exception e)
        {
            throw new InvalidOperationException("work failed", e);
        }
    }

    void Work() { }
}
"#,
    );
}
