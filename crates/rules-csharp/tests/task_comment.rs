mod common;

use common::example_where_comments_matter;

#[test]
fn task_comment() {
    example_where_comments_matter(
        "task-comment",
        r#"
class Work
{
    void Run()
    {
        // TODO: handle errors // want "`TODO` marks unfinished work"
        Step();
        // Todos are tracked elsewhere.
    }

    void Step() { }
}
"#,
    );
}
