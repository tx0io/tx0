mod common;

use common::example;

#[test]
fn rethrow_loses_stack() {
    example(
        "rethrow-loses-stack",
        r#"
using System;

class Retry
{
    void Run()
    {
        try
        {
            Work();
        }
        catch (InvalidOperationException ex)
        {
            Log(ex);
            throw ex; // want "`throw ex;` replaces the stack trace of the caught exception"
        }
        catch (Exception ex)
        {
            throw new ApplicationException("failed", ex);
        }
    }

    void Work() { }
    void Log(Exception e) { }
}
"#,
    );
}
