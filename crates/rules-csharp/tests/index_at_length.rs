mod common;

use common::example;

#[test]
fn index_at_length() {
    example(
        "index-at-length",
        r#"
using System.Collections.Generic;

class Bounds
{
    int Run(int[] items, List<int> list)
    {
        var last = items[items.Length]; // want "`items[items.Length]` is one past the last element"
        var first = list[list.Count - 1];
        for (int i = 0; i <= items.Length; i++) // want "with `i <= items.Length` the last round indexes one past the end"
        {
            last += items[i];
        }
        for (int i = 0; i < items.Length; i++)
        {
            last += items[i];
        }
        return last + first + list[list.Count]; // want "`list[list.Count]` is one past the last element"
    }
}
"#,
    );
}
