mod common;

use common::example;

#[test]
fn async_void() {
    example(
        "async-void",
        r#"
using System;
using System.Threading.Tasks;

class Jobs
{
    public async void Start() // want "`Start` is `async void`"
    {
        await Task.Delay(1);
    }

    private async void OnClick(object sender, EventArgs e)
    {
        await Task.Delay(1);
    }

    public async Task Run() => await Task.Delay(1);
}
"#,
    );
}
