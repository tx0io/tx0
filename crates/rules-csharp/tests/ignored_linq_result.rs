mod common;

use common::example;

#[test]
fn ignored_linq_result() {
    example(
        "ignored-linq-result",
        r#"
using System.Collections.Generic;
using System.Linq;

class Queries
{
    void Run(List<int> items)
    {
        items.Where(x => x > 1); // want "the result of `Where` is ignored, so the query never runs"
        items.Select(x => x * 2).Distinct(); // want "the result of `Distinct` is ignored, so the query never runs"
        items.Reverse();
        var kept = items.Where(x => x > 1).ToList();
    }
}
"#,
    );
}
