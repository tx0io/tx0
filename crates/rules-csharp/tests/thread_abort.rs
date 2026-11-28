mod common;

use common::example;

#[test]
fn thread_abort() {
    example(
        "thread-abort",
        r#"
using System.Threading;

class Workers
{
    void Stop(Thread worker)
    {
        worker.Abort(); // want "`Thread.Abort` can stop a thread in the middle of its work"
        Thread.CurrentThread.Suspend(); // want "`Thread.Suspend` can stop a thread in the middle of its work"
        worker.Join();
    }
}
"#,
    );
}
