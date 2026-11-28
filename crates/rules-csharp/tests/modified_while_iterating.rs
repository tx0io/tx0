mod common;

use common::example;

#[test]
fn modified_while_iterating() {
    example(
        "modified-while-iterating",
        r#"
using System.Collections.Generic;

class Cleanup
{
    void Run(List<string> names, Dictionary<string, int> counts)
    {
        foreach (var name in names)
        {
            if (name.Length == 0)
            {
                names.Remove(name); // want "`names` is changed with `Remove` while a `foreach` iterates over it"
            }
        }
        foreach (var name in names)
        {
            if (name == "x")
            {
                names.Remove(name);
                break;
            }
        }
        foreach (var name in names.ToArray())
        {
            names.Remove(name);
        }
    }
}
"#,
    );
}
