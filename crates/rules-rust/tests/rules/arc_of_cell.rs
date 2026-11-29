use crate::common::example;

#[test]
fn arc_around_single_thread_cell() {
    example(
        "arc-around-single-thread-cell",
        r#"
use std::cell::RefCell;
use std::sync::{Arc, Mutex};

fn f() {
    let a = Arc::new(RefCell::new(0)); // want "an `Arc<RefCell>` cannot be shared between threads"
    let b = Arc::new(Mutex::new(0));
}
"#,
    );
}
