use crate::common::example;

#[test]
fn same_lock_taken_twice() {
    example(
        "same-lock-taken-twice",
        r#"
use std::sync::Mutex;

fn f(m: &Mutex<Vec<usize>>) {
    m.lock().unwrap().push(m.lock().unwrap().len()); // want "`m` is locked again while the guard"
    let n = m.lock().unwrap().len();
    m.lock().unwrap().push(n);
}
"#,
    );
}
