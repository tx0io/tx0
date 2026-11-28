mod common;

use common::example;

#[test]
fn monitor_without_finally() {
    example(
        "monitor-without-finally",
        r#"
using System.Threading;

class Gate
{
    private readonly object sync = new object();

    void Bad()
    {
        Monitor.Enter(sync); // want "this monitor is not released in a `finally` block"
        Work();
        Monitor.Exit(sync);
    }

    void Good()
    {
        Monitor.Enter(sync);
        try
        {
            Work();
        }
        finally
        {
            Monitor.Exit(sync);
        }
    }

    void Work() { }
}
"#,
    );
}
