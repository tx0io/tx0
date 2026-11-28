use crate::common::example;

#[test]
fn mutex_of_primitive() {
    example(
        "mutex-of-primitive",
        r#"
struct Flags {
    done: std::sync::Mutex<bool>, // want "`Mutex<bool>` can be an `AtomicBool`"
    count: Mutex<usize>, // want "`AtomicUsize`"
    items: Mutex<Vec<u8>>,
}
"#,
    );
}
