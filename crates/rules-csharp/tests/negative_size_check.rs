mod common;

use common::example;

#[test]
fn negative_size_check() {
    example(
        "negative-size-check",
        r#"
using System.Collections.Generic;
using System.Linq;

class Sizes
{
    bool Check(List<int> items, string text)
    {
        if (items.Count < 0) // want "`items.Count < 0` is always false: sizes are never negative"
        {
            return false;
        }
        return text.Length >= 0 && items.Count() > 0; // want "`text.Length >= 0` is always true: sizes are never negative"
    }
}
"#,
    );
}
