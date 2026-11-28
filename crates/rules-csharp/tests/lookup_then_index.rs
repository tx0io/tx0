mod common;

use common::example;

#[test]
fn lookup_then_index() {
    example(
        "lookup-then-index",
        r#"
using System.Collections.Generic;

class Cache
{
    int Get(Dictionary<string, int> map, string key)
    {
        if (map.ContainsKey(key))
        {
            return map[key]; // want "the key is looked up a second time here"
        }
        if (map.ContainsKey(key))
        {
            map[key] = 1;
        }
        return 0;
    }
}
"#,
    );
}
