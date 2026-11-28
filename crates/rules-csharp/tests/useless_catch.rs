mod common;

use common::example;

#[test]
fn useless_catch() {
    example(
        "useless-catch",
        r#"
using System;

class Pass
{
    void Run()
    {
        try
        {
            Work();
        }
        catch (Exception) // want "this `catch` only rethrows the exception"
        {
            throw;
        }
        try
        {
            Work();
        }
        catch (ArgumentException)
        {
            throw;
        }
        catch (Exception e)
        {
            Console.WriteLine(e);
        }
    }

    void Work() { }
}
"#,
    );
}
