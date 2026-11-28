use crate::common::example;

#[test]
fn condvar_wait_outside_loop() {
    example(
        "condvar-wait-outside-loop",
        r#"
use std::sync::{Condvar, Mutex};

fn f(lock: &Mutex<bool>, cvar: &Condvar) {
    let ready = lock.lock().unwrap();
    let ready = cvar.wait(ready).unwrap(); // want "the wait is not in a loop"
    let mut done = lock.lock().unwrap();
    while !*done {
        done = cvar.wait(done).unwrap();
    }
}
"#,
    );
}
