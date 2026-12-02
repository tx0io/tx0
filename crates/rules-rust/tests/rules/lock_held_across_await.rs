use crate::common::example;

#[test]
fn lock_held_across_await() {
    example(
        "lock-held-across-await",
        r#"
async fn update(state: &std::sync::Mutex<u32>, cell: &std::cell::RefCell<u32>) {
    let mut guard = state.lock().unwrap(); // want "the lock guard `guard` is still held at a later `.await`"
    *guard += 1;
    save().await;
    let value = *state.lock().unwrap();
    save().await;
    let b = cell.borrow_mut(); // want "the borrow `b`"
    tick().await;
    let g = state.lock().unwrap();
    drop(g);
    save().await;
}

async fn tokio_lock(state: &tokio::sync::Mutex<u32>) {
    let guard = state.lock().await;
    save().await;
}

fn not_async(state: &std::sync::Mutex<u32>) {
    let guard = state.lock().unwrap();
}
"#,
    );
}

#[test]
fn lock_accessors_across_await_are_not_guards() {
    example(
        "lock-held-across-await",
        r"
async fn sync(target: &Workspace) {
    let lock = target.lock();
    install(lock).await;
}
",
    );
}
