mod common;

use common::example;

#[test]
fn stray_semicolon_body() {
    example(
        "stray-semicolon-body",
        r#"
class Slips
{
    void Run(bool ready, int n)
    {
        if (ready); // want "this `;` is the whole body of the statement"
        {
            Start();
        }
        while (ready); // want "this `;` is the whole body of the statement"
        for (int i = 0; i < n; i++);
        if (ready)
        {
            Start();
        }
    }

    void Start() { }
}
"#,
    );
}
