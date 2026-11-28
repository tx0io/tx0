use crate::common::example_where_comments_matter;

#[test]
fn task_comment() {
    example_where_comments_matter(
        "task-comment",
        r#"
// TODO: handle errors // want "`TODO` comment"
fn f() {
    // FIXME(ann): off by one // want "`FIXME` comment"
    let todo_list = 1;
    // Mentions TODO in the middle.
}
"#,
    );
}
