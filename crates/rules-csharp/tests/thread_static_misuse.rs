mod common;

use common::example;

#[test]
fn thread_static_misuse() {
    example(
        "thread-static-misuse",
        r#"
using System;
using System.Text;

class Buffers
{
    [ThreadStatic]
    private StringBuilder cache; // want "`[ThreadStatic]` has no effect on an instance field"

    [ThreadStatic]
    private static StringBuilder shared = new StringBuilder(); // want "the initializer of the thread-static `shared` runs on one thread only"

    [ThreadStatic]
    private static StringBuilder lazy;
}
"#,
    );
}
