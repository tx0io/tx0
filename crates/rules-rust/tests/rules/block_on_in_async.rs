use crate::common::example;

#[test]
fn block_on_in_async() {
    example(
        "block-on-in-async",
        r#"
async fn f(rt: &tokio::runtime::Runtime) {
    rt.block_on(g()); // want "`block_on` blocks an executor thread inside async code"
    futures::executor::block_on(g()); // want "`block_on` blocks an executor thread"
    g().await;
}

fn sync(rt: &tokio::runtime::Runtime) {
    rt.block_on(g());
}
"#,
    );
}
