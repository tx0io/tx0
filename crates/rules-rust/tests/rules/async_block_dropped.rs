use crate::common::example;

#[test]
fn async_block_never_awaited() {
    example(
        "async-block-never-awaited",
        r#"
async fn f() {
    async { // want "this `async` block is dropped without being awaited"
        save().await;
    };
    async { save().await }.await;
    let task = async { save().await };
    task.await;
}
"#,
    );
}
