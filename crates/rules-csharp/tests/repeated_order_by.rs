mod common;

use common::example;

#[test]
fn repeated_order_by() {
    example(
        "repeated-order-by",
        r#"
using System.Collections.Generic;
using System.Linq;

class People
{
    List<string> Sort(List<string> names)
    {
        var a = names.OrderBy(n => n.Length).OrderBy(n => n); // want "`OrderBy` after an ordering discards it"
        var b = names.OrderBy(n => n.Length).ThenBy(n => n);
        return a.Concat(b).ToList();
    }
}
"#,
    );
}
