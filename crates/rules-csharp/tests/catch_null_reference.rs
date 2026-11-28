mod common;

use common::example;

#[test]
fn catch_null_reference() {
    example(
        "catch-null-reference",
        r#"
using System;

class Lookup
{
    string First(string[] items)
    {
        try
        {
            return items[0];
        }
        catch (IndexOutOfRangeException) // want "`IndexOutOfRangeException` is caught instead of prevented"
        {
            return null;
        }
        catch (System.NullReferenceException) // want "`NullReferenceException` is caught instead of prevented"
        {
            return null;
        }
    }
}
"#,
    );
}
