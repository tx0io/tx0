mod common;

use common::example;

#[test]
fn blocking_in_async() {
    example(
        "blocking-in-async",
        r#"
using System.Threading;
using System.Threading.Tasks;

class Sync
{
    async Task<int> Load(Task<int> pending)
    {
        Thread.Sleep(100); // want "`Thread.Sleep` blocks inside an `async` method"
        var a = pending.Result; // want "`.Result` blocks inside an `async` method"
        var b = FetchAsync().GetAwaiter().GetResult(); // want "`GetAwaiter().GetResult()` blocks inside an `async` method"
        pending.Wait(); // want "`Wait()` blocks inside an `async` method"
        return a + b + await pending;
    }

    int Blocking(Task<int> pending) => pending.Result;

    Task<int> FetchAsync() => Task.FromResult(1);
}
"#,
    );
}
