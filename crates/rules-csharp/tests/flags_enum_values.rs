mod common;

use common::example;

#[test]
fn flags_enum_values() {
    example(
        "flags-enum-values",
        r#"
using System;

[Flags]
enum Access
{
    None = 0,
    Read = 1,
    Write = 2,
    Both = 3,
    Execute = 4,
    Odd = 9, // want "`Odd` is 9, neither a single bit nor a combination of other members"
    All = Read | Write | Execute,
}

enum Plain
{
    A = 3,
}
"#,
    );
}
