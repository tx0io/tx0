use crate::common::example;

#[test]
fn spawned_thread_detached() {
    example(
        "spawned-thread-detached",
        r#"
fn f() {
    std::thread::spawn(|| work()); // want "the handle of `std::thread::spawn` is dropped"
    let handle = std::thread::spawn(|| work());
    handle.join().unwrap();
}
"#,
    );
}
