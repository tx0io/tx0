mod common;

use common::example;

#[test]
fn exception_not_thrown() {
    example(
        "exception-not-thrown",
        r#"
using System;

class Validate
{
    void Check(int count)
    {
        if (count < 0)
        {
            new ArgumentOutOfRangeException(nameof(count)); // want "a `ArgumentOutOfRangeException` is created but not thrown"
        }
        if (count > 10)
        {
            throw new ArgumentOutOfRangeException(nameof(count));
        }
        new Validate();
    }
}
"#,
    );
}
