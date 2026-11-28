mod common;

use common::example;

#[test]
fn count_instead_of_any() {
    example(
        "count-instead-of-any",
        r#"
using System.Collections.Generic;
using System.Linq;

class Checks
{
    bool Run(IEnumerable<int> items)
    {
        if (items.Count() > 0) // want "`items.Count() > 0` counts every element to test for emptiness"
        {
            return items.Count() == 0; // want "`items.Count() == 0` counts every element to test for emptiness"
        }
        return items.Any() || items.Count() > 2;
    }
}
"#,
    );
}
