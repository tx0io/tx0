mod common;

use common::example;

#[test]
fn debug_assert_effect() {
    example(
        "debug-assert-effect",
        r#"
using System.Collections.Generic;
using System.Diagnostics;

class Queue
{
    void Take(HashSet<int> items, int item, int count)
    {
        Debug.Assert(items.Remove(item)); // want "`items.Remove(item)` runs only in debug builds"
        Debug.Assert(count++ < 10); // want "`count++` runs only in debug builds"
        Debug.Assert(items.Contains(item));
    }
}
"#,
    );
}
