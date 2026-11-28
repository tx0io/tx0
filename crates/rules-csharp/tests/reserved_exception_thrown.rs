mod common;

use common::example;

#[test]
fn reserved_exception_thrown() {
    example(
        "reserved-exception-thrown",
        r#"
using System;

class Throws
{
    void Run(int x)
    {
        if (x < 0)
        {
            throw new Exception("negative"); // want "`Exception` is too general or reserved for the runtime"
        }
        if (x > 9)
        {
            throw new System.NullReferenceException(); // want "`NullReferenceException` is too general or reserved for the runtime"
        }
        throw new ArgumentOutOfRangeException(nameof(x));
    }
}
"#,
    );
}
