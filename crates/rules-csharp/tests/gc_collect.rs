mod common;

use common::example;

#[test]
fn gc_collect() {
    example(
        "gc-collect",
        r#"
using System;

class Memory
{
    void Free()
    {
        GC.Collect(); // want "a garbage collection is forced here"
        GC.KeepAlive(this);
    }
}
"#,
    );
}
