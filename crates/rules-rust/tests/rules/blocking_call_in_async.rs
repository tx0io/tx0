use crate::common::example;

#[test]
fn blocking_call_in_async() {
    example(
        "blocking-call-in-async",
        r#"
use std::time::Duration;

async fn poll() {
    std::thread::sleep(Duration::from_secs(1)); // want "`thread::sleep` blocks the executor's thread"
    tokio::time::sleep(Duration::from_secs(1)).await;
    let v = runtime.block_on(fetch()); // want "`block_on` blocks"
    tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_secs(1)));
}

fn sync_wait() {
    std::thread::sleep(Duration::from_secs(1));
}
"#,
    );
}
