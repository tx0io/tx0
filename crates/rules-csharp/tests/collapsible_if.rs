mod common;

use common::example_where_comments_matter;

#[test]
fn collapsible_if() {
    example_where_comments_matter(
        "collapsible-if",
        r#"
class Access
{
    void Check(bool a, bool b)
    {
        if (a)
        {
            if (b) // want "this `if` can be merged with the one around it"
            {
                Run();
            }
        }
        if (a)
        {
            if (b)
            {
                Run();
            }
            else
            {
                Stop();
            }
        }
    }

    void Run() { }
    void Stop() { }
}
"#,
    );
}
