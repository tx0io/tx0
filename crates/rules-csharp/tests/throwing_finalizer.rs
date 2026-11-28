mod common;

use common::example;

#[test]
fn throwing_finalizer() {
    example(
        "throwing-finalizer",
        r#"
using System;

class Handle
{
    ~Handle()
    {
        if (Leaked())
        {
            throw new InvalidOperationException("leaked"); // want "an exception thrown from a finalizer ends the process"
        }
    }

    bool Leaked() => false;
}
"#,
    );
}
