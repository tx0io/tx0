mod common;

use common::example;

#[test]
fn null_task_returned() {
    example(
        "null-task-returned",
        r#"
using System.Threading.Tasks;

class Loader
{
    Task Save(bool skip)
    {
        if (skip)
        {
            return null; // want "returning `null` from a method that returns `Task` throws when awaited"
        }
        return Task.CompletedTask;
    }

    Task<int> Count() => null; // want "returning `null` from a method that returns `Task<int>` throws when awaited"

    async Task<string> Name()
    {
        await Task.Yield();
        return null;
    }

    Task<int>? Maybe() => null;
}
"#,
    );
}
