mod common;

use common::example;

#[test]
fn throw_in_finally() {
    example(
        "throw-in-finally",
        r#"
using System;

class Cleanup
{
    void Run()
    {
        try
        {
            Work();
        }
        finally
        {
            if (Broken())
            {
                throw new InvalidOperationException("cleanup failed"); // want "this `throw` in `finally` replaces any exception already thrown"
            }
            try
            {
                Work();
            }
            catch (Exception)
            {
                throw;
            }
        }
    }

    void Work() { }
    bool Broken() => false;
}
"#,
    );
}
